---
id: ux-xml-attribute-value-popup
title: 插入 XML 属性名后自动弹出值补全
features: 19. Android 资源、49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-attribute-value-popup
pr: #611
claimed: 2026-12-16
files: src/domain/xml_value_completion.rs, src/ui/completion.rs, src/ui/file_editor.rs
---

## 要做什么

照 IntelliJ 的 `XmlAttributeInsertHandler`：

- 选中属性名补全插入 `android:x="|"` 后，马上弹出这个属性的值补全（`AutoPopupController.scheduleAutoPopup`），不用再按 Ctrl+Space。
- 光标后紧跟着别的字符（不是空白、`/`、`>`）时，在 `""` 后补一个空格，免得和后面的属性粘在一起。

## 进度

- 2026-12-16：
  - `src/domain/xml_value_completion.rs`：`NameSite` 加 `space_after`（光标后是空白、`/`、`>` 以外的字符），`attribute_names` 的片段这时是 `android:x="$0" `。`references` 在值为空、属性格式能映射到资源类型（`reference_kinds` 返回非空）时也列项目资源，不列框架的。
  - `src/ui/completion.rs`：新常量 `VALUE_POPUP_COMMAND`（`junction.xmlValuePopup`），带引号的属性名补全项挂这个 command；值补全分支在值为空时也查项目资源表。
  - `src/ui/file_editor.rs`：`CompletionCommand` 里收到 `VALUE_POPUP_COMMAND` 就 `state.trigger_completion`。补全菜单在 `select_item` 里先关、再异步插入，所以插完再触发不会被关掉。
  - 测试：`name_tests` 里补空格的几种情况，`completes_references_of_the_attributes_types` 里空值的情况。Xvfb 实测见 FEATURES.md。
  - 没做：值补全没有结果时不弹（和 IntelliJ 一样）；`android:background` 这类含 `reference` 的属性空值时不列资源。
