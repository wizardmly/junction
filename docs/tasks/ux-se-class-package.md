---
id: ux-se-class-package
title: Search Everywhere 的类结果显示包名，不显示文件路径
features: [Search Everywhere]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-se-class-package
pr: 420
claimed: 2026-12-08
files: [src/ui/search_everywhere.rs]
---

## 要做什么

IntelliJ 的 Search Everywhere 里，类结果名字后面的灰字是 `SearchEverywherePsiRenderer.getContainerTextForLeftComponent()`：类不是文件，用 `SymbolPresentationUtil.getSymbolContainerText()`，也就是包名（嵌套类是外层类的全名），右边是模块或库名（`ModuleRendererFactory`）。这里类结果后面显示的是整条文件路径 `core/model/src/main/kotlin/…/UserData.kt`，和 Files 组看起来一样。

## 进度

- 2026-12-08：`search_everywhere.rs` 新加 `class_places()`：在后台读每个结果文件开头 16 KB（`read_head`），`package_in()` 取 `package` 行；右边项目里的类用 `common::module_of` 找到模块目录，按 AS 的命名拼成 “<项目目录名>.<路径用点连接>”，根模块是项目目录名；库里的类显示库名。没有包的语言（Rust、Swift 等）照旧只显示外层容器。Linux 实测：搜 “user”，UserData 显示 “com.google.samples.apps.nowinandroid.core.model.data”，右边 “nowinandroid.core.model”。
- 没做：AS 的模块名其实来自 `rootProject.name` 和源集（如 `.main`），这里用项目目录名近似。
