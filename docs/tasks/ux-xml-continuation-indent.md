---
id: ux-xml-continuation-indent
title: XML 开始标签里换行写属性时用 Code Style 的 Continuation indent
features: 编辑器 › XML / HTML 按标签层级缩进
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-continuation-indent
pr: 532
claimed: 2026-12-12
files: vendor/gpui-base/src/input/editor/language_config.rs, vendor/gpui-base/src/input/base/state.rs, src/domain/code_style.rs, src/ui/file_editor.rs
---

## 要做什么

XML 开始标签的属性分多行写时，在 `<LinearLayout` 或属性行后按 Enter，新行比标签那行多缩进的量现在是一级缩进，
没读 Settings › Editor › Code Style › XML 的 Continuation indent。IntelliJ 的 XML 格式化器给属性的是续行缩进；
默认 4 时看不出差别，用户改成 8 时 Junction 还是缩 4。

## 进度

- 2026-12-12：做完。vendor `language_config.rs`：`markup_enter_anchor` 返回 `TagIndent { Align, Child, Attribute }`（原来是 bool，分不出“标签里的下一个属性”和“`>` 后的子元素”）；vendor `state.rs`：新字段 `markup_continuation` 和 `set_markup_continuation`，Enter 在 `Attribute` 时加它（没设时还是一级缩进）。Junction：`CodeStyle::markup_continuation(path, used)`（只对 `.xml`；空格时 `continuation` 个空格，Tab 时 `continuation / indent` 个 Tab），`FileEditor::apply_indent` 跟着 tab size 一起设，所以 Code Style 改了已开的编辑器也跟着变。单元测试 `xml_attributes_take_the_continuation_indent`。
- Linux Xvfb 实测：settings.conf 写 `code_style_xml=false,4,8`，`<LinearLayout xmlns:android=…` 行尾按 Enter → 新行缩 8；`android:orientation="vertical">` 行尾按 Enter → 子元素缩 4。
- 没做：HTML（IntelliJ 的 HTML 默认对齐属性，规则不同）；End on blank line / Unindent on Backspace 的“该有的缩进”还不认标签里的属性行。
