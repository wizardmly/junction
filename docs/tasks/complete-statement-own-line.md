---
id: complete-statement-own-line
title: 智能补全语句不把上一条没写完的语句并进来
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/complete-statement-own-line
pr: 819
claimed: 2026-12-27
files: src/domain/complete_statement.rs
---

## 要做什么

实测发现：上一行是没写完的 `while (a < 10`，在下一行 `System.out.println(String.valueOf(a` 上按
Ctrl+Shift+Enter，两行被当成一条语句，得到 `println(String.valueOf(a))) {}`。IntelliJ 按语法树只补
光标所在的语句（`println(String.valueOf(a));`）。

## 进度

2026-12-27：完成。`statement_start` 只在上一行“没结束”（`ends_open` 或以 `? : * / < > & |` 结尾）
或本行 `continues_statement` 时往上并。单测 `leaves_an_unfinished_line_above_alone`，Linux 窗口实测。
