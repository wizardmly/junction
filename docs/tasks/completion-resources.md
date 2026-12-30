---
id: completion-resources
title: Kotlin / Java 里 `R.`、`R.string.`、`android.R.` 的资源补全
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-resources
pr: 884
claimed: 2026-12-30
files: [src/domain/resource_completion.rs, src/ui/resource_completion.rs, src/ui/completion.rs]
---

## 要做什么

Android Studio 里 `R.` 列资源类，`R.string.` 等列资源名（类型 `Int`）。Junction 现在什么都不列。
包括 `import a.b.R as fooR` 的别名、按模块命名空间取资源、没导入时补上 import、`android.R.`。

## 进度

2026-12-30：

- `domain/resource_completion.rs`：`site`（光标处的 `R.` / `R.<type>.`，含别名、`a.b.R.`、`android.R.`）、`listed`、`in_module`、`public_names`。
- `ui/resource_completion.rs`：读资源表和各模块的 `namespace`（`index::module_namespaces`），生成条目和 import。`R` 不认识（库的、项目自己的类）时返回 None，走原来的补全。
- 没做：AAR 库里的资源（`ResourceTable` 只有项目的）；旧项目只在 Manifest 里写 `package` 时不按它认命名空间。
