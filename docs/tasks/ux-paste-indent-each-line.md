---
id: ux-paste-indent-each-line
title: 粘贴多行代码时按所在位置调整每行缩进
features: 编辑器 › 剪贴板
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-paste-indent-each-line
pr: 559
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs, src/domain/reformat.rs, src/ui/file_editor.rs
---

## 要做什么

照 IntelliJ 的 `PasteHandler.doPasteAction` 和 `DefaultTypingActionsExtension.indentEachLine`（Smart Keys 里 Reformat on paste
的默认值 “Indent each line”）：在 Java / Kotlin 文件里粘贴多行代码后，粘贴进来的每一行的缩进按它所在的位置重新算（和
Reformat Code 一样的缩进规则），只改行首空白，粘贴和调整是一次撤销。现在粘贴的代码保持剪贴板里原来的缩进，常常对不齐。

## 进度

- 2026-12-12：做完。`reformat::paste_indent_edits(style, text, pasted, indents)`：按 IntelliJ 的 `indentEachLine` 定出要调的行（粘贴从行首
  开始才含第一行；行首粘贴且以换行结尾时不含后一行），用 `reformat_indented(..., Some(这些行))` 算一遍，只取每行的行首空白，
  返回替换列表（重排后行数变了就不调）。vendor 加 `PasteHook` / `set_paste_hook`（`gpui-component` 里重新导出）；`insert_clipboard`
  在有钩子、代码编辑器、一个光标、文字带换行时开一个撤销事务，把原来的粘贴（拆成 `paste_text`，返回粘贴的范围）和钩子给的
  修改包在一起，光标按修改平移。`FileEditor::apply_indent` 给 Java / Kotlin 文件装钩子（缩进设置和 Reformat Code 一样取
  `.editorconfig` 和 Code Style）。
  单元测试 `paste_indents_each_line`；Linux Xvfb 实测：行中间粘贴两行（第一行不动、后面的对齐）、行首粘贴（两行都缩进到 12、
  后面的 `}` 不动）、Ctrl+Z 一次全部撤销。
  没做：Smart Keys 页里 Reformat on paste 的选项、多光标、XML / Groovy。
