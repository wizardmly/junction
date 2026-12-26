---
id: perf-java-recover
title: 大的 Java 文件里打到一半的行不再整个从头解析
features: 代码补全、大文件里打字
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-java-recover
claimed: 2026-12-26
pr:
files: src/index/symbols.rs（recovered / parse_blanked）
---

## 要做什么

6000 行的 Java 文件（EditorImpl.java）里打字，只要当前行还没打完（`foo("x`、`if (a.b(c`、`y.`），补全取本文件声明时 `symbols::recovered` 就把整个文件从头解析一到几遍，每遍约 20 ms。

## 进度
