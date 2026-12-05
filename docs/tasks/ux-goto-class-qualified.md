---
id: ux-goto-class-qualified
title: Go to Class / Symbol 支持带包名的查询（ui.NiaApp、com.x.Foo）
features: [Search Everywhere（双击 Shift）, Go to File / Class / Symbol]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-goto-class-qualified
pr: 369
claimed: 2026-12-05
files: [src/index/nav.rs]
---

## 要做什么

IntelliJ 的 Go to Class 可以输入带包名的名字，比如从堆栈里复制的 `com.google.samples.apps.nowinandroid.ui.NiaAppState`，或者 `ui.NiaApp`、`Outer.Inner`。Junction 之前对这种查询什么都找不到，因为整串都拿去和类名做模糊匹配。

## 进度

- 2026-12-05：`nav::search_symbols` 按最后一个 `.` 拆成限定部分和名字，名字照旧模糊匹配；新函数 `nav::qualifier_matches(qualifier, path, container)` 要求限定部分的各段依次是文件最后几级目录（JVM 约定下就是包）加外层类（`Symbol::container`）的开头，大小写不敏感，不能跳级。`symbols_matching` 多了 `qualifier` 参数，筛选在按名字排好序之后做。测试 `matches_qualified_names`。nowinandroid 实测：`ui.NiaApp`、完整包名的 `…nowinandroid.ui.NiaAppState`、`c.g.s.a.n.ui.Nia` 都找到 NiaAppState。没做的：按文件里真正的 `package` 声明匹配（索引里没存包名；包名和目录不一致的 Kotlin 文件匹配不上）、Files 标签的 `ui/NiaApp` 路径查询没有改。
