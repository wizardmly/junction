---
id: editor-caret-copies
title: 大文件里移动光标和打字时，主线程不再反复复制全文
features: 编辑器性能
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editor-caret-copies
pr: 930
claimed: 2027-01-01
files: [vendor/gpui-base/src/input/base/state.rs, src/ui/file_editor/caret_usages.rs, src/ui/file_editor/import_hint.rs, src/ui/file_editor/brace_match.rs, src/ui/file_editor.rs, src/ui/file_editor/fixes.rs, src/ui/file_editor/problems.rs, src/ui/file_editor/previews.rs, src/ui/file_editor/test_marks.rs, src/ui/file_editor/breakpoints.rs, src/usecase/dependency_updates.rs, docs/FEATURES.md]
---

## 要做什么

在 38k 行的 Kotlin 文件里打字和移动光标时 perf 显示：编辑器每次 notify 都把整个
Rope 复制成字符串（`state.value()`），有几处只是为了取长度。去掉这些主线程复制。

## 进度

- 2027-01-01：`caret_usages` / `import_hint` / `line_count` 用 `state.text()`（Rope）代替
  `state.value()`；`brace_match`、`update_problems`、`update_inspections`、`update_previews`、
  `update_test_marks` 传 Rope 克隆到后台再转字符串；`follow_breakpoints` 的上一版文本存 Rope；
  `dependency_updates::has_sites` 让普通源文件跳过版本位置扫描；gpui-base 的 `value()` 预分配。
  `caret.sh`（3.8 万行 Kotlin，第 20000 行移动 300 次）主线程 18 → 13 ms/键。
  坑：`value()` 每次调用都复制整个文件，`observe` 回调里只用 `text()`。
  剩下：Sticky Lines 每帧对固定行调 `syntax_styles`（大文件里占主线程约 4%），这次没动。
