---
id: editorconfig-inline-comments
title: .editorconfig 带行尾注释的属性值被忽略
features: [M1]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/editorconfig-inline-comments
pr: 904
claimed: 2026-12-31
files: [src/domain/editorconfig.rs]
---

## 要做什么

`max_line_length = 140 # ktlint official` 这类写法（Jetchat 等 Android 项目常见）整行值被当成数字解析失败，Reformat Code 退回 120 列，把本不该折的行折了。IntelliJ 用 ec4j 解析：值里前面是空白的 `#` / `;` 开始行尾注释（规范 0.15 起不再这样，但 IntelliJ 实际如此）。

## 进度

- 2026-12-31：`domain/editorconfig.rs` 加 `without_comment`，属性值按 ec4j 的规则去掉行尾注释（`#` / `;` 前面是空白才算）。对缩进（`indent_size = 2 # …`）和 `max_line_length` 都生效。
- 剩下：节标题行 `[*.kt] # …` 带注释的写法仍不识别。
- Linux Xvfb 实测：Jetchat（`max_line_length = 140 # ktlint official`）Reformat Code 不再折 126 列的签名。Windows 未实测。
