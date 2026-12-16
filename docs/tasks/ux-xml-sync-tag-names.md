---
id: ux-xml-sync-tag-names
title: XML / HTML 里改开始标签名时结束标签跟着改（IntelliJ 的 XmlTagNameSynchronizer）
features: 9. 设置（Smart Keys）、49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-sync-tag-names
pr: #608
claimed: 2026-12-16
files: vendor/gpui-base/src/input/base/state.rs, vendor/gpui-component/src/input/mod.rs, src/index/xml_typed.rs, src/ui/file_editor.rs, src/settings.rs, src/ui/settings_dialog.rs
---

## 要做什么

照 IntelliJ 的 `XmlTagNameSynchronizerImpl` 和 XmlSyncTagCommunityTest，Smart Keys › HTML/CSS 的 “Simultaneous '<tag></tag>' editing”（默认开）：

- 在开始标签名里输入、删除、选中替换，结束标签名同步改；反过来改结束标签名，开始标签同步改。
- 名字删空后再输入仍然同步（`<a| x></a>` 退格再输 `b` 得到 `<b x></b>`）。
- 输入不是名字字符（空格等）就断开。一次撤销同时撤回两边。
- 设置页加这个选项。

## 进度

- 2026-12-16：完成。
  - vendor `state.rs`：新的 `LinkedNames { find, is_name_char }`（`set_linked_names`）。`replace_text_in_ranges` 先调 `linked_name_edit`：单个光标、一次编辑落在名字范围里、插入的都是名字字符时，把另一边的名字换成改后的名字，两处编辑走同一次 `replace_text_in_ranges_unlinked`（一个撤销步骤），光标只留在用户编辑处。`linked_ranges` 记住两边范围（IntelliJ 的 RangeMarker），所以名字删空后还能接着同步；每次编辑先 `take()`，不合条件、撤销重做时就丢掉；用之前检查两边文字仍相同。单测 `test_linked_names_change_together`（照 XmlSyncTagCommunityTest 的 StartToEnd、EndToStart、Undo、LastCharDeleted、LastCharDeletedAndNewAdded、Selection、Space、Recommence）。
  - `src/index/xml_typed.rs`：`linked_tag_names(text, caret, html)` 照 `createTagNameMarker` 前后各看 50 个字符找名字，再用 `XmlBraces::paired_with`（新加）找另一边，两边文字相同才返回；`is_tag_name_char` 照 `XmlUtil.isValidTagNameChar`。单测 `finds_a_tags_two_names`。
  - `src/ui/file_editor.rs`：XML / HTML 编辑器设 `LinkedNames`，先在 rope 上往回看 51 个字符有没有 `<`，没有就不转字符串。
  - 设置：`xml_sync_tags`（`diff_xml_sync_tags`，默认开），Smart Keys › HTML/CSS 加勾选框。
  - 坑：HTML 里 `<DIV></div>` 是配对的，但 IntelliJ 只在两边文字完全相同时同步，这里一样。
  - Xvfb 实测：`<TextView` 退格 4 次输 `Clock` → `<TextClock …></TextClock>`；`<Button>` 后输 `Bar` → `<ButtonBar></ButtonBar>`；在 `</|LinearLayout>` 输 `X` → 两边都变 `XLinearLayout`，Ctrl+Z 一次两边都回去。
  - 没做：多光标同步（IntelliJ 支持）、空标签 `<></>` 的配对（`findSupportForEmptyTag`）、`<a:b:c>` 第二个冒号的特殊处理；同步的每次按键是单独一步撤销（IntelliJ 会合并连续输入）。
