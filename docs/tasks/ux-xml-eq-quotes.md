---
id: ux-xml-eq-quotes
title: XML / HTML 里在属性名后输 = 补上引号（IntelliJ 的 XmlEqTypedHandler）
features: 9. 设置（Smart Keys）、49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-eq-quotes
pr: #607
claimed: 2026-12-16
files: src/index/xml_typed.rs, src/ui/file_editor.rs, src/settings.rs, src/ui/settings_dialog.rs, vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

照 IntelliJ 的 `XmlEqTypedHandler` 和 Smart Keys › HTML/CSS 的 “Add quotes for attribute value on typing '=' and attribute completion”（默认开）：

- `.xml` / `.html` 的开始标签里，光标紧跟在还没有值的属性名后面输 `=`，得到 `android:text="|"`，光标在引号中间。
- 紧接着再输 `"` 时吞掉（光标不动），这样习惯手打 `="` 的人得到的还是 `="|"`。
- 设置页加这个选项。

## 进度

- 2026-12-16：完成。
  - `src/index/xml_typed.rs`：`Options` 加 `attribute_quotes`；`typed` 处理 `=`（`ends_attribute_name` 判断光标前是开始标签里、标签名之后的属性名，属性后面还没有 `=`，前面不是 `=`），返回 `=""`、光标在第 2 字节；新的 `drops_quote` 判断紧接着输的 `"` 要不要吞。单测 `equals_after_an_attribute_name_adds_quotes`。
  - `src/ui/file_editor.rs`：XML / HTML 的 typed hook 加 `=` 和 `"`，用 `Rc<Cell<Option<usize>>>` 记住 `=` 留下光标的位置（同 IntelliJ 的 `QUOTE_INSERTED_AT`，任何一次按键都清掉）。
  - `vendor/gpui-base/src/input/base/state.rs`：“跨过右括号 / 引号”之前先问一次 typed hook，hook 返回空编辑（吞掉按键）时什么都不做；以前 `="|"` 里输 `"` 在 hook 之前就跨过去了。单测 `test_typed_hook_drops_a_closer_before_step_over`。
  - 设置：`DiffSettings::xml_attribute_quotes`（`diff_xml_attribute_quotes`，默认开），Smart Keys › HTML/CSS 页加勾选框，顺序照 IntelliJ 的 `WebSmartKeysConfigurable`。
  - Xvfb 实测：layout 里 `android:text` 后输 `="hello"` 得到 `android:text="hello"`，`android:id` 后输 `=@+id/t` 得到 `android:id="@+id/t"`。
  - 没做：`=` 后自动弹属性值补全；多光标时吞引号只对单光标生效。
