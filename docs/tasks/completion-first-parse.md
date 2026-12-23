---
id: completion-first-parse
title: 补全第一次用到的库文件并行解析
features: 编辑器 / 补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-first-parse
pr:
claimed: 2026-12-23
files: src/infra/index_code_model.rs
---

## 要做什么

- 补全要读候选的声明（参数、类型、能否访问），第一次用到的文件逐个读入解析：nowinandroid 里打两个字母平时 14 ms，第一次遇到一批库文件时 300 ms 以上。改成并行。

## 进度

### 2026-12-23

- 认领。
