---
id: big-file-parse-once
title: 大文件里打字时不重复解析
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/big-file-parse-once
pr:
claimed: 2026-12-31
files: [src/index/symbols.rs, src/index/kotlin_syntax/names.rs]
---

## 要做什么

3.8 万行的 Kotlin 文件里打字时，补全每次按键把整个文件重复解析好几遍。

## 进度
