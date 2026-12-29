---
id: editor-todo-highlight
title: 编辑器里高亮 TODO 注释并在错误条上打标记
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editor-todo-highlight
pr: 858
claimed: 2026-12-29
files: vendor/gpui-base/src/input/base/element.rs, src/domain/todo.rs, src/ui/file_editor/todo_marks.rs, src/ui/file_editor.rs, src/ui/file_editor/error_stripe.rs, docs/FEATURES.md
---

## 要做什么

IntelliJ 在编辑器里把注释中的 `TODO` / `FIXME` 项画成 `TODO_DEFAULT_ATTRIBUTES`（深色 8BB33D、浅色 008DDE，斜体），多缩进一级的后续注释行算同一项（`IndexPatternSearcher.findContinuation`），错误条上打标记，悬停显示内容。现在编辑器里 TODO 注释和普通注释一样是灰色。照着做。

## 进度

- 2026-12-29：`domain::todo::items(text, comments)` 照 `IndexPatternSearcher` 找项和后续行（`Comment` 去掉注释开头和结尾），注释范围用 `index::text_search::regions`；`ui/file_editor/todo_marks.rs` 在渲染前比较文本，变了就在后台重算（打字时等 300 ms），画装饰并把行号交给错误条。
- 坑：`gpui::combine_highlights` 用哈希集合叠加重叠的样式，谁的颜色生效取决于它在列表里的序号，TODO 有的绿有的灰；`vendor/gpui-base` 的 `element.rs` 里换成按顺序叠加的 `layer_highlights`（语法色、语义色、装饰、跳转链接、诊断都走它）。vendor 包的测试 `cargo test` 不会跑，改这个函数时把测试临时拷进主 crate 验证。
- Linux Xvfb 实测（Jetchat，不在 git 里）：TODO、缩进的后续行、行尾 `// fixme later` 都高亮，错误条有两个标记；同一项目里在文件中查找、TODO 工具窗口正常。
- 剩下：自定义 TODO 模式（Settings › Editor › TODO）；TODO 工具窗口和 IntelliJ 一样列出后续行。
