---
id: kotlin-backtick-names
title: Kotlin：反引号名字的函数和类进索引
features: 索引 / 跳转 / Structure
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-backtick-names
pr:
claimed: 2026-12-24
files: src/index/symbols.rs
---

## 要做什么

测试里常见的 `` fun `given a user then it loads`() `` 现在完全不在索引里（`symbols::Walker::push` 只收字母、`_`、`~`、`$` 开头的名字），所以 Structure、Go to Symbol、Find Usages 都看不到它。IntelliJ 的索引里名字不带反引号，补全时再加上。

要看的地方：`Symbol.col` 指向反引号还是名字，用 `col` 加名字长度算范围的代码（改名、光标处用法高亮、`bridge.rs`），光标处取词 `nav::is_word_char` 不认空格，补全插入时要加反引号。

## 进度

### 2026-12-24

- 认领。
