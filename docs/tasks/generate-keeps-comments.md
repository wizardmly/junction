---
id: generate-keeps-comments
title: Generate / Extract Method 插入成员时不拆走行尾注释
features: Generate、Extract Method
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/generate-keeps-comments
pr:
claimed: 2027-01-02
files: src/domain/line_edit.rs, src/index/generate.rs, src/index/extract_method.rs
---

## 要做什么

光标所在成员后面有行尾注释时，Generate（以及同样逻辑的 Override / Implement、Extract Method）把新成员插在注释前面，注释被挪到新方法的 `}` 后。应该留在原行。

## 进度
