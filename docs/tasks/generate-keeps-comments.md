---
id: generate-keeps-comments
title: Generate 插入成员保留行尾注释；Surround With 不包切开代码块的选区
features: Generate、Extract Method
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/generate-keeps-comments
pr: 942
claimed: 2027-01-02
files: src/domain/line_edit.rs, src/index/generate.rs, src/index/extract_method.rs, src/index/surround.rs
---

## 要做什么

光标所在成员后面有行尾注释时，Generate（以及同样逻辑的 Override / Implement、Extract Method）把新成员插在注释前面，注释被挪到新方法的 `}` 后。应该留在原行。

## 进度

- 2027-01-02：
  - `domain::line_edit::past_trailing_comment`：成员结束位置越过同一行后面的 `//` 或 `/* */` 注释；`index/generate.rs` 的 `class_at`（Generate、Override / Implement 共用）和 `index/extract_method.rs` 的 `insert_at` 用它。
  - 走查 Surround With 又发现：选区切开代码块（多选了一个 `}`）时照样列出 if / try 等，包出来的代码是坏的。`index/surround.rs` 加 `balanced`，`surrounds_statements` 对括号不成对的整行返回 false，弹窗只剩注释区域和模板。
  - 单测 1670 通过，Linux Xvfb 实测两处。
