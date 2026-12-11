---
id: ux-xml-auto-close-tag
title: XML 里输入 > 和 </ 自动补全结束标签
features: 括号配对高亮和 Move Caret to Matching Brace
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-auto-close-tag
pr: 495
claimed: 2026-12-11
files:
  - src/index/xml_typed.rs
  - src/index/xml_brace.rs
  - src/ui/file_editor.rs
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-component/src/input/mod.rs
---

## 要做什么

AS 里在 XML（布局、AndroidManifest 等）里输入 `<TextView` 再按 `>`，会自动补上 `</TextView>`，光标留在中间；输入 `</` 会补全成最近一个没关的标签的结束标签；在开始标签末尾输入 `/` 补上 `>` 成为 `/>`。Junction 以前什么都不补。照 IntelliJ 的 XmlGtTypedHandler / XmlSlashTypedHandler（Settings › Editor › General › Smart Keys › XML/HTML 的 “Automatically insert closing tag” 默认开）实现。

## 进度

- 2026-12-11：完成。
  - vendor 编辑器加了通用的输入钩子：`InputState::set_typed_hook(TypedHook)`，`TypedHook` 拿到文本、光标和刚输入的字符，返回 `TypedEdit { before, text, replaces, caret }`（替换光标前 `before` 个、光标后 `replaces` 个字符，光标放到新文字的第 `caret` 个字节）。只在单光标、没有选区、不是输入法组合时调用，判断条件和自动补括号（`auto_close_target`）一样；整个改动是一步撤销。
  - `src/index/xml_typed.rs` 的 `typed(text, caret, ch)` 是纯逻辑，照 IntelliJ：
    - `>`：在开始标签里（不在引号、注释、`<?…?>` 里）补 `></name>`，光标在中间；名字取到光标处；标签后面已经有 `>` 时跨过去；后面还有属性（标签在后面才结束）或补上后已经配对（`XmlBraces::is_paired`）时不补；紧跟在 `/>` 后面时吞掉。
    - `/`：在 `<` 后补成最近一个没关的标签的 `</name>`，这一行只有它时按那个开始标签的缩进重新缩进；在开始标签末尾补 `/>`，光标在 `/` 后面（IntelliJ 的 `insertStringAtCaret(">", false)`，再输 `>` 跨过去）；在 `/>` 的 `/` 前跨过去；`<a|></a>` 输 `/` 变成 `<a/|>`（IntelliJ 的 beforeCharTyped 删掉空的结束标签）。
  - `XmlBraces::is_paired(at)`：开始标签有没有配上 `/>` 或结束标签。
  - `FileEditor::new` 给 `.xml` 文件（不是 Git 历史版本、不是外部只读文件）装上钩子。
  - 测试：`xml_typed` 的 4 个单元测试；Linux Xvfb 实测 layout.xml：`<Button` + `>` 得 `<Button>|</Button>`，空行输 `</` 补成 `</LinearLayout>`，`<View` + `/` + `>` 得 `<View/>`，`<Space|></Space>` 输 `/` 得 `<Space/|>`。
  - 没做：HTML（IntelliJ 的 HTML 规则不同，没有 HTML 语言服务）、Smart Keys 里的开关（Junction 还没有这一页）、多光标。
