---
id: ux-smart-keys-page
title: Settings › Editor › General › Smart Keys 设置页
features: 设置（Settings 对话框结构 / Smart Keys 页）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-smart-keys-page
pr: 497
claimed: 2026-12-11
files:
  - src/ui/settings_dialog.rs
  - src/settings.rs
  - src/ui/file_editor.rs
  - src/index/xml_typed.rs
  - vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

AS 的 Settings › Editor › General › Smart Keys 能关掉 Smart Home、成对括号 / 引号、Enter 的智能缩进，下一级 HTML/CSS 能关掉 XML 自动补结束标签。Junction 这些行为都有了（成对括号、Smart indent 早就有，Smart Home 和 XML 补结束标签是上两轮做的），但没有设置页，不喜欢也关不掉。照 IntelliJ 的 `EditorSmartKeysConfigurable` / `WebSmartKeysConfigurable` 加页面，只放 Junction 已有行为的选项。

## 进度

- 2026-12-11：完成。
  - `DiffSettings` 加 `smart_home`、`pair_brackets`、`pair_quotes`、`smart_indent`、`xml_closing_tag`、`xml_auto_close_tag`（都默认 true，settings.conf 里是 `diff_smart_home=` 等），`copy_options` 里同步。
  - 设置树：`Page::SmartKeys`（父页 General）、`Page::HtmlCss`（父页 Smart Keys）；`Page::depth` / `is_above` / `path_in_group` 让树和面包屑支持第三级，搜索命中下一级页面时上级页面灰着显示。
  - vendor 编辑器：`set_smart_home`、`set_auto_pairs(brackets, quotes)`（开闭符相同的算引号；插入、跨过、退格成对删除三处都按它过滤 `closing_pairs`）。
  - `xml_typed::typed` 多了 `Options { closing_tag, auto_close }`：`closing_tag` 关掉 `>` 的全部处理（IntelliJ 的 XmlGtTypedHandler 整个由 isAutomaticallyInsertClosingTag 控制），`auto_close` 关掉 `</` 补全和 `/` 补 `>`（XmlSlashTypedHandler.charTyped），跨过 `/>` 和 `<a|></a>` 输 `/`（beforeCharTyped）照旧。
  - `FileEditor::new` 里 `apply_smart_keys` 应用到编辑器，设置变化时再应用一次；XML 钩子读一个 `Rc<Cell<Options>>`，设置变化时更新。
  - 测试：`xml_typed::smart_keys_turn_the_handlers_off`；全量 988 通过；Linux Xvfb 实测（见 FEATURES 第 9 节 Smart Keys 页）。
  - 没做的选项见 FEATURES。
