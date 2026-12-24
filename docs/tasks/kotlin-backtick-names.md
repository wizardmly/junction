---
id: kotlin-backtick-names
title: Kotlin：反引号名字的函数和类进索引
features: 索引 / 跳转 / Structure
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-backtick-names
pr: 746
claimed: 2026-12-24
files: src/index/symbols.rs
---

## 要做什么

测试里常见的 `` fun `given a user then it loads`() `` 现在完全不在索引里（`symbols::Walker::push` 只收字母、`_`、`~`、`$` 开头的名字），所以 Structure、Go to Symbol、Find Usages 都看不到它。IntelliJ 的索引里名字不带反引号，补全时再加上。

要看的地方：`Symbol.col` 指向反引号还是名字，用 `col` 加名字长度算范围的代码（改名、光标处用法高亮、`bridge.rs`），光标处取词 `nav::is_word_char` 不认空格，补全插入时要加反引号。

## 进度

### 2026-12-24

- 认领。
- `Symbol.name` 不带反引号（`symbols::unquoted`），`col` 和各处范围指向反引号里面，所以“`col` + 名字长度”的代码不用改。
- 取词换成 `nav::name_at(lang, text, offset)`：光标在反引号里（或反引号上）时给出整个名字。注释、字符串里的反引号不算；多行字符串里的 markdown（`` `${path.get()}` ``）靠 JVM 不允许的字符和 `$` 排除。`nav::not_the_name` 过滤掉反引号名字里的一部分，以及不带反引号的关键字。
- 改名：`rename::quoted` / `check_new_name` / `apply_all(text, kotlin, …)` 按需要加、去反引号。补全 `completion::written`、`imports::import_edit` 也会补上。Java 里写不出的名字不出现在 Java 补全里。
- 索引缓存版本 16 / 18，旧索引会重建一次。
- 核对：1304 个测试通过；约 4 万个 Kotlin 声明里反引号名字全部收集到，其他不变；4.3 万处调用的跳转没有变差。
- 没做：跳到声明时光标在反引号后一格（IntelliJ 停在反引号上）；原地改名时当前文件保留原来的反引号。
