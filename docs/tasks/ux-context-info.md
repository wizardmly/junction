---
id: ux-context-info
title: 编辑器 Context Info（Alt+Q）
features: 编辑器 › 导航与提示
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-context-info
pr: 520
claimed: 2026-12-11
files: src/index/context_info.rs, src/ui/file_editor/context_info.rs, src/ui/file_editor.rs, src/ui/keymap.rs, docs/FEATURES.md
---

## 要做什么

照 IntelliJ 的 `ShowContainerInfoHandler`（View › Context Info，Alt+Q，macOS ⌃⇧Q）：光标所在的类 / 方法的声明行滚出视口上沿时，按 Alt+Q 在编辑器顶部浮出它的声明头（从注解到 `{`，带行号），再按一次换外面一层；动光标、滚动、改字、按 Esc 时消失。

## 进度

- 2026-12-11：做完。
  - `index::context_info`：`chain(lang, text, caret_line)` 从 `symbols::extract` 里取包住光标行的类型和函数，算出声明头 `Header { start, end }`（往上并入 `@` 开头的注解行，往下找括号深度为 0 的 `{` / `=` / `;`，跳过字符串和 `//` 注释，最多 12 行），由内到外排；`pick(chain, shown, visible)` 照 IntelliJ：没显示时取第一个首行不可见的，已显示 X 时取 X 外面第一个首行不可见的。
  - `ui/file_editor/context_info.rs`：动作 `ContextInfo`（Alt+Q，macOS ⌃⇧Q），符号在后台算；浮层是整份文字的只读 `EditorState` 副本（行号、缩进参考线、gutter 预留宽度同编辑器），滚到声明头，放在编辑器 `input_bounds` 处，并扣掉 gpui-component Input 中号的内边距（左 6、上 8），这样 gutter 和代码跟编辑器逐像素对齐。`expire_context_info` 在 render 开头比较光标、文字长度、滚动偏移，变了就关；Esc 走原来的 Escape 链；点浮层关闭。
  - 组件库加了两个读取器：`editor_style()`、`gutter_extra()`。
  - Keymap 页 View 下加 Context Info（`EditorContextInfo`）。
  - 测试：`index::context_info` 三个单元测试（Java 链、Kotlin 声明头、pick 的逐层外推）。
  - Xvfb：Kotlin 文件滚到方法体中间，Alt+Q 浮出 `fun load(` 三行（行号 9–11），再按一次换成 `@Suppress` 到 `) : Base() {`（行号 3–6），Esc 和 ↓ 都会关掉。
