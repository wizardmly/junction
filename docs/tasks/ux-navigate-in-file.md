---
id: ux-navigate-in-file
title: Navigate › Navigate in File（Next / Previous Method）和 Next Edit Location
features: Next / Previous Method
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-navigate-in-file
pr: 475
claimed: 2026-12-10
files: src/index/method_nav.rs（新）, src/ui/file_editor/method_nav.rs（新）, src/ui/file_editor.rs（注册几行）, src/ui/workspace/navigation.rs（next_edit_location）, src/ui/workspace/mod.rs、menu.rs、search.rs、keymap.rs、dialogs/about.rs（注册几行）
---

## 要做什么

- 照 IntelliJ 的 MethodUpHandler / MethodDownHandler（Alt+↑ / Alt+↓，macOS ⌃↑ / ⌃↓）：光标跳到上一个 / 下一个方法。Java 照 JavaMethodNavigationOffsetProvider：停在方法、构造函数、类名和类的右花括号，不停在字段；其他语言照默认的 Structure 元素（Kotlin 的属性也停）。只跳到别的行，滚动到可见。
- 主菜单 Navigate 加 Navigate in File ▸ Next Method / Previous Method，Last Edit Location 后面加 Next Edit Location（IntelliJ 的 JumpToNextChange：Last Edit Location 往回走以后再往前走）。
- keymap、Find Action、Keyboard Shortcuts 列表里都加上。

## 进度
