---
id: sec33-reformat-rest-75
title: Reformat：Java 的 Extends / implements list 换行
features: 第 33 节
status: claimed
owner: Codex / Jake
branch: task/sec33-reformat-rest-75
pr:
claimed: 2026-12-13
files: src/domain/reformat.rs, src/ui/settings_dialog.rs
---

## 要做什么

Settings › Code Style › Java › Wrapping and Braces 目前跳过了 Extends / implements list。对照 IntelliJ 的 EXTENDS_LIST_WRAP，接通已有的 `Wrapping::extends`，支持四种换行方式，核对与 Extends keyword 和 Align when multiline 的组合。只处理 Java 声明里的列表，泛型类型参数的上界、类型实参里的逗号和注释不能被误拆。

补充短行、超长行、泛型和二次格式化的单元测试。按 HANDOFF.md 第 6.4 节用 Signal 最大的 60 个 Kotlin 文件和 60 个含 `@param` 的 Java 文件跑 `corpus`，对比默认输出并验证开启选项后第二次格式化不再变化。

## 进度

- 2026-12-13：从第 74 批拆出。Java 已有 Extends keyword 和对齐选项，列表换行目前仅 Kotlin 接入。
