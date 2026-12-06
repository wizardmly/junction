---
id: ux-caret-usages
title: 光标处标识符的用处高亮（Highlight usages of element at caret）
features: [光标处标识符的用处高亮]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-caret-usages
pr: 373
claimed: 2026-12-06
files: [src/ui/file_editor/caret_usages.rs, src/index/nav.rs, src/ui/file_editor.rs]
---

## 要做什么

IntelliJ / Android Studio 默认开着的 “Highlight usages of element at caret”（Settings › Editor › General › Highlight on Caret Movement）：光标停在一个标识符上，文件里它的每一处都加底色，写（声明、赋值）和读用两种颜色。Junction 没有。

## 进度

- 2026-12-06：新模块 `src/ui/file_editor/caret_usages.rs`。编辑器状态每次变化（`cx.observe(&state)` 里加了一行 `follow_caret_usages`）比较（文本长度，光标），变了就在 250ms 后 `show_caret_usages`：`usages_at` 取光标处的词（关键字、数字开头、光标在注释或字符串里时不高亮），用 `index::nav::occurrence_ranges`（从 `occurrences_in` 拆出来的，返回字节范围和是否在代码里；查注释 / 字符串范围改成二分）找全文件的整词出现，去掉注释和字符串里的；`is_write` 判断写：后面是 `=`（不是 `==` / `=>`）、`+=` 等、`++` / `--`，前一个词是 `val` / `var` / `let` / `fun` / `class` 等声明关键字，Kotlin / Swift / Rust / TS / Python 里后面跟 `:`（不是 `::`）的参数和属性声明。用 `RangeDecorationCollection`（和编辑器 Find 栏同一套）铺底色，颜色照 IntelliJ 的 IDENTIFIER_UNDER_CARET / WRITE_IDENTIFIER_UNDER_CARET（Dark `#373b39` / `#402f33`，Light `#edebfc` / `#fce8f4`）。光标在已高亮的某一处里移动不重算；打字立刻清掉，停下后重算。超过 2MB 的文件不做。nowinandroid 实测：InterestsViewModel.kt 里光标放到 `selectedTopicId` 上，声明和 `combine(selectedTopicId, …)` 两处都有底色，打字后消失。
- 没做：按语义区分同名的不同符号（现在按文本整词，同名的局部变量和成员会一起高亮）；设置里的开关；滚动条上的标记；Ctrl+Shift+F7（Highlight Usages in File）的常驻高亮和 F3 跳转。
