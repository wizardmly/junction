---
id: ux-xml-attribute-goto
title: XML 属性名和枚举值上的 Go to Declaration（跳到 attrs.xml 的定义）
features: 19. Android 资源、M7 Go to Declaration
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-attribute-goto
pr:
claimed: 2026-12-17
files: src/index/service.rs, src/domain/xml_value_completion.rs
---

## 要做什么

照 Android Studio：XML 里在属性名上 Ctrl+B / Ctrl+点击，跳到它在 `attrs.xml` 里的 `<attr>` 定义（`android:` 是 SDK 的，res-auto 前缀的是项目的）；在枚举 / 标志取值（`match_parent`、`top|bottom` 里的一个）上跳到那个 `<enum>` / `<flag>`。同名属性在多处出现时跳到定义处（带 `format` 或取值的那个）。

## 进度
