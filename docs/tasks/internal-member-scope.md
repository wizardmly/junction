---
id: internal-member-scope
title: Kotlin internal 声明的 Find Usages / Rename 范围按 Gradle 模块算
features: "Find Usages（Alt+F7）；Rename（Shift+F6）"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/internal-member-scope
pr: 673
claimed: 2026-12-19
files:
  - src/index/service.rs
  - src/index/nav.rs
---

## 要做什么

private-member-scope 留下的：`internal` 的使用范围。IntelliJ 的 use scope：Kotlin `internal` 声明只在它的模块里能用（同一个 Gradle 模块的 main / test 源集都算）。现在 Find Usages 和 Rename 按名字在整个工程里找，别的模块里同名的 `internal` 声明的用法也会混进来，Rename 还会把它们一起改掉。

这次只做声明本身写了 `internal` 的；`protected`（子类）和 internal 类里的成员（有效可见性）另开任务。

## 进度

### 2026-12-19

- 认领。
- `nav::declared_with(line, word, modifier)`（`declared_private` 改为调用它）、`nav::gradle_module(root, path, cache)`：最近的带 `build.gradle(.kts)` 的目录，根工程为 ""。
- `service.rs::internal_module`：声明在 Kotlin 文件、那一行在名字前写了 `internal` 时返回它的模块；Find Usages 和 Rename 在 private 范围之外再按模块过滤。
- 测试 `a_file_is_in_its_nearest_gradle_module`，`declared_with` 断言加进 private 的测试。`cargo test` 1128 全过，release 11 个警告（没新增）。
- Linux Xvfb：modA、modB 各有 `build.gradle.kts` 和同包的 `internal fun shared()`，在 modA 声明上 Alt+F7：master 列出 modB 的 2 处，修复后只列 modA 的 1 处。
- 没做：`protected`（子类）；internal 类、对象里的 public 成员（有效可见性是 internal）。
