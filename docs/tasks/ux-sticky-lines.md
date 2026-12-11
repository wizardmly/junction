---
id: ux-sticky-lines
title: 编辑器 Sticky Lines（滚动时顶部固定外层声明行）
features: 编辑器 › 显示
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-sticky-lines
pr: 521
claimed: 2026-12-11
files: src/index/sticky_lines.rs, src/ui/file_editor/sticky_lines.rs, src/ui/file_editor.rs, src/settings.rs, src/ui/settings_dialog.rs, vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

Android Studio（IntelliJ 2024.1 起）默认开着 Sticky Lines：往下滚时，光标外层的类、方法、lambda 等的首行固定在编辑器顶部（最多 5 行），作用域结束时被下一行顶出去；点固定行跳过去。照 IntelliJ 的 `StickyLinesCollector` / `VisualStickyLines` / `StickyLinesPanel` 做。

## 进度

- 2026-12-11：做完第一版。
  - `index::sticky_lines`：`scopes(lang, text)` 取 `symbols::extract` 的全部元素（行 = 名字所在行），Java 再加 `lambda_expression`、带类体的 `object_creation_expression`，Kotlin 再加 `lambda_literal`、`anonymous_function`、`object_literal`、`getter`、`setter`（行 = 节点起始行）；去掉不到 `MIN_SCOPE_LINES`（5）行的，同一行留最外层。`pinned(scopes, top, rows, limit, row)` 照 `VisualStickyLines.setYLocation` 算每行的 y（以行为单位，可为小数），含顶出和 “面板不超过视口一半”。
  - `ui/file_editor/sticky_lines.rs`：`update_sticky_lines(debounce)` 在打开时、每次编辑后（300ms 防抖）和设置切换时后台重算；`render_sticky_lines` 每帧按滚动位置算固定行，用 `deferred(anchored)`（优先级 0，补全等弹窗在它上面）画在编辑器 `input_bounds` 处并盖住 Input 的上内边距；文字用组件库新加的 `syntax_styles(range)` 取语法高亮，用主题的等宽字体和字号；行号右对齐到 `gutter_extra_left()`；行从后往前画、每行不透明，被顶出的行从上一行下面滑走；点击调 `set_cursor_position` 再 `set_scroll_offset` 把那一行放回原位；滚轮转给编辑器。
  - 设置：`DiffSettings.sticky_lines`（默认 true，键 `diff_sticky_lines`），Editor › General 页加 “Sticky Lines” 一节。
  - 顺手：Context Info 的浮层也往上盖住 Input 的 8px 上内边距。
  - 测试：`index::sticky_lines` 三个单元测试（Kotlin lambda 与短作用域、Java lambda 与匿名类、固定 / 顶出 / 上限）。
  - Xvfb：Compose 风格的 Kotlin 文件往下滚，顶部依次固定 `class Screen(`、`fun Content(id: Int) {`、`Column {`，到 `Column` 的 `}` 时它从上一行下面滑走；点 `fun Content` 光标到 9:5，那一行停在第二个固定位置。
  - 剩下：最大行数设置、按语言开关、固定行右键菜单（IntelliJ 有 Show Sticky Lines / Configure），另建任务再做。
