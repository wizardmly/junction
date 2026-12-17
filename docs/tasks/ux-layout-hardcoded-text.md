---
id: ux-layout-hardcoded-text
title: 布局 XML 的硬编码文字提示（Lint HardcodedText）
features: 19. Android 资源、M7 编辑器问题高亮
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-layout-hardcoded-text
pr: 619
claimed: 2026-12-17
files: src/domain/layout_inspections.rs
---

## 要做什么

照 Android Lint 的 `HardcodedTextDetector`，AS 编辑器里即时显示：布局里 `android:text`、`android:contentDescription`、`android:hint`、`android:label`、`android:prompt`、`android:title` 写死的字符串，在取值上画警告线，提示 “Hardcoded string "Hello", should use @string resource”。空值、`@` / `?` 开头的引用不报。

这次只做提示。AS 的快速修复 “Extract string resource”（弹 Extract Resource 对话框、写进 `strings.xml`）另开任务 ux-extract-string-resource。

## 进度

- 2026-12-17：做完。`src/domain/layout_inspections.rs` 的 `check` 里加了 HardcodedText：只看 `android:` 的六个属性，警告范围是引号里的取值（同 lint 的 `getValueLocation`），没有 SDK 也报。新单测 `reports_hardcoded_text`。Xvfb 实测 `android:text="Hello"` 画线、Ctrl+F1 显示提示，`@string/app_name` 不报。
