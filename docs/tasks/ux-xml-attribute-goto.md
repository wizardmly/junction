---
id: ux-xml-attribute-goto
title: XML 属性名和枚举值上的 Go to Declaration（跳到 attrs.xml 的定义）
features: 19. Android 资源、M7 Go to Declaration
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-attribute-goto
pr: #616
claimed: 2026-12-17
files: src/index/service.rs, src/domain/xml_value_completion.rs
---

## 要做什么

照 Android Studio：XML 里在属性名上 Ctrl+B / Ctrl+点击，跳到它在 `attrs.xml` 里的 `<attr>` 定义（`android:` 是 SDK 的，res-auto 前缀的是项目的）；在枚举 / 标志取值（`match_parent`、`top|bottom` 里的一个）上跳到那个 `<enum>` / `<flag>`。同名属性在多处出现时跳到定义处（带 `format` 或取值的那个）。

## 进度

- 2026-12-17：
  - `src/domain/xml_value_completion.rs`：`value_word_at`（值里光标所在的那个枚举 / 标志名）、`is_attr_definition`（有 `format=` 或不是自闭合）、`enum_value_position`（定义行之后、`</attr>` 之前找 `name="值"`）。测试 `finds_an_attributes_definition_and_values`。
  - `src/index/service.rs`：`go_to` 里在资源导航之后加 `xml_attribute_nav`，`attr_targets` 从框架或项目资源表取 `attr` 的声明，读文件挑出定义处。
