---
id: unsaved-member-types
title: 类型推断和补全读别的文件时用编辑器里没保存的文本
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/unsaved-member-types
pr: 668
claimed: 2026-12-18
files: [src/index/store.rs, src/index/nav.rs, src/index/special.rs, src/infra/index_code_model.rs]
---

## 要做什么

接着 #656 / #657（Find Usages、Quick Doc、弹窗读打开的文档）：`nav::receiver_type` / `element_type` 等按索引里成员的行号
去读声明那一行，用的是磁盘上的文件。别的文件打开着、改过没保存时，索引（`sync_text`）已经按编辑器文本建了，行号是新的，
磁盘上那一行却是旧内容，于是 `repo.items.` 的类型推不出来，补全的参数 / 类型文字也对不上。

## 进度

### 2026-12-18

- `ProjectIndex.edited`：`sync_text` 按未保存文本建条目时记下这份文本，保存后去掉；`read_text(path)` 在条目来自未保存文本
  （mtime 0）时返回它，否则读磁盘；`edited_hash(path)` 给按 mtime 做键的缓存用。
- 改用 `read_text` 的地方：`nav::receiver_type` 和元素类型里读成员声明行、`git grep` 找到的出现处、`mark_other_symbols`、
  `special::targets`（命名实参）和参数用法；`IndexCodeModel::completion_texts` 的缓存键对未保存文本用它的哈希。
- 测试 `an_unsaved_files_members_are_typed_from_its_editor_text`（不改时失败），`store` 的 sync 测试补了 `read_text` 断言。
- 没改：只拿到 `root` 的函数（`usage_ranges`、`line_of`），调用方已经传了打开的文档或只用于显示。
