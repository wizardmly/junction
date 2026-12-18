---
id: ux-cyclic-expand-word
title: Cyclic Expand Word（Alt+/、Alt+Shift+/），用文件里的词补全光标前的词
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-cyclic-expand-word
pr: 644
claimed: 2026-12-18
files: [src/domain/word_expand.rs, src/ui/file_editor/editing.rs, src/ui/file_editor.rs, src/ui/keymap.rs]
---

## 要做什么

IntelliJ 的 `HippieCompletion` / `HippieBackwardCompletion`（Cyclic Expand Word，$default 键 Alt+/ 和 Alt+Shift+/，macOS ⌥/ 和 ⌥⇧/）：`HippieWordCompletionHandler` 取光标前的半个词作前缀，在文件里找以它开头（驼峰匹配）的词，Alt+/ 先换成光标前最近的那个，再按依次往前；Alt+Shift+/ 先换成光标后最近的，再按依次往后；走完一圈换回原来的前缀。不弹列表，直接替换，多个光标一起换。Junction 现在没有。

## 进度

- 2026-12-18：做完。
  - `domain::word_expand`：`prefix_at`（`computeData`）、`variants`（`computeVariants`：光标前的词去重后保留离光标最近的一处、按文件顺序，再接光标后的词保留第一处；跳过含光标的词、不比前缀长的词、`completion::match_score` 不匹配的词）、`next`（`computeNextVariant` 的循环顺序，没有其他文件那一段）。
  - `FileEditor::cyclic_expand`（editing.rs）：全局 `LastExpand` 记上一次的文件、替换后的文字哈希、光标、前缀、起点和放进去的词（以及它在前缀前还是后）；文字或光标对不上就从头开始。每个光标替换它前面和主光标前缀一样长的一段，用 `replace_text` 一次改完再放光标。
  - `editing::CyclicExpandWord` / `CyclicExpandWordBackward` 绑在 INPUT：alt-/、alt-shift-/（keymap 表 `HippieCompletion` / `HippieBackwardCompletion`，Linux 上 Shift+符号的别名由 keymap 自动加）。
  - domain 测试 3 个；Linux Xvfb 实测：Expand.kt 里 `te` 按 Alt+/ 依次 textField → textView → te，Alt+Shift+/ 换成后面的 textLabel。
  - 没做：用完本文件后去其他打开的编辑器里找词、高亮取用的词。
