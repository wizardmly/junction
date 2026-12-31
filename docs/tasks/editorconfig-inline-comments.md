---
id: editorconfig-inline-comments
title: .editorconfig 带行尾注释的属性值被忽略
features: [M1]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editorconfig-inline-comments
pr:
claimed: 2026-12-31
files: [src/domain/editorconfig.rs]
---

## 要做什么

`max_line_length = 140 # ktlint official` 这类写法（Jetchat 等 Android 项目常见）整行值被当成数字解析失败，Reformat Code 退回 120 列，把本不该折的行折了。IntelliJ 用 ec4j 解析：值里前面是空白的 `#` / `;` 开始行尾注释（规范 0.15 起不再这样，但 IntelliJ 实际如此）。

## 进度
