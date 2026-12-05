---
id: ux-fold-java-imports
title: 体验：Java 文件的 import 也默认折叠；大文件的默认折叠等后台解析完再做
features: "编辑器 / 代码折叠"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-fold-java-imports
pr: 365
claimed: 2026-12-04
files:
  - vendor/gpui-component/src/highlighter/input_adapter.rs
  - vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

ux-fold-by-default（#364）只折得了 Kotlin 的 import：Java 每个 import 是一个单独的语法节点，编辑器没有整段的折叠范围。实测还发现大文件（Signal 的 ApplicationContext.java、MessageTable.kt）连文件头也没折：大文件在后台解析，第一次算折叠范围时还没有语法树。

## 进度

- 2026-12-04：完成。
  - vendor `input_adapter.rs` 的 `extract_fold_ranges_in_range`：根节点下连在一起的 `import_declaration`（Java、Go）合成一个折叠范围（至少跨三行，和别的范围同一标准），中间的空行不打断，注释或其他声明会打断。
  - vendor `state.rs`：默认折叠挪进 `apply_default_folds`。`update_fold_candidates` 算出的范围是空的（树还没好）就先不折、保留待折的行；后台解析结果到达的 `apply_highlighter_fold_candidates` 里再折，然后清空，以后编辑不会再触发。
  - Signal 上实测：ApplicationContext.java 打开时版权头和第 19–161 行的 import 折起；MessageTable.kt（286 KB）也折起。
