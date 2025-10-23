# Kabu 的 UniswapV3 数据同步策略深度分析

## 🎯 核心发现

你的观察非常准确！**Kabu 项目采用了完全不同的 UniswapV3 数据同步策略**，与传统的"从创世区块扫描所有事件并本地重建池子状态"的方法截然不同。

---

## 📊 两种策略对比

### 传统方法（你之前参考的项目）

```
┌─────────────────────────────────────────────────────────────┐
│           传统方法：完整历史事件重放                           │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│  1. 扫描所有历史区块                                          │
│     ├─ 从池子创建区块开始                                     │
│     └─ 解析所有事件                                          │
│                                                              │
│  2. 重放所有事件                                              │
│     ├─ Mint 事件 → 更新 tick 流动性                          │
│     ├─ Burn 事件 → 减少 tick 流动性                          │
│     ├─ Swap 事件 → 更新价格和 tick                           │
│     └─ 手动维护 tickBitmap                                   │
│                                                              │
│  3. 本地构建完整池子状态                                      │
│     ├─ 完整的 tick 数据结构                                  │
│     ├─ 完整的 bitmap                                         │
│     ├─ 所有 position 信息                                    │
│     └─ 历史价格轨迹                                          │
│                                                              │
│  优点：                                                       │
│  ✅ 完整的历史数据                                            │
│  ✅ 可以回测任意历史时刻                                      │
│  ✅ 不依赖 RPC 节点                                          │
│                                                              │
│  缺点：                                                       │
│  ❌ 初始同步时间极长（数小时到数天）                           │
│  ❌ 存储需求巨大                                              │
│  ❌ 实现复杂，需要精确重现 Uniswap 逻辑                        │
│  ❌ 维护成本高                                                │
│                                                              │
└─────────────────────────────────────────────────────────────┘
```

### Kabu 方法（按需状态获取）

```
┌─────────────────────────────────────────────────────────────┐
│           Kabu 方法：按需状态获取 + 实时模拟                   │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│  1. 只获取当前需要的状态                                      │
│     ├─ 当前 slot0（价格、tick）                              │
│     ├─ 当前 liquidity                                        │
│     ├─ 当前 tick 附近的 bitmap（±4 个 word）                 │
│     └─ 代币余额                                              │
│                                                              │
│  2. 通过 RPC 直接读取链上状态                                 │
│     ├─ debug_traceCall 获取存储槽                            │
│     ├─ eth_getStorageAt 读取特定槽位                         │
│     ├─ eth_call 调用合约方法                                 │
│     └─ TickLens 合约批量获取 tick 数据                        │
│                                                              │
│  3. 本地 EVM 模拟交换                                         │
│     ├─ 使用获取的状态初始化                                   │
│     ├─ 在内存中模拟 swap 逻辑                                 │
│     ├─ 按需从 RPC 读取缺失的 tick                             │
│     └─ 计算输出金额和 gas                                     │
│                                                              │
│  优点：                                                       │
│  ✅ 启动极快（秒级）                                          │
│  ✅ 存储需求极小                                              │
│  ✅ 实现相对简单                                              │
│  ✅ 始终使用最新状态                                          │
│                                                              │
│  缺点：                                                       │
│  ❌ 依赖 RPC 节点性能                                         │
│  ❌ 无法回测历史                                              │
│  ❌ RPC 调用成本（如果使用第三方节点）                         │
│                                                              │
└─────────────────────────────────────────────────────────────┘
```

---

## 🔍 Kabu 的详细实现

### 1. 池子发现阶段

```rust
// 步骤 1: 发现池子（通过历史区块扫描或实时监听）
let pool_address = Address::from_str("0x88e6a0c2ddd26feeb64f039a2c41296fcb3f5640")?;

// 步骤 2: 获取池子基本信息（一次性）
let pool = UniswapV3Pool::fetch_pool_data(client, pool_address).await?;
// 返回：
// - token0, token1
// - fee (3000 = 0.3%)
// - factory
// - 当前 slot0 (sqrtPriceX96, tick, etc.)
// - 当前 liquidity
```

**关键代码**：`crates/defi/pools/src/uniswapv3pool.rs:182-213`

```rust
pub async fn fetch_pool_data<N: Network, P: Provider<N>>(
    client: P, 
    address: Address
) -> Result<Self> {
    let uni3_pool = IUniswapV3Pool::new(address, client.clone());
    
    // 只获取基本信息，不获取历史数据
    let token0 = uni3_pool.token0().call().await?;
    let token1 = uni3_pool.token1().call().await?;
    let fee = uni3_pool.fee().call().await?;
    let liquidity = uni3_pool.liquidity().call().await?;
    let slot0 = uni3_pool.slot0().call().await?;  // 当前价格和 tick
    let factory = uni3_pool.factory().call().await?;
    
    // 获取代币余额（用于验证）
    let liquidity0 = IERC20::new(token0, client.clone())
        .balanceOf(address).call().await?;
    let liquidity1 = IERC20::new(token1, client.clone())
        .balanceOf(address).call().await?;
    
    Ok(UniswapV3Pool {
        address,
        token0,
        token1,
        fee,
        liquidity,
        slot0: Some(slot0.into()),
        liquidity0,
        liquidity1,
        // ... 没有历史 tick 数据！
    })
}
```

### 2. 按需状态获取阶段

当需要计算交换时，才获取必要的状态：

**关键代码**：`crates/defi/pools/src/uniswapv3pool.rs:369-428`

```rust
fn get_state_required(&self) -> Result<RequiredState> {
    let tick = self.slot0.as_ref()?.tick;
    let price_step = UniswapV3Pool::get_price_step(self.fee);
    let tick_bitmap_index = UniswapV3Pool::get_tick_bitmap_index(tick, price_step);
    
    let mut state_required = RequiredState::new();
    
    // 1. 获取当前 slot0 和 liquidity
    state_required
        .add_call(pool_address, slot0().abi_encode())
        .add_call(pool_address, liquidity().abi_encode());
    
    // 2. 获取当前 tick 附近的 bitmap（±4 个 word）
    // 每个 word 覆盖 256 个 tick，总共 8 个 word = 2048 个 tick
    for i in -4..=3 {
        state_required.add_call(
            UNISWAP_V3_TICK_LENS,  // 使用 TickLens 合约批量获取
            getPopulatedTicksInWord {
                pool: pool_address,
                tickBitmapIndex: tick_bitmap_index + i,
            }.abi_encode(),
        );
    }
    
    // 3. 获取代币余额
    state_required
        .add_call(token0, balanceOf(pool_address).abi_encode())
        .add_call(token1, balanceOf(pool_address).abi_encode());
    
    // 4. 获取存储槽（slot 0-31）
    state_required.add_slot_range(pool_address, U256::from(0), 0x20);
    
    // 5. 预留空槽位（用于 tick 数据）
    state_required.add_empty_slot_range(pool_address, U256::from(0x10000), 0x20);
    
    // 6. 可选：使用 QuoterV2 预估价格（仅 Uniswap V3）
    if self.protocol == PoolProtocol::UniswapV3 {
        let amount = self.liquidity0 / 100;
        let quoter_call = quote_exact_input_encode(
            token0, token1, fee, price_limit, amount
        );
        state_required.add_call(UNISWAP_V3_QUOTER_V2, quoter_call);
    }
    
    Ok(state_required)
}
```

### 3. 状态获取执行

**关键代码**：`crates/types/market/src/required_state.rs:68-120`

```rust
pub async fn fetch_calls_and_slots<C: DebugProviderExt + Provider>(
    client: C,
    required_state: RequiredState,
    block_number: Option<BlockNumber>,
) -> Result<GethStateUpdate> {
    let mut ret = GethStateUpdate::new();
    
    // 1. 执行所有合约调用，使用 debug_traceCall 获取状态
    for (to, call_data) in required_state.calls {
        let req = TransactionRequest {
            to: Some(to),
            input: call_data.into(),
            ..Default::default()
        };
        
        // 关键：使用 debug_traceCall 的 prestate tracer
        // 这会返回调用过程中访问的所有存储槽
        let call_result = debug_trace_call_pre_state(
            client.clone(), 
            req, 
            block_id, 
            None
        ).await?;
        
        // 合并状态更新
        for (address, account_state) in call_result {
            let entry = ret.entry(address).or_insert(account_state.clone());
            for (slot, value) in account_state.storage {
                entry.storage.insert(slot, value);
            }
        }
    }
    
    // 2. 直接读取特定存储槽
    for (address, slot) in required_state.slots {
        let value = client.get_storage_at(address, slot)
            .block_id(block_id)
            .await?;
        
        ret.entry(address)
            .or_default()
            .storage
            .insert(slot.into(), value.into());
    }
    
    // 3. 设置空槽位（用于后续可能的 tick 数据）
    for (address, slot) in required_state.empty_slots {
        ret.entry(address)
            .or_default()
            .storage
            .insert(slot.into(), U256::ZERO.into());
    }
    
    Ok(ret)
}
```

### 4. 本地 EVM 模拟交换

**关键代码**：`crates/defi/pools/src/virtual_impl/uniswapv3.rs:84-200`

```rust
pub fn simulate_swap_in_amount_provider<DB: DatabaseRef>(
    db: &DB,
    pool: &UniswapV3Pool,
    token_in: &Address,
    amount_in: U256,
) -> Result<U256> {
    let zero_for_one = *token_in == pool.token0;
    let sqrt_price_limit_x_96 = if zero_for_one { 
        MIN_SQRT_RATIO + 1 
    } else { 
        MAX_SQRT_RATIO - 1 
    };
    
    // 从数据库读取当前状态
    let slot0 = UniswapV3DbReader::slot0(db, pool_address)?;
    let liquidity = UniswapV3DbReader::liquidity(db, pool_address)?;
    
    // 初始化模拟状态
    let mut current_state = CurrentState {
        sqrt_price_x_96: slot0.sqrtPriceX96,
        amount_calculated: I256::ZERO,
        amount_specified_remaining: I256::from_raw(amount_in),
        tick: slot0.tick,
        liquidity,
    };
    
    // 创建 tick provider（按需从数据库读取）
    let tick_provider = TickProviderEVMDB::new(db, pool_address);
    
    // 模拟交换循环（与 Uniswap V3 合约逻辑一致）
    while current_state.amount_specified_remaining != I256::ZERO 
        && current_state.sqrt_price_x_96 != sqrt_price_limit_x_96 
    {
        let mut step = StepComputations {
            sqrt_price_start_x_96: current_state.sqrt_price_x_96,
            ..Default::default()
        };
        
        // 1. 获取下一个初始化的 tick
        (step.tick_next, step.initialized) = 
            next_initialized_tick_within_one_word(
                &tick_provider,  // 按需从 DB 读取 bitmap
                current_state.tick,
                tick_spacing,
                zero_for_one,
            )?;
        
        step.tick_next = step.tick_next.clamp(MIN_TICK, MAX_TICK);
        
        // 2. 计算下一个价格
        step.sqrt_price_next_x96 = get_sqrt_ratio_at_tick(step.tick_next)?;
        
        // 3. 计算交换步骤
        (current_state.sqrt_price_x_96, 
         step.amount_in, 
         step.amount_out, 
         step.fee_amount) = compute_swap_step(
            current_state.sqrt_price_x_96,
            swap_target_sqrt_ratio,
            current_state.liquidity,
            current_state.amount_specified_remaining,
            fee,
        )?;
        
        // 4. 更新剩余金额
        current_state.amount_specified_remaining -= 
            I256::from_raw(step.amount_in + step.fee_amount);
        current_state.amount_calculated -= I256::from_raw(step.amount_out);
        
        // 5. 如果跨越 tick，更新流动性
        if current_state.sqrt_price_x_96 == step.sqrt_price_next_x96 {
            if step.initialized {
                // 从数据库读取 tick 的流动性净值
                let mut liquidity_net = UniswapV3DbReader::ticks_liquidity_net(
                    db, 
                    pool_address, 
                    step.tick_next
                )?;
                
                if zero_for_one {
                    liquidity_net = -liquidity_net;
                }
                
                // 更新当前流动性
                current_state.liquidity = if liquidity_net < 0 {
                    current_state.liquidity - (-liquidity_net as u128)
                } else {
                    current_state.liquidity + (liquidity_net as u128)
                };
            }
            
            // 更新当前 tick
            current_state.tick = if zero_for_one {
                step.tick_next - 1
            } else {
                step.tick_next
            };
        } else if current_state.sqrt_price_x_96 != step.sqrt_price_start_x_96 {
            current_state.tick = get_tick_at_sqrt_ratio(
                current_state.sqrt_price_x_96
            )?;
        }
    }
    
    // 返回计算出的输出金额
    Ok((-current_state.amount_calculated).into_raw())
}
```

### 5. 按需读取 Tick 数据

**关键代码**：`crates/defi/pools/src/db_reader/uniswapv3.rs`

```rust
pub struct UniswapV3DbReader {}

impl UniswapV3DbReader {
    // 从存储槽 0 读取 slot0（打包数据）
    pub fn slot0<DB: DatabaseRef>(db: &DB, address: Address) -> Result<slot0Return> {
        let cell = try_read_cell(db, &address, &U256::from(0))?;
        
        // 解包 slot0（所有数据打包在一个 U256 中）
        let sqrt_price_x96: U160 = (cell & BITS160MASK).to();
        let tick: i32 = ((cell >> 160) & BITS24MASK).as_i32();
        let observation_index: u16 = ((cell >> 184) & BITS16MASK).to();
        // ... 其他字段
        
        Ok(slot0Return {
            sqrtPriceX96: sqrt_price_x96,
            tick: tick.try_into()?,
            observationIndex: observation_index,
            // ...
        })
    }
    
    // 从存储槽 4 读取 liquidity
    pub fn liquidity<DB: DatabaseRef>(db: &DB, address: Address) -> Result<u128> {
        let cell = try_read_cell(db, &address, &U256::from(4))?;
        Ok(cell.saturating_to())
    }
    
    // 从存储槽 5 的 mapping 读取 tick 的流动性净值
    pub fn ticks_liquidity_net<DB: DatabaseRef>(
        db: &DB, 
        address: Address, 
        tick: i32
    ) -> Result<i128> {
        // mapping(int24 => Tick.Info) 存储在槽位 5
        let cell = try_read_hashmap_cell(
            db, 
            &address, 
            &U256::from(5),  // 槽位 5
            &U256::from_be_bytes(I256::try_from(tick)?.to_be_bytes())
        )?;
        
        // liquidityNet 在高 128 位
        let unsigned_liquidity: Uint<128, 2> = (cell >> 128).to();
        let li128: i128 = unsigned_liquidity.to() as i128;
        
        Ok(li128)
    }
    
    // 从存储槽 6 的 mapping 读取 tick bitmap
    pub fn tick_bitmap<DB: DatabaseRef>(
        db: &DB, 
        address: Address, 
        tick: i16
    ) -> Result<U256> {
        // mapping(int16 => uint256) 存储在槽位 6
        let cell = try_read_hashmap_cell(
            db, 
            &address, 
            &U256::from(6),  // 槽位 6
            &U256::from_be_bytes(I256::try_from(tick)?.to_be_bytes())
        )?;
        
        Ok(cell)
    }
}
```

### 6. TickProvider 实现

**关键代码**：`crates/defi/pools/src/virtual_impl/tick_provider.rs`

```rust
pub struct TickProviderEVMDB<DB> {
    pub db: DB,
    pub pool_address: Address,
}

impl<DB: DatabaseRef> TickProvider for TickProviderEVMDB<DB> {
    // 按需读取 tick bitmap
    fn get_tick(&self, tick: i16) -> Result<U256> {
        UniswapV3DbReader::tick_bitmap(&self.db, self.pool_address, tick)
    }
}

// 在 uniswap-v3-math 库中使用
pub fn next_initialized_tick_within_one_word(
    tick_provider: &impl TickProvider,
    tick: i32,
    tick_spacing: i32,
    zero_for_one: bool,
) -> Result<(i32, bool)> {
    // 计算 word position 和 bit position
    let compressed = tick / tick_spacing;
    let word_pos = (compressed >> 8) as i16;
    let bit_pos = (compressed % 256) as u8;
    
    // 从 provider 获取 bitmap（可能触发 RPC 调用）
    let word = tick_provider.get_tick(word_pos)?;
    
    // 在 bitmap 中查找下一个初始化的 tick
    // ... bitmap 操作逻辑
}
```

---

## 🔄 完整数据流

```
用户请求计算交换
    ↓
Pool::calculate_out_amount()
    ↓
检查本地缓存（MarketState）
    ↓
如果缺少状态 → get_state_required()
    ↓
构建 RequiredState
    ├─ add_call(slot0)
    ├─ add_call(liquidity)
    ├─ add_call(getPopulatedTicksInWord) × 8
    ├─ add_call(balanceOf) × 2
    └─ add_slot_range(0, 32)
    ↓
RequiredStateReader::fetch_calls_and_slots()
    ├─ debug_traceCall → 获取访问的存储槽
    ├─ eth_getStorageAt → 读取特定槽位
    └─ 返回 GethStateUpdate
    ↓
MarketState::apply_geth_update()
    └─ 更新本地缓存（KabuDB）
    ↓
UniswapV3PoolVirtual::simulate_swap_in_amount_provider()
    ├─ 从 KabuDB 读取 slot0
    ├─ 从 KabuDB 读取 liquidity
    ├─ 创建 TickProviderEVMDB
    └─ 循环模拟交换
        ├─ next_initialized_tick_within_one_word()
        │   └─ TickProvider::get_tick() → 从 KabuDB 读取 bitmap
        ├─ compute_swap_step()
        └─ 如果跨越 tick
            └─ UniswapV3DbReader::ticks_liquidity_net()
                └─ 从 KabuDB 读取 tick 数据
    ↓
返回计算结果（amount_out, gas_used）
```

---

## 💡 关键技术点

### 1. debug_traceCall 的妙用

```javascript
// RPC 调用示例
{
  "method": "debug_traceCall",
  "params": [
    {
      "to": "0x88e6a0c2ddd26feeb64f039a2c41296fcb3f5640",
      "data": "0x3850c7bd"  // slot0() 的函数选择器
    },
    "latest",
    {
      "tracer": "prestateTracer"  // 关键：使用 prestate tracer
    }
  ]
}

// 返回：调用过程中访问的所有存储槽
{
  "0x88e6a0c2ddd26feeb64f039a2c41296fcb3f5640": {
    "balance": "0x0",
    "code": "0x...",
    "nonce": 1,
    "storage": {
      "0x0": "0x...",  // slot0 的值
      "0x4": "0x...",  // liquidity 的值
      // ... 其他访问的槽位
    }
  }
}
```

### 2. TickLens 合约批量获取

```solidity
// Uniswap V3 TickLens 合约
interface ITickLens {
    struct PopulatedTick {
        int24 tick;
        int128 liquidityNet;
        uint128 liquidityGross;
    }
    
    // 批量获取一个 word 中所有初始化的 tick
    function getPopulatedTicksInWord(
        address pool,
        int16 tickBitmapIndex
    ) external view returns (PopulatedTick[] memory);
}
```

使用 TickLens 的好处：
- **一次调用获取多个 tick**：避免逐个查询
- **只返回初始化的 tick**：节省带宽
- **包含完整信息**：liquidityNet, liquidityGross

### 3. 存储槽直接访问

Uniswap V3 合约的存储布局：

```solidity
contract UniswapV3Pool {
    // Slot 0: 打包多个字段
    struct Slot0 {
        uint160 sqrtPriceX96;        // 160 bits
        int24 tick;                   // 24 bits
        uint16 observationIndex;      // 16 bits
        uint16 observationCardinality; // 16 bits
        uint16 observationCardinalityNext; // 16 bits
        uint8 feeProtocol;            // 8 bits
        bool unlocked;                // 8 bits
    }
    Slot0 public slot0;  // 存储在槽位 0
    
    // Slot 1-3: fee growth
    uint256 public feeGrowthGlobal0X128;  // 槽位 1
    uint256 public feeGrowthGlobal1X128;  // 槽位 2
    uint256 public protocolFees;          // 槽位 3
    
    // Slot 4: liquidity
    uint128 public liquidity;  // 槽位 4
    
    // Slot 5: ticks mapping
    mapping(int24 => Tick.Info) public ticks;  // 槽位 5
    
    // Slot 6: tickBitmap mapping
    mapping(int16 => uint256) public tickBitmap;  // 槽位 6
    
    // Slot 7: positions mapping
    mapping(bytes32 => Position.Info) public positions;  // 槽位 7
}
```

Kabu 直接读取这些槽位，无需调用合约方法！

### 4. 分层缓存策略

```rust
pub struct KabuDB {
    // L1: 内存缓存
    cache: HashMap<Address, Account>,
    
    // L2: 外部数据库（可选）
    ext_db: Option<Box<dyn Database>>,
}

impl DatabaseRef for KabuDB {
    fn storage(&mut self, address: Address, index: U256) -> Result<U256> {
        // 1. 先查内存缓存
        if let Some(account) = self.cache.get(&address) {
            if let Some(value) = account.storage.get(&index) {
                return Ok(*value);
            }
        }
        
        // 2. 查外部数据库（如果有）
        if let Some(ext_db) = &self.ext_db {
            return ext_db.storage(address, index);
        }
        
        // 3. 返回默认值
        Ok(U256::ZERO)
    }
}
```

---

## 📈 性能对比

### 启动时间

| 方法 | 初始同步时间 | 说明 |
|------|-------------|------|
| **传统方法** | 数小时到数天 | 需要扫描所有历史区块 |
| **Kabu 方法** | 秒级 | 只获取当前状态 |

### 存储需求

| 方法 | 存储大小 | 说明 |
|------|---------|------|
| **传统方法** | 数 GB 到数十 GB | 完整历史数据 |
| **Kabu 方法** | 数 MB | 只缓存活跃池子的当前状态 |

### RPC 调用

| 方法 | 初始化 | 每次计算 | 说明 |
|------|--------|---------|------|
| **传统方法** | 数百万次 | 0 | 初始同步时大量调用 |
| **Kabu 方法** | ~10 次/池 | 0-5 次 | 按需获取，有缓存 |

### 计算性能

两种方法的**计算性能相同**，因为都是在本地模拟 Uniswap V3 的逻辑。

---

## 🎯 适用场景

### Kabu 方法适合：

✅ **实时套利机器人**
- 需要快速启动
- 只关心当前状态
- 有稳定的 RPC 节点

✅ **多池子监控**
- 监控数百到数千个池子
- 存储空间有限
- 需要动态添加/删除池子

✅ **开发和测试**
- 快速迭代
- 不需要历史数据
- 可以随时重置

### 传统方法适合：

✅ **历史数据分析**
- 需要回测策略
- 研究价格历史
- 分析流动性变化

✅ **离线运行**
- 不依赖外部 RPC
- 完全自主控制
- 数据隐私要求高

✅ **高频交易**
- 极低延迟要求
- 不能容忍 RPC 延迟
- 有足够的存储和计算资源

---

## 🔧 实现细节

### 如何处理缺失的 Tick 数据？

```rust
// 在模拟过程中，如果遇到未缓存的 tick
pub fn ticks_liquidity_net<DB: DatabaseRef>(
    db: &DB, 
    address: Address, 
    tick: i32
) -> Result<i128> {
    let cell = try_read_hashmap_cell(db, &address, &U256::from(5), &tick_key)?;
    
    // 如果返回 0，可能是：
    // 1. tick 未初始化（正常）
    // 2. 数据未缓存（需要从 RPC 获取）
    
    // Kabu 的策略：
    // - 预先获取 ±4 个 word 的 tick 数据（通过 TickLens）
    // - 覆盖当前 tick 附近 2048 个 tick
    // - 对于大额交换，可能需要额外的 RPC 调用
    
    Ok(li128)
}
```

### 状态更新策略

```rust
// 当新区块到达时
async fn on_new_block(block: Block) {
    // 1. 获取区块中的状态变化
    let state_diff = get_state_diff(block).await?;
    
    // 2. 更新受影响池子的状态
    for (pool_address, changes) in state_diff {
        if let Some(pool) = market.get_pool(pool_address) {
            // 只更新变化的槽位，不重新获取所有状态
            market_state.apply_state_diff(pool_address, changes);
        }
    }
    
    // 3. 清理过期的缓存（可选）
    market_state.cleanup_old_cache();
}
```

---

## 💭 总结

### Kabu 的核心理念

**"不要重建历史，只获取当前需要的状态"**

这种方法的优势：
1. **极快的启动速度**：秒级启动，立即可用
2. **极小的存储需求**：只缓存活跃数据
3. **简单的实现**：不需要精确重现所有历史逻辑
4. **始终最新**：直接从链上获取最新状态

代价：
1. **依赖 RPC 节点**：需要稳定、快速的节点
2. **无法回测**：没有历史数据
3. **潜在的延迟**：首次计算可能需要 RPC 调用

### 为什么这种方法适合 MEV 机器人？

1. **MEV 机器人只关心当前**：不需要历史数据
2. **需要监控大量池子**：传统方法存储成本太高
3. **需要快速启动**：市场机会稍纵即逝
4. **有自己的节点**：可以使用 Reth 嵌入式节点，RPC 调用成本低

### 技术亮点

1. **debug_traceCall 的巧妙使用**：一次调用获取所有访问的存储
2. **TickLens 批量获取**：减少 RPC 调用次数
3. **直接存储槽访问**：绕过合约调用，更高效
4. **按需加载**：只在需要时获取数据
5. **分层缓存**：内存 + 可选的外部数据库

这是一个**非常聪明的工程权衡**，完美适配了 MEV 机器人的使用场景！🎉
