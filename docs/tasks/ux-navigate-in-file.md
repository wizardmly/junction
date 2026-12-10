---
id: ux-navigate-in-file
title: Navigate › Navigate in File（Next / Previous Method）和 Next Edit Location
features: Next / Previous Method
status: done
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

- 2026-12-10：做完。`src/index/method_nav.rs` 的 `stops(lang, text)` 从 `symbols::extract` 算停靠点（Java 只取类型和可调用的，加类的右花括号；其他语言取全部），`target(stops, caret_line, down)` 照 IntelliJ 只跳到别的行。`src/ui/file_editor/method_nav.rs`：动作 `MethodDown` / `MethodUp`（Alt+↓ / Alt+↑，macOS ⌃↓ / ⌃↑），后台算停靠点，发 `FileEditorEvent::Navigate`，这样跳转进导航历史。`workspace/navigation.rs` 加 `next_edit_location`：沿 `edit_walk` 往回一步，不在走的过程中时提示 “No more edit locations”。主菜单 Navigate 加 Next Edit Location 和 Navigate in File ▸，keymap、Find Action、Keyboard Shortcuts 列表都加了。
- 测试：`java_stops_at_methods_classes_and_closing_braces`、`kotlin_stops_at_structure_elements`、`goes_to_other_lines_only`。Linux（Xvfb）实测：OfflineFirstNewsRepository.kt 里 Alt+↓ 从 50 行跳到 56 行 getNewsResources、再到 66 行 syncWith，两次 Alt+↑ 到 48 行类名，Back 回到 56 行；Last Edit Location 两次后 Next Edit Location 回到上一个位置。
- 差异：Junction 的 Structure 里没有 Kotlin 主构造函数的 val 参数，所以不会停在那里（IntelliJ 会停）。没做 Navigate in File 里的 Move Caret to Matching Brace 和 Custom Folding。
