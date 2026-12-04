---
id: fix-usages-emoji-panic
title: 修复：三引号字符串里有 emoji 等多字节字符时词法扫描崩溃
features: "体验"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-usages-emoji-panic
pr: 361
claimed: 2026-12-04
files:
  - src/index/nav.rs
---

## 要做什么

`nav::comments_and_strings`（找注释和字符串的词法扫描）在 Kotlin / Python 等的三引号字符串里逐字节前进，再用 `text[j..]` 切字符串，碰到 emoji 等多字节字符时 j 落在字符中间，直接 panic。在 Signal-Android 上对 `SignalDatabase.messages` 做 Find Usages 时就崩了一个工作线程（那个文件的用处被漏掉）；补全判断光标是否在字符串里也用它，这类文件里的补全也会失效。

## 进度

- 2026-12-04：三引号结尾的比较改成按字节比（`b[j..].starts_with(&b[i..i + 3])`）。`nav::tests::lexes_comments_and_strings` 加了三引号字符串、普通字符串和行注释里有 emoji 的例子；改之前这个测试 panic，改之后通过。
- 同一天：`bench_backend` 在 Signal-Android 上对 `SignalDatabase.messages` 做 Find Usages：修复前 2.7 秒、796 处（panic 打印调用栈花掉大部分时间，崩掉的文件里的用处丢了），修复后 0.16 秒、824 处。
