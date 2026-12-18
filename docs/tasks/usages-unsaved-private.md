---
id: usages-unsaved-private
title: Find Usages 读没保存的文本，private 声明只在本文件找
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/usages-unsaved-private
pr: 653
claimed: 2026-12-18
files: [src/index/nav.rs, src/index/service.rs]
---

## 要做什么

Xvfb 实测 Usages.kt：在 `class Counter {` 下面加一行不保存，`private var count` 上 Alt+F7：
- Declarations 里显示 “5 fun inc() { count += 1 }”：行号是新的，行文字是磁盘上旧文件那一行；当前文件的用法按磁盘上的文件找（`git grep`）。
- `count` 是 private 属性，却列出了 Big.kt 里 9 处 `.count`。IntelliJ 里 private 成员的使用范围只在声明它的类 / 文件里。

## 进度

- 2026-12-18：
  - nav.rs 加 `usages_with(index, root, word, lang, open)`：`open` 是（路径，编辑器文本），这个文件不用 `git grep` 的结果，改为逐行在文本里找，
    桥接的行文字和注释 / 字符串的跳过也按这份文本算；`usages_in_file` 改为接收文本，调用方自己读文件。`usages` 等于 `usages_with(.., None)`。
  - service.rs 的 `usages` 对项目里的文件传 `open`（查询前 #652 的 `sync_editor_text` 已经让索引跟上这份文本，Declarations 的判断也对）。
  - `nav::declared_private(line, word)`：声明行里名字前面有 `private` 修饰词。Kotlin / Java 的 private 声明（类成员、顶层）只保留声明文件里的用法。
    IntelliJ 里 Kotlin private 类成员的范围是这个类，这里放宽到文件（同一文件里别的类用同名 private 成员的情况很少）。
  - 单测 `usages_read_the_open_file_from_its_text`、`finds_private_declarations`。Linux Xvfb 实测：Usages.kt 加一行不保存，`count` 上 Alt+F7
    列出 4 处（以前 10 处），Declarations 是 “5 private var count = 0”。
  - 没做：Show Usages（Ctrl+Alt+F7）走同一个 `usages`，没有单独实测；其他打开且没保存的文件仍读磁盘。
