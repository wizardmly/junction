---
id: ux-editor-indent-unit
title: 编辑器的缩进单位照 Code Style / 文件已有的缩进（不再固定 2 格）
features: docs/FEATURES.md 第 9 节 Code Style、第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-editor-indent-unit
pr: 502
claimed: 2026-12-11
files: src/ui/file_editor.rs, src/domain/code_style.rs, src/ui/status_bar.rs, docs/FEATURES.md
---

## 要做什么

编辑器从没调过 `set_tab_size`，Enter、Tab、Unindent on Backspace、补 `}` 都按 vendor 默认的 2 格缩进，而状态栏显示 “4 spaces”，AS 默认 4 格。照 IntelliJ 的 `CodeStyle.getIndentOptions(file)`：`.editorconfig` 的缩进优先；开着 “Detect and use existing file indents for editing” 时用文件已有的缩进（`IndentOptionsDetectorImpl`）；否则用 Code Style 里该语言的 Use tab character / Indent，其他语言用 IntelliJ 的默认。状态栏的缩进显示和实际用的一致；改了 Code Style 设置后已开的编辑器跟着变。

## 进度

- 2026-12-11：做完。
  - `domain::code_style::detect_indent`：照 IntelliJ 的 `IndentUsageStatisticsImpl` + `IndentOptionsAdjusterImpl`（父缩进栈、相对缩进次数、Tab 行多于空格行用 Tab、80% 阈值、最大 8 格、最多 500 行、大于 1MB 不检测）。IntelliJ 问格式化器哪些行是普通缩进，这里只算接在以 `{` `[` `:` `>` 结尾的行后面的缩进（`(` 后面的参数、XML 属性这类续行不算），注释行不算。
  - `CodeStyle::editing_indent` → `EditingIndent { tab, size }`：`.editorconfig` 优先，开着检测且不是纯文本时用检测结果（只看出是空格、看不出几格时用设置的格数），否则 Java / Kotlin / Groovy / XML 用 Code Style 的设置，其他语言用 IntelliJ 默认（JSON、YAML、Dart、Ruby 2 格，Go、Makefile Tab，其余 4 格）。
  - `FileEditor::apply_indent`：打开、保存、磁盘重新载入时调 `set_tab_size`，并把 `TextFormat::indent`（改成 `String`）设成 `EditingIndent::label()`，状态栏显示的就是实际用的；设置观察者里 `code_style` 变了就重算。原来 `TextFormat::of` 里那套只给状态栏用的猜测删掉了。
  - Settings › Code Style 的说明改成 “Typing and Reformat keep a file's own indent unit…”。
  - 测试：全量 990 个通过；`code_style` 单测（`detects_the_files_own_indent`、`editing_indent_follows_editorconfig_the_file_then_code_style`）；release 构建 11 个警告；Linux Xvfb 实测：Main.kt 状态栏 “4 spaces”，Enter / 补 `}` / Tab 都是 4 格；2 格缩进的 Two.kt 状态栏 “2 spaces”、Enter 缩进 2 格；关掉 Detect and use existing file indents 点 Apply 后 Two.kt 状态栏立刻变 “4 spaces”，再打开变回 “2 spaces”。
  - 没做：状态栏缩进的弹出菜单（IntelliJ 在那里能关检测、跳到设置）；Diff / Merge 等其他编辑器还是 vendor 默认的 2 格。
