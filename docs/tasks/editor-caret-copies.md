---
id: editor-caret-copies
title: 大文件里移动光标和打字时，主线程不再反复复制全文
features: 编辑器性能
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editor-caret-copies
pr:
claimed: 2027-01-01
files: [vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/caret_usages.rs, src/ui/file_editor/import_hint.rs, src/ui/file_editor/brace_match.rs, src/ui/file_editor.rs]
---

## 要做什么

在 38k 行的 Kotlin 文件里打字和移动光标时 perf 显示：编辑器每次 notify 都把整个
Rope 复制成字符串（`state.value()`），有几处只是为了取长度。去掉这些主线程复制。

## 进度
