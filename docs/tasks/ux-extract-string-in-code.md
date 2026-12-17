---
id: ux-extract-string-in-code
title: Kotlin / Java 字符串上的 Extract string resource
features: 19. Android 资源、M7 Intentions
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-extract-string-in-code
pr:
claimed: 2026-12-17
files: src/index/extract_string.rs, src/index/mod.rs, src/index/types.rs, src/ui/file_editor/fixes.rs
---

## 要做什么

接着 ux-extract-string-resource：Android 模块的 Kotlin / Java 代码里，光标在字符串字面量上按 Alt+Enter 给 “Extract string resource”，照 AS 的 `AndroidAddStringResourceAction`（Java）和 `KotlinAndroidAddStringResource`：

- 复用 Extract Resource 对话框，写进 `strings.xml`。
- 字面量换成：所在类是 Context（Activity、Service、Application……）或 Fragment 的子类时 `getString(R.string.x)`；View 的子类时 Kotlin `context.getString(R.string.x)`、Java `getContext().getString(R.string.x)`；其他地方 `context.getString(R.string.x)` 并选中 `context` 让用户改（AS 在这里起一个模板变量）。
- 文件包名不是模块的 namespace 时补 `import <namespace>.R`。
- Kotlin 带 `$` 模板的字符串、Java 文本块、注解里的字符串、空串不给。

## 进度
