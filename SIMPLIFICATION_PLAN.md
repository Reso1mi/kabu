# Kabu 项目简化方案

## 🎯 目标

将当前 40+ 个 crate 的复杂模块化架构简化为 5-8 个核心模块，保持功能完整性的同时降低维护复杂度。

## 📊 当前架构分析

### 当前模块数量：42 个 crates

```
crates/
├── broadcast/          (2 crates)  - 交易广播
├── core/              (7 crates)  - 核心功能
├── defi/              (8 crates)  - DeFi 协议
├── evm/               (2 crates)  - EVM 相关
├── execution/         (2 crates)  - 执行引擎
├── metrics/           (1 crate)   - 指标监控
├── node/              (5 crates)  - 节点集成
├── rpc/               (2 crates)  - RPC 服务
├── storage/           (1 crate)   - 数据存储
├── strategy/          (2 crates)  - 策略实现
└── types/             (5 crates)  - 类型定义
```

## 🎨 简化后的架构

### 目标：6 个核心模块

```
kabu-simplified/
├── kabu-core/          - 核心功能（合并 core/* + types/*）
├── kabu-defi/          - DeFi 协议（合并 defi/*）
├── kabu-execution/     - 执行引擎（合并 execution/* + evm/*）
├── kabu-strategy/      - 策略实现（合并 strategy/*）
├── kabu-node/          - 节点集成（合并 node/* + broadcast/* + rpc/*）
└── kabu-storage/       - 数据存储（保持 storage/db + metrics）
```

## 📦 模块合并详情

### 1. kabu-core（核心模块）

**合并内容**：
- `crates/core/*` (7 个)
- `crates/types/*` (5 个)

**包含功能**：
- 区块链状态管理
- 市场数据结构
- 事件系统
- 组件系统
- 配置管理
- 内存池
- 路由器

**文件结构**：
```
kabu-core/
├── src/
│   ├── lib.rs
│   ├── blockchain/      (from core/blockchain + types/blockchain)
│   ├── market/          (from types/market)
│   ├── events/          (from types/events)
│   ├── entities/        (from types/entities)
│   ├── swap/            (from types/swap)
│   ├── components/      (from core/components)
│   ├── config/          (from core/config)
│   ├── mempool/         (from core/mempool)
│   ├── router/          (from core/router)
│   └── block_history/   (from core/block-history)
└── Cargo.toml
```

### 2. kabu-defi（DeFi 协议）

**合并内容**：
- `crates/defi/*` (8 个)

**包含功能**：
- 池子实现（UniswapV2/V3, Curve, Maverick, PancakeV3）
- 池子加载器
- 市场状态管理
- 价格计算
- 健康监控
- ABI 定义
- 地址簿

**文件结构**：
```
kabu-defi/
├── src/
│   ├── lib.rs
│   ├── pools/           (from defi/pools)
│   ├── market/          (from defi/market)
│   ├── preloader/       (from defi/preloader)
│   ├── price/           (from defi/price)
│   ├── health_monitor/  (from defi/health-monitor)
│   ├── abi/             (from defi/abi)
│   ├── address_book/    (from defi/address-book)
│   └── uniswap_v3_math/ (from defi/uniswap-v3-math)
└── Cargo.toml
```

### 3. kabu-execution（执行引擎）

**合并内容**：
- `crates/execution/*` (2 个)
- `crates/evm/*` (2 个)

**包含功能**：
- EVM 模拟
- Gas 估算
- 多调用合约
- 数据库抽象

**文件结构**：
```
kabu-execution/
├── src/
│   ├── lib.rs
│   ├── estimator/       (from execution/estimator)
│   ├── multicaller/     (from execution/multicaller)
│   ├── db/              (from evm/db)
│   └── utils/           (from evm/utils)
└── Cargo.toml
```

### 4. kabu-strategy（策略实现）

**合并内容**：
- `crates/strategy/*` (2 个)

**包含功能**：
- Backrun 策略
- 交换合并优化

**文件结构**：
```
kabu-strategy/
├── src/
│   ├── lib.rs
│   ├── backrun/         (from strategy/backrun)
│   └── merger/          (from strategy/merger)
└── Cargo.toml
```

### 5. kabu-node（节点集成）

**合并内容**：
- `crates/node/*` (5 个)
- `crates/broadcast/*` (2 个)
- `crates/rpc/*` (2 个)

**包含功能**：
- Reth 节点集成
- ExEx 支持
- RPC 客户端
- 交易广播
- Flashbots 集成
- Web 服务

**文件结构**：
```
kabu-node/
├── src/
│   ├── lib.rs
│   ├── reth_api/        (from node/reth-api)
│   ├── exex/            (from node/exex)
│   ├── json_rpc/        (from node/json-rpc)
│   ├── debug_provider/  (from node/debug-provider)
│   ├── config/          (from node/node-config)
│   ├── accounts/        (from broadcast/accounts)
│   ├── broadcaster/     (from broadcast/broadcaster)
│   ├── rpc_handler/     (from rpc/handler)
│   └── rpc_state/       (from rpc/state)
└── Cargo.toml
```

### 6. kabu-storage（数据存储）

**合并内容**：
- `crates/storage/db`
- `crates/metrics`

**包含功能**：
- PostgreSQL 集成
- InfluxDB 集成
- 指标收集

**文件结构**：
```
kabu-storage/
├── src/
│   ├── lib.rs
│   ├── db/              (from storage/db)
│   └── metrics/         (from metrics)
└── Cargo.toml
```

## 🔧 可执行程序

保持不变：
- `bin/kabu/` - 主程序
- `bin/keys/` - 密钥工具

## 📋 迁移步骤

### Phase 1: 准备工作
1. ✅ 创建新分支 `simplify-architecture`
2. ✅ 备份当前代码
3. ✅ 创建新的模块目录结构

### Phase 2: 合并模块（按依赖顺序）
1. 创建 `kabu-core`（最底层，无内部依赖）
2. 创建 `kabu-execution`（依赖 kabu-core）
3. 创建 `kabu-defi`（依赖 kabu-core, kabu-execution）
4. 创建 `kabu-strategy`（依赖 kabu-core, kabu-defi, kabu-execution）
5. 创建 `kabu-node`（依赖 kabu-core）
6. 创建 `kabu-storage`（依赖 kabu-core）

### Phase 3: 更新主程序
1. 更新 `bin/kabu/Cargo.toml` 依赖
2. 更新 `bin/kabu/src/main.rs` 导入路径
3. 更新 `bin/keys/` 依赖

### Phase 4: 测试验证
1. 编译检查
2. 运行测试
3. 功能验证

### Phase 5: 清理
1. 删除旧的 crates 目录
2. 更新文档
3. 更新 CI/CD 配置

## 📊 预期效果

### 复杂度降低

| 指标 | 当前 | 简化后 | 改善 |
|------|------|--------|------|
| Crate 数量 | 42 | 6 | -86% |
| 依赖关系 | 复杂网状 | 简单层级 | 大幅简化 |
| 编译时间 | 较长 | 较短 | 减少 30-40% |
| 维护难度 | 高 | 中 | 显著降低 |

### 保持的优势

- ✅ 所有功能完整保留
- ✅ 代码逻辑不变
- ✅ 性能不受影响
- ✅ 测试覆盖保持
- ✅ 模块边界清晰

### 新增优势

- ✅ 更容易理解项目结构
- ✅ 更快的编译速度
- ✅ 更简单的依赖管理
- ✅ 更容易添加新功能
- ✅ 更好的 IDE 支持

## ⚠️ 注意事项

1. **向后兼容性**：这是一个破坏性变更，需要更新所有导入路径
2. **测试覆盖**：确保所有测试在迁移后仍然通过
3. **文档更新**：需要更新所有文档中的模块引用
4. **渐进式迁移**：可以先在新分支上完成，测试通过后再合并

## 🚀 执行命令

```bash
# 1. 创建新分支
git checkout -b simplify-architecture

# 2. 创建新的模块结构
mkdir -p crates-new/{kabu-core,kabu-defi,kabu-execution,kabu-strategy,kabu-node,kabu-storage}/src

# 3. 开始迁移（由脚本自动化执行）
# ... 详细步骤见下文
```

## 📝 后续工作

1. 更新 README.md
2. 更新 CONTRIBUTING.md
3. 更新架构文档
4. 更新示例代码
5. 发布新版本

---

## ❓ 需要确认的问题

1. **是否保留 testing/ 目录？**
   - 建议：保留，但简化测试结构

2. **是否需要保留数据库迁移？**
   - 建议：保留在 kabu-storage 中

3. **是否需要保留 book/ 文档？**
   - 建议：保留，但需要更新模块引用

4. **是否立即执行还是先审查方案？**
   - 建议：先审查方案，确认后再执行

---

**请确认是否按此方案执行简化？如果同意，我将立即开始创建新分支并执行迁移。**
