---
id: ux-usages-semantic
title: 光标处用处高亮按语义区分同名符号
features: [光标处标识符的用处高亮, Highlight Usages in File]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-usages-semantic
pr: 376
claimed: 2026-12-06
files: [src/ui/file_editor/caret_usages.rs]
---

## 要做什么

ux-caret-usages 和 ux-highlight-usages-in-file 按同名整词高亮，同一文件里别的类的同名属性、同名参数也会被高亮（nowinandroid InterestsViewModel.kt 里 `data class Interests(val selectedTopicId …)` 和 ViewModel 的 `selectedTopicId`）。IntelliJ 只高亮同一个符号。

## 进度

- 2026-12-06：`caret_usages.rs` 的 `same_symbol`（Java / Kotlin）：光标处是参数或局部变量（`index::locals::resolve`，不是类成员）时只留它的声明和作用域里的用处；否则找声明（光标就在索引里的声明上，或 `nav::definitions` 的第一个目标），用 Find Usages / Rename 的 `nav::SameSymbol::other_at` 去掉指别的符号的那些（别的类的同名成员、同名局部变量）；解析不出声明或超过 300 处时退回按名字。查找（`find_usages_at_caret`）挪到后台线程，结果回来时文本长度变了就丢掉。单元测试 `same_name_other_symbols_are_left_out`。nowinandroid 实测：`selectedTopicId` 上 Ctrl+Shift+F7，第 88 行 `data class Interests` 的同名属性不再高亮，F3 只在 51 / 57 两处之间跳。
- 没做：其他语言仍按名字。
