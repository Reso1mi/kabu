# Kabu 架构简化 - 当前状态

## ✅ 已完成的工作

### 1. 创建新分支
- ✅ 创建 `simplify-architecture` 分支
- ✅ 提交简化计划文档

### 2. 创建新模块结构
- ✅ 创建 `crates-new/` 目录
- ✅ 创建 6 个新模块：
  - `kabu-core` - 核心功能（12个子模块合并）
  - `kabu-defi` - DeFi 协议（8个子模块合并）
  - `kabu-execution` - 执行引擎（4个子模块合并）
  - `kabu-strategy` - 策略实现（2个子模块合并）
  - `kabu-node` - 节点集成（9个子模块合并）
  - `kabu-storage` - 数据存储（2个子模块合并）

### 3. 复制源代码
- ✅ 从 42 个旧 crate 复制代码到 6 个新模块
- ✅ 保持原有目录结构作为子模块

### 4. 创建配置文件
- ✅ 为每个新模块创建 `Cargo.toml`
- ✅ 配置正确的依赖关系
- ✅ 创建新的 workspace `Cargo.toml`
- ✅ 更新 `bin/kabu/Cargo.toml`

### 5. 更新导入路径
- ✅ 创建自动化脚本 `update_imports.sh`
- ✅ 批量更新所有 `.rs` 文件中的导入路径
- ✅ 从 `kabu_xxx_yyy::` 更新为 `kabu_xxx::yyy::`

## 📊 模块对比

### 之前（42 个 crates）
```
crates/
├── broadcast/          (2)
├── core/              (7)
├── defi/              (8)
├── evm/               (2)
├── execution/         (2)
├── metrics/           (1)
├── node/              (5)
├── rpc/               (2)
├── storage/           (1)
├── strategy/          (2)
└── types/             (5)
```

### 之后（6 个模块）
```
crates-new/
├── kabu-core/         (合并 12 个)
├── kabu-defi/         (合并 8 个)
├── kabu-execution/    (合并 4 个)
├── kabu-strategy/     (合并 2 个)
├── kabu-node/         (合并 9 个)
└── kabu-storage/      (合并 2 个)
```

## 🔄 导入路径映射

| 旧路径 | 新路径 |
|--------|--------|
| `kabu_types_blockchain::` | `kabu_core::blockchain::` |
| `kabu_types_market::` | `kabu_core::market::` |
| `kabu_types_events::` | `kabu_core::events::` |
| `kabu_types_entities::` | `kabu_core::entities::` |
| `kabu_types_swap::` | `kabu_core::swap::` |
| `kabu_core_blockchain::` | `kabu_core::blockchain_state::` |
| `kabu_core_components::` | `kabu_core::components::` |
| `kabu_defi_pools::` | `kabu_defi::pools::` |
| `kabu_defi_market::` | `kabu_defi::market::` |
| `kabu_execution_estimator::` | `kabu_execution::estimator::` |
| `kabu_evm_db::` | `kabu_execution::db::` |
| `kabu_strategy_backrun::` | `kabu_strategy::backrun::` |
| `kabu_node_reth_api::` | `kabu_node::reth_api::` |
| `kabu_broadcast_accounts::` | `kabu_node::accounts::` |
| `kabu_storage_db::` | `kabu_storage::db::` |

## 🚧 待完成的工作

### 1. 修复编译错误（高优先级）
```bash
cd /Users/tadow/mev/kabu
cargo check --workspace
```

可能的问题：
- [ ] 内部模块导入路径（`mod.rs` 文件）
- [ ] 循环依赖
- [ ] 缺失的 re-exports
- [ ] 特征（trait）可见性问题

### 2. 更新 `bin/kabu/src/main.rs`
- [ ] 更新所有导入语句
- [ ] 测试主程序编译

### 3. 更新 `bin/keys/`
- [ ] 更新 `Cargo.toml`
- [ ] 更新导入路径

### 4. 更新测试
- [ ] 更新 `testing/backtest-runner/Cargo.toml`
- [ ] 更新测试代码中的导入路径
- [ ] 运行所有测试

### 5. 清理工作
- [ ] 删除或重命名旧的 `crates/` 目录
- [ ] 将 `crates-new/` 重命名为 `crates/`
- [ ] 删除临时文件和备份

### 6. 文档更新
- [ ] 更新 `README.md`
- [ ] 更新 `CONTRIBUTING.md`
- [ ] 更新 `book/` 中的文档
- [ ] 更新架构图

### 7. CI/CD 更新
- [ ] 更新 GitHub Actions 配置
- [ ] 更新构建脚本

## 🔧 快速修复指南

### 修复编译错误的步骤

1. **检查 kabu-core**
```bash
cargo check --package kabu-core
```

2. **检查 kabu-execution**（依赖 kabu-core）
```bash
cargo check --package kabu-execution
```

3. **检查 kabu-defi**（依赖 kabu-core, kabu-execution）
```bash
cargo check --package kabu-defi
```

4. **检查 kabu-strategy**（依赖 kabu-core, kabu-defi, kabu-execution）
```bash
cargo check --package kabu-strategy
```

5. **检查 kabu-node**（依赖 kabu-core）
```bash
cargo check --package kabu-node
```

6. **检查 kabu-storage**（依赖 kabu-core）
```bash
cargo check --package kabu-storage
```

7. **检查主程序**
```bash
cargo check --package kabu
```

### 常见问题修复

#### 问题 1: 找不到模块
```rust
// 错误
use kabu_types_market::Pool;

// 修复
use kabu_core::market::Pool;
```

#### 问题 2: 内部模块路径
```rust
// 在 kabu-core/src/lib.rs 中
pub mod blockchain;
pub mod market;
// ... 其他模块

// Re-exports
pub use blockchain::*;
pub use market::*;
```

#### 问题 3: 循环依赖
如果出现循环依赖，需要：
1. 识别循环依赖的模块
2. 将共享类型移到 `kabu-core`
3. 重新组织依赖关系

## 📝 脚本文件

已创建的辅助脚本：
- `migrate.sh` - 复制源代码到新模块
- `create_cargo_tomls.sh` - 创建所有 Cargo.toml
- `update_imports.sh` - 批量更新导入路径

## 🎯 下一步行动

**立即执行：**
```bash
# 1. 尝试编译 kabu-core
cd /Users/tadow/mev/kabu
cargo check --package kabu-core 2>&1 | tee check-core.log

# 2. 如果成功，继续编译其他模块
cargo check --package kabu-execution 2>&1 | tee check-execution.log
cargo check --package kabu-defi 2>&1 | tee check-defi.log
cargo check --package kabu-strategy 2>&1 | tee check-strategy.log
cargo check --package kabu-node 2>&1 | tee check-node.log
cargo check --package kabu-storage 2>&1 | tee check-storage.log

# 3. 最后编译整个 workspace
cargo check --workspace 2>&1 | tee check-workspace.log
```

## 📊 预期效果

完成后的改进：
- ✅ 模块数量：42 → 6（减少 86%）
- ✅ 依赖复杂度：大幅降低
- ✅ 编译时间：预计减少 30-40%
- ✅ 维护难度：显著降低
- ✅ 代码组织：更清晰

## ⚠️ 注意事项

1. **不要删除旧代码**：在确认新结构完全工作之前，保留 `crates/` 目录
2. **增量测试**：逐个模块测试，不要一次性修改所有内容
3. **保持备份**：重要修改前先提交 git
4. **文档同步**：代码修改后立即更新相关文档

## 🤝 需要帮助？

如果遇到问题：
1. 查看编译错误日志
2. 检查导入路径是否正确
3. 确认模块依赖关系
4. 查看 `SIMPLIFICATION_PLAN.md` 了解设计思路

---

**当前状态：** 🟡 结构已创建，等待编译测试

**下一步：** 修复编译错误，确保所有模块可以正常编译
