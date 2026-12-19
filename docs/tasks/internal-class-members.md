---
id: internal-class-members
title: internal 类 / 对象里成员的 Find Usages / Rename 范围按模块算（有效可见性）
features: "Find Usages（Alt+F7）；Rename（Shift+F6）"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/internal-class-members
pr: 674
claimed: 2026-12-19
files:
  - src/index/service.rs
  - src/index/nav.rs
---

## 要做什么

接着 internal-member-scope（#673）：那次只看声明本身有没有写 `internal`。IntelliJ 的 use scope 按有效可见性算：`internal class Repo { fun load() }` 里的 `load` 虽然没写修饰符，外面的类是 internal，所以也只能在本模块里用。现在这种成员的 Find Usages / Rename 还会把别的模块里同名成员的用法算进来。

## 进度

### 2026-12-19

- 认领。
- `nav::effectively_internal(symbols, lines, line, word)`：声明行写了 `internal`，或包住它的任何一层类 / 对象（索引符号里 `is_type` 且行范围包住它）的声明行写了 `internal`。
- `service.rs::internal_module` 改用它，Find Usages 和 Rename 都跟着变（private 仍先按类 / 文件算）。
- 测试 `members_of_an_internal_class_are_internal`。`cargo test` 1129 全过，release 11 个警告（没新增）。
- Linux Xvfb：modA `internal class Repo { fun load() = 1 }` + `Repo().load()`，modB `fun useB(o: Unknown) = o.load()`；在 `load` 上 Alt+F7，master 列 4 条（还有根工程 Ref.kt 里另一个类的 `fun load()` 声明和 modB 的调用），修复后只列 A.kt 的 2 条。
- 顺带看到：同一模块里别的类的同名声明会出现在 Declarations 组（master 里 Ref.kt 的 `fun load()`），是另一个问题，没在这次改。
