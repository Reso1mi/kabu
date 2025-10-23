# Kabu 池子加载时机与新池子监控机制分析

## 📋 目录
1. [池子加载的三个时机](#池子加载的三个时机)
2. [新池子实时监控机制](#新池子实时监控机制)
3. [事件识别与分类](#事件识别与分类)
4. [完整数据流](#完整数据流)
5. [代码实现细节](#代码实现细节)
6. [性能与可靠性](#性能与可靠性)

---

## 🎯 池子加载的三个时机

Kabu 项目在三个不同的时机加载池子，每个时机有不同的目的和实现方式：

### 1️⃣ **启动时：历史池子加载** (HistoryPoolLoaderComponent)

**时机**：程序启动时，在策略组件启动之前

**目的**：快速加载已知的历史池子，建立初始市场状态

**实现位置**：
- `crates/defi/market/src/history_pool_loader_component.rs`
- `crates/core/node/src/defaults.rs` (第 250-256 行)

**配置参数**：
```rust
let history_loader = HistoryPoolLoaderComponent::new(
    ctx.provider.clone(),
    pool_loaders,
    0,    // start_block: 从区块 0 开始扫描
    1000, // block_batch_size: 每批处理 1000 个区块
    10,   // max_batches: 最多处理 10 批 = 10000 个区块
);
```

**工作流程**：
```
启动 → 扫描历史区块 (0-10000) → 
解析池子创建事件 → 批量加载池子数据 → 
添加到 Market → 完成初始化
```

**特点**：
- ✅ 一次性执行，不持续运行
- ✅ 批量处理，效率高
- ✅ 可配置扫描范围
- ⚠️ 只扫描有限的历史区块（默认 10000 个）

---

### 2️⃣ **运行时：新池子实时监控** (NewPoolLoaderComponent)

**时机**：程序运行期间，每当有新区块被确认时

**目的**：实时发现新创建的池子，保持市场数据最新

**实现位置**：
- `crates/defi/market/src/new_pool_actor.rs`
- 订阅 Reth 节点的 `CanonStateNotification`

**工作流程**：
```
新区块确认 → CanonStateNotification 事件 → 
提取所有 logs → 解析池子创建事件 → 
发送 LoomTask::FetchAndAddPools → 
PoolLoaderActor 处理 → 加载池子 → 
发送 MarketEvents::NewPoolLoaded
```

**核心代码**：
```rust
// crates/defi/market/src/new_pool_actor.rs
pub async fn new_pool_worker<P, N>(
    client: P, 
    pools_loaders: Arc<PoolLoaders<P, N>>, 
    tasks_tx: broadcast::Sender<LoomTask>
) {
    // 订阅 canonical state 通知
    let mut stream = client.canonical_state_stream();
    
    while let Some(notification) = stream.next().await {
        match notification {
            // 处理链重组
            CanonStateNotification::Reorg { old: _, new } => {
                process_canonical_chain(new, &pools_loaders, &tasks_tx).await;
            }
            // 处理新区块提交
            CanonStateNotification::Commit { new } => {
                process_canonical_chain(new, &pools_loaders, &tasks_tx).await;
            }
        }
    }
}
```

**特点**：
- ✅ **实时监控**：每个新区块都会被检查
- ✅ **自动发现**：无需手动配置池子地址
- ✅ **支持重组**：处理链重组情况
- ✅ **零延迟**：直接从 Reth 节点获取数据

---

### 3️⃣ **按需加载：协议池子加载器** (ProtocolPoolLoaderComponent)

**时机**：根据协议特定的发现机制

**目的**：支持特殊协议的池子发现（如 Curve 的注册表）

**实现位置**：
- `crates/defi/market/src/protocol_pool_loader_component.rs`

**特点**：
- 🔧 协议特定的加载逻辑
- 🔧 可选组件，不是所有协议都需要

---

## 🔍 新池子实时监控机制

### 监控架构

```
┌─────────────────────────────────────────────────────────────┐
│                      Reth 节点                               │
│  ┌──────────────────────────────────────────────────────┐   │
│  │  Execution Extension (ExEx)                          │   │
│  │  - 监听区块执行                                       │   │
│  │  - 生成 CanonStateNotification                       │   │
│  └──────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
                            │
                            │ CanonStateNotification
                            ▼
┌─────────────────────────────────────────────────────────────┐
│              NewPoolLoaderComponent                          │
│  ┌──────────────────────────────────────────────────────┐   │
│  │  new_pool_worker()                                   │   │
│  │  - 订阅 canonical_state_stream()                     │   │
│  │  - 处理 Commit 和 Reorg 事件                         │   │
│  └──────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────┘
                            │
                            │ 提取 logs
                            ▼
┌─────────────────────────────────────────────────────────────┐
│              process_canonical_chain()                       │
│  - 从 execution_outcome 获取 receipts                        │
│  - 收集所有 logs                                             │
└─────────────────────────────────────────────────────────────┘
                            │
                            │ Vec<Log>
                            ▼
┌─────────────────────────────────────────────────────────────┐
│              process_log_entries()                           │
│  - 遍历所有 logs                                             │
│  - 调用 determine_pool_class()                               │
│  - 去重（HashMap）                                           │
└─────────────────────────────────────────────────────────────┘
                            │
                            │ LoomTask::FetchAndAddPools
                            ▼
┌─────────────────────────────────────────────────────────────┐
│              PoolLoaderActor                                 │
│  - 并发加载池子数据（最多 20 个并发）                        │
│  - 获取池子状态                                              │
│  - 添加到 Market 和 MarketState                              │
└─────────────────────────────────────────────────────────────┘
                            │
                            │ MarketEvents::NewPoolLoaded
                            ▼
┌─────────────────────────────────────────────────────────────┐
│              Strategy Components                             │
│  - StateChangeArbComponent                                   │
│  - 其他订阅 market_events 的组件                             │
└─────────────────────────────────────────────────────────────┘
```

---

## 🏷️ 事件识别与分类

### 事件识别机制

Kabu 通过 **事件签名匹配** 来识别池子相关的事件：

#### UniswapV3 事件识别

```rust
// crates/defi/pools/src/loaders/uniswap3.rs
fn get_pool_class_by_log(&self, log_entry: &Log) -> Option<(PoolId, PoolClass)> {
    match IUniswapV3PoolEvents::decode_log(&log_entry) {
        Ok(event) => match event.data {
            // 识别这些事件说明这是一个 UniswapV3 池子
            IUniswapV3PoolEvents::Swap(_)       // 交换事件
            | IUniswapV3PoolEvents::Mint(_)     // 添加流动性
            | IUniswapV3PoolEvents::Burn(_)     // 移除流动性
            | IUniswapV3PoolEvents::Initialize(_) // 初始化
                => Some((PoolId::Address(log_entry.address), PoolClass::UniswapV3)),
            _ => None,
        },
        Err(_) => None,
    }
}
```

#### UniswapV2 事件识别

```rust
// crates/defi/pools/src/loaders/uniswap2.rs
fn get_pool_class_by_log(&self, log_entry: &Log) -> Option<(PoolId, PoolClass)> {
    match IUniswapV2PairEvents::decode_log(&log_entry) {
        Ok(event) => match event.data {
            IUniswapV2PairEvents::Swap(_)   // 交换事件
            | IUniswapV2PairEvents::Mint(_) // 添加流动性
            | IUniswapV2PairEvents::Burn(_) // 移除流动性
            | IUniswapV2PairEvents::Sync(_) // 同步储备量
                => Some((PoolId::Address(log_entry.address), PoolClass::UniswapV2)),
            _ => None,
        },
        Err(_) => None,
    }
}
```

### 支持的事件类型

| 协议 | 监控的事件 | 说明 |
|------|-----------|------|
| **UniswapV2** | `Swap`, `Mint`, `Burn`, `Sync` | 任何交易活动都会被捕获 |
| **UniswapV3** | `Swap`, `Mint`, `Burn`, `Initialize` | 包括初始化事件 |
| **Maverick** | `PoolCreated` | 从工厂合约监听 |
| **Curve** | 暂不支持 log 监听 | 需要协议特定加载器 |

### 关键特性

1. **不依赖 PoolCreated 事件**
   - 传统方法：只监听工厂合约的 `PoolCreated` 事件
   - Kabu 方法：监听池子合约本身的交易事件（`Swap`, `Mint`, `Burn`）
   - 优势：即使错过了创建事件，只要池子有交易活动就能被发现

2. **自动协议识别**
   ```rust
   // crates/defi/market/src/logs_parser.rs
   pub async fn process_log_entries<P, N>(
       log_entries: Vec<Log>,
       pool_loaders: &PoolLoaders<P, N>,
       tasks_tx: broadcast::Sender<LoomTask>,
   ) {
       let mut processed_pools = HashMap::new();
       
       for log_entry in log_entries.into_iter() {
           // 遍历所有注册的 loader，自动识别协议
           if let Some((pool_id, pool_class)) = pool_loaders.determine_pool_class(&log_entry) {
               // 去重：同一个池子只处理一次
               if processed_pools.insert(log_entry.address, true).is_some() {
                   continue;
               }
               pool_to_fetch.push((pool_id, pool_class));
           }
       }
       
       // 批量发送加载任务
       tasks_tx.send(LoomTask::FetchAndAddPools(pool_to_fetch))?;
   }
   ```

3. **去重机制**
   - 使用 `HashMap` 跟踪已处理的池子地址
   - 同一个区块中，同一个池子只会被加载一次
   - 避免重复的 RPC 调用

---

## 🔄 完整数据流

### 从新区块到策略执行

```
┌─────────────────────────────────────────────────────────────┐
│ 1. 新区块被 Reth 节点执行                                     │
│    - 区块号: 18,500,000                                      │
│    - 包含 200 笔交易                                          │
│    - 生成 500 个 logs                                        │
└─────────────────────────────────────────────────────────────┘
                            │
                            ▼
┌─────────────────────────────────────────────────────────────┐
│ 2. CanonStateNotification::Commit 事件                       │
│    - 包含 execution_outcome                                  │
│    - 包含所有 receipts 和 logs                               │
└─────────────────────────────────────────────────────────────┘
                            │
                            ▼
┌─────────────────────────────────────────────────────────────┐
│ 3. NewPoolLoaderComponent 接收通知                           │
│    - 提取所有 logs (500 个)                                  │
│    - 调用 process_log_entries()                              │
└─────────────────────────────────────────────────────────────┘
                            │
                            ▼
┌─────────────────────────────────────────────────────────────┐
│ 4. 事件解析与分类                                            │
│    - 遍历 500 个 logs                                        │
│    - 识别出 3 个新池子：                                      │
│      • 0xABCD...1234 (UniswapV3, Swap 事件)                 │
│      • 0xEF01...5678 (UniswapV2, Mint 事件)                 │
│      • 0x9ABC...DEF0 (UniswapV3, Initialize 事件)           │
└─────────────────────────────────────────────────────────────┘
                            │
                            ▼
┌─────────────────────────────────────────────────────────────┐
│ 5. 发送加载任务                                              │
│    tasks_tx.send(LoomTask::FetchAndAddPools([               │
│        (PoolId::Address(0xABCD...1234), PoolClass::UniswapV3),│
│        (PoolId::Address(0xEF01...5678), PoolClass::UniswapV2),│
│        (PoolId::Address(0x9ABC...DEF0), PoolClass::UniswapV3) │
│    ]))                                                       │
└─────────────────────────────────────────────────────────────┘
                            │
                            ▼
┌─────────────────────────────────────────────────────────────┐
│ 6. PoolLoaderActor 处理任务                                  │
│    - 并发加载 3 个池子（Semaphore 限制并发数）                │
│    - 对每个池子：                                            │
│      a. 调用 fetch_pool_by_id()                              │
│      b. RPC 调用获取池子数据 (token0, token1, fee, etc.)     │
│      c. 获取当前状态 (slot0, liquidity, etc.)                │
│      d. 添加到 Market                                        │
│      e. 获取 RequiredState 并应用到 MarketState              │
└─────────────────────────────────────────────────────────────┘
                            │
                            ▼
┌─────────────────────────────────────────────────────────────┐
│ 7. 发送市场事件                                              │
│    market_events_tx.send(MarketEvents::NewPoolLoaded {       │
│        pool_id: 0xABCD...1234,                               │
│        swap_path_idx_vec: [123, 456, 789]                    │
│    })                                                        │
└─────────────────────────────────────────────────────────────┘
                            │
                            ▼
┌─────────────────────────────────────────────────────────────┐
│ 8. 策略组件响应                                              │
│    - StateChangeArbComponent 接收事件                        │
│    - 更新内部路径缓存                                         │
│    - 新池子立即可用于套利计算                                 │
└─────────────────────────────────────────────────────────────┘
```

### 时间线估算

假设在区块 18,500,000 发现新池子：

| 时间点 | 事件 | 延迟 |
|--------|------|------|
| T+0ms | 区块被 Reth 执行 | - |
| T+10ms | CanonStateNotification 发出 | ~10ms |
| T+15ms | NewPoolLoaderComponent 处理 logs | ~5ms |
| T+20ms | 识别出新池子，发送 LoomTask | ~5ms |
| T+120ms | PoolLoaderActor 完成加载（RPC 调用） | ~100ms |
| T+125ms | MarketEvents::NewPoolLoaded 发出 | ~5ms |
| T+130ms | 策略组件更新，新池子可用 | ~5ms |

**总延迟：约 130ms**（主要是 RPC 调用）

---

## 💻 代码实现细节

### 1. 事件订阅

```rust
// crates/defi/market/src/new_pool_actor.rs

impl<P, N> Component for NewPoolLoaderComponent<P, N>
where
    N: Network,
    P: Provider<N> + CanonStateSubscriptions<Primitives = EthPrimitives> + Send + Sync + Clone + 'static,
{
    fn spawn(self, executor: TaskExecutor) -> Result<()> {
        let tasks_tx = self.tasks_tx.ok_or_else(|| eyre::eyre!("tasks_tx not set"))?;
        
        // 启动 worker，订阅 canonical state 通知
        executor.spawn_critical(
            self.name(), 
            new_pool_worker(self.client, self.pool_loaders, tasks_tx)
        );
        
        Ok(())
    }
}
```

### 2. 处理链状态

```rust
async fn process_canonical_chain<P, N>(
    chain: Arc<reth_execution_types::Chain<EthPrimitives>>,
    pools_loaders: &Arc<PoolLoaders<P, N>>,
    tasks_tx: &broadcast::Sender<LoomTask>,
) {
    // 从执行结果中获取 receipts
    let receipts = chain.execution_outcome().receipts();
    
    // 收集所有 logs
    let mut all_logs = Vec::new();
    for receipt_vec in receipts {
        for receipt in receipt_vec {
            all_logs.extend(receipt.logs.clone());
        }
    }
    
    if !all_logs.is_empty() {
        debug!("Processing {} logs for new pool discovery", all_logs.len());
        if let Err(e) = process_log_entries(all_logs, pools_loaders, tasks_tx.clone()).await {
            error!("Error processing logs for new pools: {}", e);
        }
    }
}
```

### 3. 池子分类器

```rust
// crates/types/market/src/pool_loader.rs

impl<P, N, LDT> PoolLoaders<P, N, LDT> {
    pub fn determine_pool_class(&self, log_entry: &Log) -> Option<(PoolId, PoolClass)> {
        // 遍历所有注册的 loader
        for (_pool_class, pool_loader) in self.map.iter() {
            if let Some((pool_id, pool_class)) = pool_loader.get_pool_class_by_log(log_entry) {
                return Some((pool_id, pool_class));
            }
        }
        None
    }
}
```

### 4. 任务定义

```rust
// crates/types/events/src/tasks.rs

#[derive(Clone, Debug)]
pub enum LoomTask {
    FetchAndAddPools(Vec<(PoolId, PoolClass)>),
}
```

### 5. 市场事件

```rust
// crates/types/events/src/defi_events.rs

#[derive(Clone, Debug)]
pub enum MarketEvents {
    BlockHeaderUpdate { ... },
    BlockTxUpdate { ... },
    BlockStateUpdate { ... },
    
    // 新池子加载完成事件
    NewPoolLoaded { 
        pool_id: PoolId, 
        swap_path_idx_vec: Vec<usize>  // 包含这个池子的交换路径索引
    },
}
```

### 6. 组件注册

```rust
// crates/core/node/src/defaults.rs

pub struct MarketComponents<P, DB> {
    preloader: MarketStatePreloadedOneShotComponent<P, Ethereum, DB>,
    price: PriceComponent<P, Ethereum>,
    protocol_loader: ProtocolPoolLoaderComponent<P, P, Ethereum>,
    history_loader: HistoryPoolLoaderComponent<P, P, Ethereum>,
    // 注意：NewPoolLoaderComponent 通常在 Node 模式下自动启动
}

impl<P, DB> Component for MarketComponents<P, DB> {
    fn spawn(self, executor: TaskExecutor) -> Result<()> {
        self.preloader.spawn(executor.clone())?;
        self.price.spawn(executor.clone())?;
        self.protocol_loader.spawn(executor.clone())?;
        self.history_loader.spawn(executor)?;
        Ok(())
    }
}
```

---

## ⚡ 性能与可靠性

### 性能优化

1. **批量处理**
   ```rust
   // 一次性处理一个区块中的所有 logs
   let mut all_logs = Vec::new();
   for receipt_vec in receipts {
       for receipt in receipt_vec {
           all_logs.extend(receipt.logs.clone());
       }
   }
   ```

2. **去重机制**
   ```rust
   let mut processed_pools = HashMap::new();
   for log_entry in log_entries {
       if processed_pools.insert(log_entry.address, true).is_some() {
           continue;  // 跳过已处理的池子
       }
   }
   ```

3. **并发加载**
   ```rust
   // PoolLoaderActor 使用 Semaphore 控制并发
   let semaphore = Arc::new(Semaphore::new(20));  // 最多 20 个并发
   ```

4. **异步处理**
   - 池子加载不阻塞主流程
   - 使用 `tokio::spawn` 并发处理

### 可靠性保障

1. **链重组处理**
   ```rust
   match notification {
       CanonStateNotification::Reorg { old: _, new } => {
           // 处理重组，使用新链的数据
           process_canonical_chain(new, &pools_loaders, &tasks_tx).await;
       }
       CanonStateNotification::Commit { new } => {
           // 处理正常提交
           process_canonical_chain(new, &pools_loaders, &tasks_tx).await;
       }
   }
   ```

2. **错误处理**
   ```rust
   if let Err(e) = process_log_entries(all_logs, pools_loaders, tasks_tx.clone()).await {
       error!("Error processing logs for new pools: {}", e);
       // 不会导致整个系统崩溃
   }
   ```

3. **容错机制**
   - 单个池子加载失败不影响其他池子
   - RPC 调用失败会记录日志但不会 panic

### 监控指标

可以通过以下方式监控新池子发现：

```rust
// 订阅 MarketEvents
let mut market_events_rx = blockchain.market_events_channel().subscribe();

while let Ok(event) = market_events_rx.recv().await {
    match event {
        MarketEvents::NewPoolLoaded { pool_id, swap_path_idx_vec } => {
            info!("New pool discovered: {:?}, paths: {:?}", pool_id, swap_path_idx_vec);
            // 记录到 InfluxDB 或其他监控系统
        }
        _ => {}
    }
}
```

---

## 🎯 总结

### 新池子监控的关键特性

| 特性 | 实现方式 | 优势 |
|------|---------|------|
| **实时性** | 订阅 CanonStateNotification | 每个新区块都会被检查，延迟 ~130ms |
| **自动发现** | 监听池子交易事件 | 不依赖 PoolCreated，更可靠 |
| **协议无关** | PoolLoader trait | 易于扩展新协议 |
| **去重** | HashMap 跟踪 | 避免重复加载 |
| **并发** | Semaphore + tokio::spawn | 高效利用资源 |
| **容错** | 错误隔离 | 单个失败不影响整体 |
| **重组处理** | 处理 Reorg 事件 | 保证数据一致性 |

### 与传统方法对比

| 方面 | 传统方法 | Kabu 方法 |
|------|---------|----------|
| **发现方式** | 监听工厂合约 PoolCreated | 监听池子合约交易事件 |
| **可靠性** | 可能错过事件 | 只要有交易就能发现 |
| **延迟** | 依赖 RPC 轮询 | 直接从节点获取，~130ms |
| **资源消耗** | 需要持续轮询 | 事件驱动，按需处理 |
| **扩展性** | 需要知道所有工厂地址 | 自动识别协议 |

### 最佳实践

1. **启动配置**
   ```rust
   // 历史池子加载：根据需要调整范围
   let history_loader = HistoryPoolLoaderComponent::new(
       provider,
       pool_loaders,
       0,      // 从创世块开始
       10000,  // 大批次提高效率
       100,    // 加载 100 万个区块
   );
   ```

2. **监控新池子**
   ```rust
   // 订阅市场事件
   let mut rx = blockchain.market_events_channel().subscribe();
   
   tokio::spawn(async move {
       while let Ok(MarketEvents::NewPoolLoaded { pool_id, .. }) = rx.recv().await {
           info!("New pool: {:?}", pool_id);
       }
   });
   ```

3. **性能调优**
   - 调整 PoolLoaderActor 的并发数（默认 20）
   - 根据 RPC 节点性能调整批次大小
   - 使用本地 Reth 节点减少延迟

---

## 📚 相关文件

- `crates/defi/market/src/new_pool_actor.rs` - 新池子监控核心
- `crates/defi/market/src/logs_parser.rs` - 日志解析
- `crates/defi/market/src/pool_loader_actor.rs` - 池子加载执行
- `crates/defi/market/src/history_pool_loader_component.rs` - 历史池子加载
- `crates/defi/pools/src/loaders/uniswap3.rs` - UniswapV3 事件识别
- `crates/defi/pools/src/loaders/uniswap2.rs` - UniswapV2 事件识别
- `crates/types/events/src/defi_events.rs` - 市场事件定义
- `crates/types/events/src/tasks.rs` - 任务定义
- `crates/core/blockchain/src/blockchain.rs` - 事件通道定义

---

**结论**：Kabu 项目通过订阅 Reth 节点的 `CanonStateNotification` 实现了**实时、可靠、自动**的新池子监控机制。这种方法不依赖轮询，延迟低（~130ms），并且能够处理链重组等复杂情况。通过监听池子合约的交易事件而非工厂合约的创建事件，提高了发现的可靠性。
