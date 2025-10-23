# 🚀 Kabu 简化项目 - 快速开始

## 📍 你在这里

你现在在 `simplify-architecture` 分支上，项目结构已经创建完成。

## ⚡ 快速测试（5 分钟）

```bash
cd /Users/tadow/mev/kabu

# 1. 测试核心模块（最重要）
cargo check --package kabu-core

# 2. 如果成功，测试其他模块
cargo check --package kabu-execution
cargo check --package kabu-defi

# 3. 如果都成功，测试整个项目
cargo check --workspace
```

## 📊 预期结果

### ✅ 成功情况
```
Checking kabu-core v0.6.0 (/Users/tadow/mev/kabu/crates-new/kabu-core)
Finished dev [unoptimized + debuginfo] target(s) in 30.45s
```

**下一步：** 继续测试其他模块，然后查看 `NEXT_STEPS.md`

### ❌ 失败情况
```
error[E0433]: failed to resolve: use of undeclared crate or module
```

**下一步：** 查看下面的"常见问题修复"

## 🔧 常见问题修复

### 问题 1: 找不到模块

**错误：**
```
error[E0433]: failed to resolve: use of undeclared crate or module `kabu_types_market`
```

**修复：**
```bash
# 重新运行导入更新脚本
./update_imports.sh

# 或手动查找并替换
grep -r "kabu_types_market" crates-new/
```

### 问题 2: 模块未声明

**错误：**
```
error[E0433]: could not find `blockchain` in `kabu_core`
```

**修复：**
检查 `crates-new/kabu-core/src/lib.rs`：
```rust
pub mod blockchain;  // 确保这行存在
```

### 问题 3: 循环依赖

**错误：**
```
error: cyclic package dependency
```

**修复：**
这需要重新设计依赖关系，查看 `SIMPLIFICATION_STATUS.md` 的详细说明。

## 📚 文档导航

根据你的需求选择：

### 🎯 我想快速了解做了什么
→ 阅读 `SIMPLIFICATION_SUMMARY.md`

### 🔍 我想知道详细的设计方案
→ 阅读 `SIMPLIFICATION_PLAN.md`

### 📋 我想知道当前状态和待办事项
→ 阅读 `SIMPLIFICATION_STATUS.md`

### 🚀 我想开始修复和测试
→ 阅读 `NEXT_STEPS.md`

### ❓ 我遇到了问题
→ 查看下面的"获取帮助"部分

## 🎯 关键命令

```bash
# 查看当前分支
git branch

# 查看修改的文件
git status

# 测试单个模块
cargo check --package kabu-core

# 测试所有模块
cargo check --workspace

# 查看依赖树
cargo tree --package kabu-core

# 查找旧的导入
grep -r "kabu_types_" crates-new/

# 回到主分支（如果需要放弃）
git checkout main
```

## 📊 项目结构速览

```
kabu/
├── crates-new/              ← 新的简化结构（6 个模块）
│   ├── kabu-core/          ← 核心类型和功能
│   ├── kabu-defi/          ← DeFi 协议
│   ├── kabu-execution/     ← 执行引擎
│   ├── kabu-strategy/      ← 策略实现
│   ├── kabu-node/          ← 节点集成
│   └── kabu-storage/       ← 数据存储
│
├── crates/                  ← 旧的结构（42 个 crate，暂时保留）
│
├── bin/                     ← 可执行程序
│   ├── kabu/               ← 主程序（已更新）
│   └── keys/               ← 密钥工具（待更新）
│
├── SIMPLIFICATION_PLAN.md      ← 设计方案
├── SIMPLIFICATION_STATUS.md    ← 当前状态
├── SIMPLIFICATION_SUMMARY.md   ← 完成总结
├── NEXT_STEPS.md               ← 执行指南
└── QUICK_START.md              ← 本文档
```

## 🎓 理解新架构

### 依赖关系（从下到上）

```
1. kabu-core          ← 最底层，被所有模块依赖
   ↑
2. kabu-execution     ← 依赖 kabu-core
   ↑
3. kabu-defi          ← 依赖 kabu-core + kabu-execution
   ↑
4. kabu-strategy      ← 依赖 kabu-core + kabu-defi + kabu-execution
   ↑
5. kabu-node          ← 依赖 kabu-core
   ↑
6. kabu-storage       ← 依赖 kabu-core

7. bin/kabu           ← 依赖所有模块
```

### 模块职责

| 模块 | 职责 | 合并的旧 crate 数 |
|------|------|------------------|
| kabu-core | 核心类型、区块链、市场、事件 | 12 |
| kabu-defi | DeFi 协议、池子实现 | 8 |
| kabu-execution | EVM 模拟、Gas 估算 | 4 |
| kabu-strategy | Backrun 策略、优化 | 2 |
| kabu-node | Reth 集成、RPC、广播 | 9 |
| kabu-storage | 数据库、指标 | 2 |

## 🔄 工作流程

### 正常流程（一切顺利）

1. ✅ 测试编译 → 全部通过
2. ✅ 运行测试 → 全部通过
3. ✅ 清理旧代码
4. ✅ 更新文档
5. ✅ 合并到 main

### 需要修复的流程

1. ❌ 测试编译 → 发现错误
2. 🔧 修复错误（查看 `NEXT_STEPS.md`）
3. ✅ 重新测试 → 通过
4. ✅ 继续后续步骤

### 遇到困难的流程

1. ❌ 测试编译 → 大量错误
2. 📚 阅读文档，理解问题
3. 🔧 尝试修复
4. ❌ 仍然失败
5. 🔄 回滚到 main 分支
6. 💡 重新规划或寻求帮助

## 💡 提示和技巧

### 编译技巧

```bash
# 只检查语法，不生成代码（更快）
cargo check

# 显示详细错误信息
cargo check --verbose

# 只编译特定模块
cargo check --package kabu-core

# 并行编译（更快）
cargo check --workspace -j 8
```

### 调试技巧

```bash
# 查看某个模块的依赖
cargo tree --package kabu-core

# 查看为什么某个包被包含
cargo tree --package kabu-core --invert

# 清理并重新编译
cargo clean && cargo check
```

### 搜索技巧

```bash
# 查找所有旧的导入
grep -r "kabu_types_" crates-new/ | wc -l

# 查找特定文件中的导入
grep "use kabu_" crates-new/kabu-core/src/lib.rs

# 查找并替换（小心使用！）
find crates-new -name "*.rs" -exec sed -i '' 's/old/new/g' {} \;
```

## 🆘 获取帮助

### 自助资源

1. **查看文档**
   - `SIMPLIFICATION_PLAN.md` - 了解设计
   - `SIMPLIFICATION_STATUS.md` - 了解状态
   - `NEXT_STEPS.md` - 了解步骤

2. **查看日志**
   ```bash
   cargo check 2>&1 | tee compile.log
   less compile.log
   ```

3. **搜索类似问题**
   - Rust 官方文档
   - Stack Overflow
   - GitHub Issues

### 回滚选项

如果遇到无法解决的问题：

```bash
# 选项 1: 暂存当前工作
git stash
git checkout main

# 选项 2: 放弃当前分支
git checkout main
git branch -D simplify-architecture

# 选项 3: 保留分支，稍后继续
git checkout main
# 分支仍然存在，可以随时切回
```

## ✅ 成功标准

当以下条件都满足时，简化工作成功：

- [ ] `cargo check --workspace` 通过
- [ ] `cargo test --workspace` 通过
- [ ] `cargo run --bin kabu -- --help` 可以运行
- [ ] 所有文档已更新
- [ ] 旧代码已清理

## 🎉 完成后

```bash
# 1. 清理旧代码
mv crates crates-old
mv crates-new crates

# 2. 更新配置
sed -i '' 's/crates-new/crates/g' Cargo.toml

# 3. 最终测试
cargo check --workspace
cargo test --workspace

# 4. 提交
git add -A
git commit -m "refactor: simplify architecture from 42 crates to 6 modules"

# 5. 合并到 main（可选）
git checkout main
git merge simplify-architecture
```

---

**现在开始吧！🚀**

运行第一个命令：
```bash
cargo check --package kabu-core
```

祝你好运！
