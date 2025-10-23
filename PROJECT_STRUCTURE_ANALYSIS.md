# Kabu 项目结构详细分析

## 📋 项目概述

**Kabu** 是一个用 Rust 编写的 MEV（Maximum Extractable Value，最大可提取价值）套利机器人，专注于以太坊区块链的 backrunning 策略。该项目是 [loom](https://github.com/dexloom/loom) 的硬分叉和现代化重构版本，目标是适配最新的 revm、reth 和 alloy 生态系统。

### 核心特点
- 🏗️ **组件化架构**：基于 trait 的组件系统，替代了原有的 Actor 模型
- 🔧 **深度集成 Reth**：最大化复用 Paradigm 的 Reth 节点基础设施
- ⚡ **高性能设计**：针对低延迟套利检测和执行进行优化
- 🎯 **类型安全**：充分利用 Rust 类型系统确保正确性
- 🔌 **模块化设计**：清晰的数据类型、业务逻辑和基础设施分离

### 运行模式
1. **Node 模式**（推荐）：嵌入式 Reth 节点，直接访问节点内部和数据库
2. **Remote 模式**：通过 JSON-RPC 连接外部 Reth/Geth 节点

---

## 🏛️ 整体架构

### 架构设计原则

```
┌─────────────────────────────────────────────────────────────┐
│                    Kabu MEV Bot 架构                         │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│  ┌──────────────┐    ┌──────────────┐    ┌──────────────┐  │
│  │   Node 层    │───▶│  Component   │───▶│  Strategy    │  │
│  │  (Reth集成)  │    │   (组件系统)  │    │   (策略层)    │  │
│  └──────────────┘    └──────────────┘    └──────────────┘  │
│         │                    │                    │         │
│         ▼                    ▼                    ▼         │
│  ┌──────────────┐    ┌──────────────┐    ┌──────────────┐  │
│  │   Types      │    │   DeFi       │    │  Execution   │  │
│  │  (类型系统)   │    │  (协议集成)   │    │  (执行层)     │  │
│  └──────────────┘    └──────────────┘    └──────────────┘  │
│                                                              │
└─────────────────────────────────────────────────────────────┘
```

### 消息流程

```
区块/内存池事件
    ↓
StateChangeArbSearcher (状态变化套利搜索)
    ↓
SwapCompose (交换组合准备)
    ↓
Merger Components (合并优化)
    ↓
EvmEstimator (EVM 估算)
    ↓
SwapRouter (路由编码)
    ↓
SignersComponent (签名)
    ↓
FlashbotsBroadcast (广播到 Flashbots)
```

---

## 📁 目录结构详解

### 根目录文件

```
kabu/
├── Cargo.toml              # Workspace 配置，定义所有 crate 成员
├── Cargo.lock              # 依赖锁定文件
├── Makefile                # 构建和测试命令
├── README.md               # 项目说明
├── CLAUDE.md               # AI 开发指南
├── CONTRIBUTING.md         # 贡献指南
├── LICENSE-APACHE          # Apache 2.0 许可证
├── LICENSE-MIT             # MIT 许可证
├── config.example.toml     # 配置文件示例
├── rust-toolchain.toml     # Rust 工具链版本 (1.89)
├── rustfmt.toml            # 代码格式化配置
├── taplo.toml              # TOML 格式化配置
├── deny.toml               # 依赖审计配置
├── diesel.toml             # 数据库 ORM 配置
└── book.toml               # mdBook 文档配置
```

---

## 🔧 核心模块详解

### 1. `/bin` - 可执行程序

#### `bin/kabu/` - 主程序
**作用**：Kabu MEV 机器人的主入口点

**核心功能**：
- 解析命令行参数（Node 模式 vs Remote 模式）
- 初始化 Reth 节点或 RPC 连接
- 配置数据库连接和迁移
- 启动所有 MEV 组件
- 管理组件生命周期

**关键文件**：
- `src/main.rs` - 主入口，包含两种启动模式
- `src/arguments.rs` - 命令行参数定义

**启动流程**：
```rust
// Node 模式
Cli::parse().run(|builder, kabu_args| {
    // 1. 加载配置
    let config = KabuConfig::load_from_file(kabu_args.kabu_config)?;
    
    // 2. 启动 Reth 节点
    let node = builder.launch().await?;
    
    // 3. 初始化 Kabu 组件
    start_kabu_mev(...).await
})

// Remote 模式
// 1. 连接 WebSocket RPC
// 2. 创建 RPC Provider
// 3. 启动 Kabu 组件（无嵌入式节点）
```

#### `bin/keys/` - 密钥管理工具
**作用**：生成和管理用于签名交易的加密密钥

---

### 2. `/crates` - 核心库代码

#### 2.1 `crates/core/` - 核心基础设施

##### `core/components/` ⭐ 核心组件系统
**作用**：定义组件抽象和构建器模式

**核心 Trait**：
```rust
pub trait Component: Send + Sync + 'static {
    fn spawn(self, executor: TaskExecutor) -> Result<()>;
    fn spawn_boxed(self: Box<Self>, executor: TaskExecutor) -> Result<()>;
    fn name(&self) -> &'static str;
}
```

**关键文件**：
- `traits.rs` - Component trait 定义
- `builder.rs` - KabuBuildContext 和构建器
- `kabu_node.rs` - KabuNode trait
- `kabu_builder.rs` - 节点构建器
- `node.rs` - KabuEthereumNode 实现

**设计模式**：
- Builder 模式用于组件配置
- 统一的 `MevComponentChannels` 进行通信
- TaskExecutor 管理异步任务

##### `core/blockchain/`
**作用**：区块链状态管理和事件分发

**核心结构**：
```rust
pub struct Blockchain {
    chain_id: u64,
    // 各种 broadcast channels
    market_events_channel: broadcast::Sender<MarketEvents>,
    mempool_events_channel: broadcast::Sender<MempoolEvents>,
    // ...
}

pub struct BlockchainState<DB, P> {
    market_state: Arc<RwLock<MarketState<DB>>>,
    mempool: Arc<RwLock<Mempool>>,
    block_history: Arc<RwLock<BlockHistory>>,
    // ...
}
```

**职责**：
- 管理所有组件间通信的 channel
- 维护区块链状态（市场、内存池、历史）
- 提供统一的事件订阅接口

##### `core/config/`
**作用**：配置文件解析和管理

**配置结构**：
```toml
[remote_node]
ws_url = "ws://localhost:8546"

[database]
url = "postgresql://user:pass@localhost/kabu"

multicaller_address = "0x..."

[influxdb]
url = "http://localhost:8086"
```

##### `core/mempool/`
**作用**：内存池交易管理

**功能**：
- 跟踪待处理交易
- 监控交易状态变化
- 提供交易查询接口

##### `core/block-history/`
**作用**：历史区块数据缓存

**用途**：
- 存储最近的区块信息
- 支持回测和分析
- 提供历史状态查询

##### `core/router/`
**作用**：交易路由和编码

**功能**：
- 将 Swap 路径编码为交易
- 管理不同的编码策略
- 优化 gas 使用

##### `core/node/`
**作用**：节点配置和上下文管理

**核心结构**：
```rust
pub struct KabuContext<RethProvider, RpcProvider, EvmConfig, DB> {
    pub reth_provider: RethProvider,
    pub rpc_provider: RpcProvider,
    pub evm_config: EvmConfig,
    pub blockchain: Blockchain,
    pub blockchain_state: BlockchainState<DB, EthPrimitives>,
    pub node_config: NodeConfig,
    pub channels: MevComponentChannels<DB>,
}
```

---

#### 2.2 `crates/types/` - 类型系统 ⭐

类型系统分为三个独立的 crate，实现模块化和清晰的依赖关系。

##### `types/entities/` - 实体类型
**作用**：定义核心区块链实体和配置

**主要类型**：
- `Block` - 区块信息
- `Transaction` - 交易数据
- `Account` - 账户状态
- `StrategyConfig` - 策略配置 trait
- `PoolsConfig` - 池加载配置

##### `types/market/` - 市场类型
**作用**：市场结构和交易路径

**核心类型**：
```rust
// Token - ERC20 代币
pub struct Token {
    address: Address,
    symbol: String,
    decimals: u8,
    basic: bool,  // 是否为基础代币（WETH等）
}

// Pool trait - 统一的池接口
pub trait Pool {
    fn get_address(&self) -> Address;
    fn get_tokens(&self) -> Vec<Address>;
    fn calculate_out_amount(&self, state_db: &DB, env: Env, token_address_from: &Address, token_address_to: &Address, in_amount: U256) -> Result<(U256, u64), ErrReport>;
    // ...
}

// Market - 代币和池的注册表
pub struct Market {
    tokens: HashMap<Address, Token>,
    pools: HashMap<Address, PoolWrapper>,
    // ...
}

// SwapPath - 多池交易路径
pub struct SwapPath {
    pools: Vec<Address>,
    tokens: Vec<Address>,
}
```

**关键文件**：
- `token.rs` - 代币定义
- `pool.rs` - Pool trait
- `market.rs` - 市场注册表
- `swap_path.rs` - 交易路径
- `swap_path_builder.rs` - 路径构建器
- `swap_direction.rs` - 交易方向
- `pool_id.rs` - 池标识符
- `market_state.rs` - 市场状态管理

##### `types/swap/` - 交换类型
**作用**：执行和利润跟踪

**核心类型**：
```rust
// Swap - 可执行的套利交易
pub struct Swap {
    path: SwapPath,
    amount_in: U256,
    amount_out: U256,
    gas: u64,
    tips: Tips,
}

// SwapLine - 带金额的路径
pub struct SwapLine {
    path: SwapPath,
    amount_in: U256,
    amount_out: U256,
    gas_used: u64,
    profit: I256,
}

// SwapStep - 单个池交互
pub struct SwapStep {
    pool: Address,
    token_from: Address,
    token_to: Address,
    amount_in: U256,
    amount_out: U256,
}
```

**关键文件**：
- `swap.rs` - Swap 定义
- `swap_line.rs` - SwapLine 和计算
- `swap_step.rs` - SwapStep 定义
- `swap_encoder.rs` - 编码接口
- `tips.rs` - 小费计算
- `calculation_result.rs` - 计算结果

##### `types/blockchain/`
**作用**：区块链基础类型

**内容**：
- 区块头信息
- 交易收据
- 日志和事件

##### `types/events/`
**作用**：系统事件定义

**事件类型**：
```rust
pub enum MarketEvents {
    BlockHeaderUpdate { block_number, block_hash, timestamp },
    BlockStateUpdate { block_hash },
    PoolUpdate { pool_address },
    // ...
}

pub enum MempoolEvents {
    NewTransaction { tx_hash },
    TransactionUpdate { tx_hash, status },
    // ...
}

pub enum HealthEvent {
    PoolError { pool_address, error },
    ComponentHealth { component, status },
}
```

---

#### 2.3 `crates/strategy/` - 策略层 ⭐

##### `strategy/backrun/` - Backrunning 策略
**作用**：状态变化套利检测的核心逻辑

**核心组件**：
```rust
// StateChangeArbSearcher - 主要套利搜索器
pub struct StateChangeArbSearcherComponent<DB> {
    config: BackrunConfig,
    channels: MevComponentChannels<DB>,
    market_state: Arc<RwLock<MarketState<DB>>>,
}
```

**关键文件**：
- `state_change_arb_searcher.rs` - 主搜索逻辑
- `block_state_change_processor.rs` - 区块状态变化处理
- `pending_tx_state_change_processor.rs` - 待处理交易处理
- `swap_calculator.rs` - 利润计算
- `affected_pools_*.rs` - 受影响池的检测
- `backrun_config.rs` - 策略配置

**工作流程**：
1. 监听 `StateUpdateEvent`
2. 识别受影响的池
3. 构建可能的交换路径
4. 并行计算每条路径的利润
5. 发送有利可图的交换到下一阶段

**并行处理**：
```rust
thread_pool.install(|| {
    swap_paths.into_par_iter().for_each_with(context, |ctx, path| {
        // 并行计算每条路径
        if let Ok(swap_line) = calculate_swap(path, ctx) {
            if swap_line.profit > min_profit {
                send_to_next_stage(swap_line);
            }
        }
    });
});
```

##### `strategy/merger/` - 交换合并优化
**作用**：优化和合并多个套利机会

**合并策略**：
- `SamePathMerger` - 合并相同路径的交换
- `DiffPathMerger` - 合并不同路径的交换
- `ArbSwapPathMerger` - 多路径套利合并

---

#### 2.4 `crates/defi/` - DeFi 协议集成

##### `defi/pools/` ⭐ 池实现
**作用**：各种 DEX 协议的池实现

**支持的协议**：
- **UniswapV2** (`uniswapv2pool.rs`)
  - 恒定乘积做市商 (x * y = k)
  - 0.3% 手续费
  
- **UniswapV3** (`uniswapv3pool.rs`)
  - 集中流动性
  - 多档手续费 (0.01%, 0.05%, 0.3%, 1%)
  - Tick 数学计算
  
- **Curve** (`curvepool.rs`)
  - 稳定币优化的 AMM
  - 多种池类型（2pool, 3pool, metapool）
  
- **Maverick** (`maverickpool.rs`)
  - 动态流动性分布
  
- **PancakeV3** (`pancakev3pool.rs`)
  - PancakeSwap V3 实现

**Pool Trait 实现**：
```rust
impl Pool for UniswapV2Pool {
    fn calculate_out_amount(&self, state_db: &DB, env: Env, token_from: &Address, token_to: &Address, amount_in: U256) -> Result<(U256, u64)> {
        // 1. 从状态数据库读取储备金
        let (reserve_in, reserve_out) = self.get_reserves(state_db)?;
        
        // 2. 应用恒定乘积公式
        let amount_out = (amount_in * 997 * reserve_out) / (reserve_in * 1000 + amount_in * 997);
        
        // 3. 估算 gas
        let gas = 100_000;
        
        Ok((amount_out, gas))
    }
}
```

**子模块**：
- `loaders/` - 池发现和加载
- `state_readers/` - 状态读取器
- `protocols/` - 协议特定逻辑
- `db_reader/` - 数据库读取
- `virtual_impl/` - 虚拟池实现

##### `defi/abi/`
**作用**：智能合约 ABI 定义

**内容**：
- ERC20 接口
- DEX 路由器接口
- 池合约接口
- Multicaller 合约

##### `defi/market/`
**作用**：市场状态管理组件

**功能**：
- 池发现和注册
- 代币信息管理
- 市场状态更新

##### `defi/preloader/`
**作用**：初始市场状态加载

**功能**：
- 从数据库加载历史池
- 从链上发现新池
- 初始化池状态

##### `defi/health-monitor/`
**作用**：池健康监控

**功能**：
- 跟踪池错误
- 移除不健康的池
- 报告池状态

##### `defi/price/`
**作用**：价格计算和预言机

**功能**：
- 代币价格计算
- 价格路径查找
- 价格更新

##### `defi/address-book/`
**作用**：已知地址注册表

**内容**：
- 常用代币地址（WETH, USDC, DAI等）
- 工厂合约地址
- 路由器地址

##### `defi/uniswap-v3-math/`
**作用**：UniswapV3 数学库

**功能**：
- Tick 计算
- 流动性计算
- 价格转换

---

#### 2.5 `crates/execution/` - 执行层

##### `execution/estimator/` ⭐
**作用**：EVM 模拟和 gas 估算

**核心功能**：
```rust
pub struct EvmEstimator<DB> {
    db: DB,
}

impl<DB> EvmEstimator<DB> {
    pub fn estimate_swap(&self, swap: &Swap) -> Result<EstimationResult> {
        // 1. 创建 EVM 实例
        let mut evm = Evm::builder()
            .with_db(self.db.clone())
            .build();
        
        // 2. 编码交易数据
        let tx_data = encode_swap(swap);
        
        // 3. 执行模拟
        let result = evm.transact()?;
        
        // 4. 分析结果
        Ok(EstimationResult {
            success: result.is_success(),
            gas_used: result.gas_used(),
            output: result.output(),
        })
    }
}
```

**用途**：
- 交易成功率预测
- 精确 gas 估算
- 输出金额验证

##### `execution/multicaller/` ⭐
**作用**：批量调用合约和编码

**Multicaller 合约**：
自定义智能合约，支持：
- 批量代币交换
- 原子性执行
- Gas 优化
- 利润提取

**编码器**：
```rust
pub struct MulticallerSwapEncoder {
    multicaller_address: Address,
}

impl SwapEncoder for MulticallerSwapEncoder {
    fn encode(&self, swap: &Swap) -> Result<Bytes> {
        // 将 SwapPath 编码为 multicaller 调用数据
        let mut calls = Vec::new();
        
        for step in swap.steps() {
            calls.push(encode_swap_step(step));
        }
        
        encode_multicall(calls)
    }
}
```

---

#### 2.6 `crates/evm/` - EVM 相关

##### `evm/db/` ⭐
**作用**：EVM 数据库抽象

**核心结构**：
```rust
// AlloyDB - 通过 Alloy Provider 访问链上状态
pub struct AlloyDB<P> {
    provider: P,
    block_id: BlockId,
}

// KabuDB - 内存缓存 + 外部数据库
pub struct KabuDB {
    cache: HashMap<Address, Account>,
    ext_db: Option<Box<dyn Database>>,
}

// InMemoryDB - 纯内存数据库
pub struct InMemoryDB {
    accounts: HashMap<Address, Account>,
    block_hashes: HashMap<u64, B256>,
}
```

**Database Trait**：
```rust
pub trait Database {
    fn basic(&mut self, address: Address) -> Result<Option<AccountInfo>>;
    fn code_by_hash(&mut self, code_hash: B256) -> Result<Bytecode>;
    fn storage(&mut self, address: Address, index: U256) -> Result<U256>;
    fn block_hash(&mut self, number: u64) -> Result<B256>;
}
```

**用途**：
- EVM 模拟的状态访问
- 状态缓存和优化
- Fork 数据库支持

##### `evm/utils/`
**作用**：EVM 工具函数

**功能**：
- 地址计算
- 存储槽计算
- 编码/解码工具

---

#### 2.7 `crates/broadcast/` - 广播层

##### `broadcast/accounts/`
**作用**：账户和签名者管理

**核心组件**：
```rust
pub struct TxSigners {
    signers: Vec<PrivateKeySigner>,
    nonce_and_balance: AccountNonceAndBalanceState,
}

pub struct AccountNonceAndBalanceState {
    accounts: HashMap<Address, AccountState>,
}

pub struct AccountState {
    nonce: u64,
    balance: U256,
    pending_txs: Vec<TxHash>,
}
```

**功能**：
- 私钥管理
- Nonce 跟踪
- 余额监控
- 交易签名

##### `broadcast/broadcaster/`
**作用**：交易广播

**广播目标**：
- Flashbots（MEV-Boost）
- 公共内存池
- 私有中继

**配置**：
```rust
pub struct BroadcasterConfig {
    flashbots_relay: Option<String>,
    private_relay: Option<String>,
    public_mempool: bool,
}
```

---

#### 2.8 `crates/node/` - 节点集成

##### `node/reth-api/` ⭐
**作用**：Reth 节点 API 封装

**核心 Trait**：
```rust
pub trait KabuRethFullProvider<N: NodeTypes> {
    fn subscribe_to_canonical_state(&self) -> CanonStateNotifications;
    fn get_block(&self, id: BlockId) -> Result<Option<Block>>;
    fn get_transaction(&self, hash: TxHash) -> Result<Option<Transaction>>;
    // ...
}
```

**功能**：
- 区块订阅
- 交易查询
- 状态访问
- 事件通知

##### `node/exex/`
**作用**：Reth Execution Extension (ExEx) 集成

**ExEx 模式**：
- 作为 Reth 节点的扩展运行
- 直接访问节点内部状态
- 最低延迟

**Mempool Worker**：
```rust
pub async fn mempool_worker(pool: Pool, blockchain: Blockchain) {
    let mut stream = pool.new_pending_pool_transactions_listener();
    
    while let Some(tx_hash) = stream.next().await {
        blockchain.mempool_events_channel()
            .send(MempoolEvents::NewTransaction { tx_hash })?;
    }
}
```

##### `node/json-rpc/`
**作用**：JSON-RPC 客户端封装

**用途**：
- Remote 模式的 RPC 调用
- WebSocket 订阅
- HTTP 请求

##### `node/debug-provider/`
**作用**：调试 RPC 方法

**方法**：
- `debug_traceTransaction`
- `debug_traceCall`
- `debug_traceBlockByNumber`

##### `node/node-config/`
**作用**：节点配置管理

---

#### 2.9 `crates/storage/` - 存储层

##### `storage/db/`
**作用**：PostgreSQL 数据库集成

**Schema**：
```sql
-- pools 表
CREATE TABLE pools (
    address VARCHAR(42) PRIMARY KEY,
    protocol VARCHAR(50),
    token0 VARCHAR(42),
    token1 VARCHAR(42),
    fee INTEGER,
    created_at TIMESTAMP,
    last_seen TIMESTAMP
);

-- transactions 表
CREATE TABLE transactions (
    hash VARCHAR(66) PRIMARY KEY,
    block_number BIGINT,
    profit NUMERIC,
    gas_used BIGINT,
    status VARCHAR(20)
);
```

**功能**：
- 池持久化
- 交易历史
- 性能指标
- 数据库迁移（Diesel）

---

#### 2.10 `crates/rpc/` - RPC 服务

##### `rpc/handler/`
**作用**：RPC 请求处理

**端点**：
- 市场状态查询
- 池信息查询
- 交易状态查询

##### `rpc/state/`
**作用**：RPC 状态管理

---

#### 2.11 `crates/metrics/`
**作用**：性能指标收集

**指标类型**：
- 套利机会数量
- 执行成功率
- Gas 使用
- 延迟统计
- 利润追踪

**集成**：
- InfluxDB 导出
- Prometheus 格式
- 日志记录

---

### 3. `/testing` - 测试套件

#### `testing/backtest-runner/` ⭐
**作用**：历史数据回测

**测试文件**：
```toml
# test_18567709.toml
[test]
block_number = 18567709
expected_profit = "1.5"  # ETH
expected_gas = 250000

[pools]
include = ["0x...", "0x..."]

[strategy]
min_profit = "0.1"
```

**功能**：
- 重放历史区块
- 验证套利检测
- 性能基准测试
- 回归测试

**运行**：
```bash
make swap-test FILE=./testing/backtest-runner/test_18567709.toml
make swap-test-all  # 运行所有测试
```

---

### 4. `/book` - 文档

**mdBook 文档结构**：
```
book/
├── introduction.md              # 项目介绍
├── getting_started.md           # 快速开始
├── architecture.md              # 架构概述
├── examples.md                  # 示例代码
├── tips_and_tricks.md           # 技巧和窍门
├── architecture/
│   ├── components.md            # 组件系统
│   ├── node_system.md           # 节点系统
│   └── state_management.md      # 状态管理
├── tips_and_tricks/
│   ├── address_book.md          # 地址簿使用
│   └── custom_messages.md       # 自定义消息
└── images/                      # 架构图
```

**在线文档**：https://cakevm.github.io/kabu/

---

### 5. `/migrations` - 数据库迁移

**Diesel 迁移文件**：
```
migrations/
├── 00000000000000_diesel_initial_setup/
│   ├── up.sql
│   └── down.sql
└── 2024XXXX_create_pools/
    ├── up.sql
    └── down.sql
```

---

## 🔄 数据流和组件交互

### 完整的套利检测和执行流程

```
1. 事件源
   ├─ Reth 节点 (ExEx)
   │  └─ CanonicalStateNotification
   └─ JSON-RPC (Remote)
      └─ WebSocket 订阅

2. 事件分发 (Blockchain)
   └─ MarketEvents::BlockStateUpdate
      └─ StateUpdateEvent

3. 套利搜索 (StateChangeArbSearcherComponent)
   ├─ 识别受影响的池
   ├─ 构建 SwapPath
   ├─ 并行计算利润
   └─ 发送 SwapComposeMessage::Prepare

4. 路径优化 (Merger Components)
   ├─ SamePathMerger
   ├─ DiffPathMerger
   └─ 发送优化后的 Swap

5. EVM 估算 (EvmEstimatorComponent)
   ├─ 模拟执行
   ├─ 验证利润
   └─ 发送 SwapComposeMessage::Estimated

6. 路由编码 (SwapRouterComponent)
   ├─ MulticallerSwapEncoder
   └─ 生成交易数据

7. 签名 (SignersComponent)
   ├─ Nonce 管理
   ├─ 签名交易
   └─ 发送 SwapComposeMessage::Ready

8. 广播 (FlashbotsBroadcastComponent)
   ├─ 构建 Bundle
   ├─ 提交到 Flashbots
   └─ 监控状态

9. 监控和记录
   ├─ PoolHealthMonitorComponent
   ├─ MetricsRecorderComponent
   └─ InfluxDbWriterComponent
```

### 组件通信图

```
┌─────────────────────────────────────────────────────────────┐
│                  MevComponentChannels                        │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│  market_events ────────┬──────────────────────────────┐     │
│                        │                              │     │
│                        ▼                              ▼     │
│              StateChangeArbSearcher        PoolHealthMonitor│
│                        │                                     │
│                        ▼                                     │
│  swap_compose ─────────┴──────────────────────────────┐     │
│                        │                              │     │
│                        ▼                              ▼     │
│                  MergerComponents            EvmEstimator   │
│                        │                              │     │
│                        ▼                              │     │
│  estimated_swaps ──────┴──────────────────────────────┘     │
│                        │                                     │
│                        ▼                                     │
│                  SwapRouter                                  │
│                        │                                     │
│                        ▼                                     │
│                  SignersComponent                            │
│                        │                                     │
│                        ▼                                     │
│              FlashbotsBroadcast                              │
│                                                              │
└─────────────────────────────────────────────────────────────┘
```

---

## 🛠️ 技术栈

### 核心依赖

| 类别 | 库 | 版本 | 用途 |
|------|-----|------|------|
| **区块链** | alloy | 1.0.37 | 以太坊类型和 RPC |
| | reth | 1.8.2 | 节点基础设施 |
| | revm | 29.0.1 | EVM 执行 |
| **异步** | tokio | 1.44.2 | 异步运行时 |
| | async-trait | 0.1.68 | 异步 trait |
| **并发** | rayon | 1.7 | 数据并行 |
| **数据库** | diesel | 2.2.4 | ORM |
| | diesel-async | 0.6.1 | 异步数据库 |
| | bb8 | 0.9.0 | 连接池 |
| **Web** | axum | 0.8.4 | HTTP 服务器 |
| | tower | 0.5 | 中间件 |
| **序列化** | serde | 1.0 | 序列化/反序列化 |
| | serde_json | 1.0 | JSON 支持 |
| **错误处理** | eyre | 0.6 | 错误报告 |
| | thiserror | 2.0.0 | 错误派生 |
| **日志** | tracing | 0.1.0 | 结构化日志 |
| **指标** | influxdb | 0.7.2 | 时序数据库 |

### Rust 版本
- **最低版本**：1.89
- **Edition**：2024

---

## 📊 性能优化

### 1. 并行计算
```rust
// 使用 Rayon 并行处理交换路径
thread_pool.install(|| {
    swap_paths.into_par_iter()
        .filter_map(|path| calculate_swap(path))
        .filter(|swap| swap.profit > min_profit)
        .collect()
});
```

### 2. 状态缓存
```rust
// KabuDB 多层缓存
pub struct KabuDB {
    cache: HashMap<Address, Account>,      // L1: 内存缓存
    ext_db: Option<Box<dyn Database>>,     // L2: 外部数据库
}
```

### 3. Channel 优化
- 使用 `broadcast::channel` 进行多播
- 合理设置 channel 容量
- 监控 channel 深度

### 4. 锁优化
```rust
// 最小化锁持有时间
let data = {
    let guard = shared_state.read().await;
    guard.clone_needed_data()
}; // 锁在此处释放

// 处理数据（无锁）
process(data);
```

---

## 🔐 安全考虑

### 1. 私钥管理
- 使用加密存储
- 支持硬件钱包（计划中）
- Nonce 管理防止重放

### 2. 交易安全
- EVM 模拟验证
- Gas 限制检查
- 利润阈值验证

### 3. 网络安全
- Flashbots 私有中继
- TLS 加密通信
- 速率限制

---

## 🚀 开发路线图

### 已完成 ✅
- [x] 移除 `KabuDataTypes`
- [x] 移除 Actor 模型，使用基于 trait 的组件
- [x] 移除 topology，简化配置
- [x] 重构为组件化架构

### 进行中 🛠️
- [ ] 重构额外的数据库池缓存层，使其可选
- [ ] 使组件可替换为自定义实现
- [ ] 使复杂的套利策略工作

### 计划中 📋
- [ ] 支持更多 DEX 协议
- [ ] 改进 gas 优化
- [ ] 增强监控和告警
- [ ] Web UI 仪表板
- [ ] 多链支持

---

## 📚 学习资源

### 内部文档
1. **CLAUDE.md** - AI 开发指南，包含：
   - 常用命令
   - 架构概述
   - 组件创建模板
   - 最佳实践

2. **book/** - 完整文档：
   - 架构设计
   - 组件系统
   - 示例代码
   - 技巧和窍门

### 外部资源
- [Reth Book](https://paradigmxyz.github.io/reth/)
- [Alloy Documentation](https://alloy.rs/)
- [REVM Documentation](https://github.com/bluealloy/revm)
- [MEV 研究](https://www.mev.wiki/)

---

## 🤝 贡献指南

### 开发流程
1. Fork 项目
2. 创建功能分支
3. 编写代码和测试
4. 运行 `make pre-release`
5. 提交 Pull Request

### 代码规范
```bash
# 格式化
make fmt

# Linting
make clippy

# 类型检查
make check

# 清理未使用依赖
make udeps

# 完整检查
make pre-release
```

### 测试
```bash
# 单元测试
make test

# 回测
make swap-test FILE=./testing/backtest-runner/test_18567709.toml

# 所有回测
make swap-test-all
```

---

## 📞 社区

- **Telegram**: https://t.me/joinkabu
- **GitHub**: https://github.com/cakevm/kabu
- **文档**: https://cakevm.github.io/kabu/

---

## 📄 许可证

双重许可：
- Apache License 2.0
- MIT License

---

## 🙏 致谢

- **dexloom** - 原始 loom 项目
- **Paradigm** - Reth 和相关基础设施
- **Alloy 团队** - 以太坊 Rust 库
- **REVM 团队** - EVM 实现

---

## 总结

Kabu 是一个**高度模块化、性能优化的 MEV 套利机器人**，具有以下特点：

### 核心优势
1. **现代化架构**：基于 trait 的组件系统，清晰的模块边界
2. **深度集成**：充分利用 Reth、Alloy 和 REVM 生态
3. **高性能**：并行计算、多层缓存、优化的数据结构
4. **类型安全**：Rust 类型系统保证正确性
5. **可扩展**：易于添加新协议、策略和组件

### 适用场景
- **学习 MEV**：完整的套利机器人实现
- **研究开发**：可定制的组件和策略
- **生产部署**：经过优化的执行引擎（需进一步测试）

### 关键模块
- **组件系统** (`crates/core/components/`) - 架构基础
- **类型系统** (`crates/types/`) - 数据模型
- **策略层** (`crates/strategy/backrun/`) - 套利逻辑
- **池实现** (`crates/defi/pools/`) - DEX 集成
- **执行层** (`crates/execution/`) - EVM 模拟和编码

这是一个**活跃开发中的项目**，欢迎贡献和反馈！
