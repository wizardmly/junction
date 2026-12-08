---
id: fix-named-arg-label-usages
title: 命名参数的名字不算外层同名局部变量的用处
features: [光标处标识符的用处高亮, Find Usages, Rename]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-named-arg-label-usages
pr: 431
claimed: 2026-12-08
files: [src/index/locals.rs, src/ui/file_editor/caret_usages.rs]
---

## 要做什么

`g(deepLinkKey = deepLinkKey)` 里，等号左边是被调函数的参数名，跟外层同名参数无关。现在局部变量解析把它也算成外层参数的用处：光标在外层参数上时左边也被高亮，Find Usages 把它列进去，重命名外层参数时连左边一起改掉（改完调用就错了）。IntelliJ 只算右边。光标在左边时也只该高亮它自己。

## 进度

- 2026-12-08：`locals.rs` 新增 `is_argument_label`：标识符后面是 `=`（Kotlin、Python，不是 `==`）或 `:`（Swift、Dart，不是 `::`），且父节点或祖父节点是 `value_argument` / `keyword_argument` / `named_argument`。`resolve` 在光标处是它时返回 None，`uses` 也去掉它，所以用处高亮、Find Usages、Rename（都用 `resolve` 的结果）都不再算左边。`caret_usages::same_symbol` 遇到 `special::Special::NamedArg` 只留光标处这一个。实测（Xvfb、nowinandroid、NiaAppState.kt 第 52 行 `deepLinkKey = deepLinkKey`）：光标在右边时高亮第 46 行的声明和右边，左边不亮；光标在左边时只亮左边。
- 没做：光标在命名参数上时 Find Usages 还是按名字全工程找，IntelliJ 会找被调函数这个参数的用处。
