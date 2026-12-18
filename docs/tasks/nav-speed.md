---
id: nav-speed
title: Go to Declaration 的解析提速（Find Usages 逐处判断也用它）
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-speed
pr: 659
claimed: 2026-12-18
files: [src/index/nav.rs, src/index/special.rs, src/index/symbols.rs, src/index/store.rs]
---

## 要做什么

`nav::definitions` 在 Big.kt（7270 行）上逐个跳转 2152 处成员访问共 6.2 s，平均每处约 2.9 ms；Find Usages 对每处用法都要调一次。
拆开量：

- `special::enclosing_type`（不带限定的名字找所在类时用）每次用 tree-sitter 把整个文件重新解析一遍，约 9.4 ms；
- `nav::declared_type` 每次编译 3 个带名字的正则、扫整个文件，约 1.5 ms。

## 进度

### 2026-12-18

- `symbols::extract_shared(lang, text) -> Arc<Vec<Symbol>>`：按 (语言, `store::text_hash`, 长度) 记住最近 8 个文本的解析结果；
  `special::enclosing_type` 改用它（`store::text_hash` 改成 `pub(crate)`）。
- `nav::cached_regex(pattern)`：线程内按模式串缓存编译好的正则（超过 1024 个清空）；`declared_type`、`return_type`、
  `generic_type`、`special::extension_receiver` 改用它。
- `nav::lines_mentioning(text, name)`：只取整词提到这个名字的行，`declared_type` / `generic_type` 只在这些行上匹配
  （按模式、按行的顺序取第一个，和以前在整个文件上匹配等价，只是不再认跨行的声明）。
- 量法：临时 test 对 Big.kt 里所有 `.小写成员` 逐个 `definitions`，结果写成签名文件前后对比（没提交）。
  6.17 s → 1.47 s（每处 2.9 → 0.68 ms），2152 处的目标逐个一样。拆开：`declared_type` 3.15 s → 0.79 s，
  `special::receivers`（找所在类）20.3 s → 0.51 s。
- 测试：`finds_lines_naming_a_word_and_reuses_parses`；`cargo test` 1121 个全过，release 构建 11 个警告（没新增）。
  Linux Xvfb：`rs.map { it.load() }` 上 Ctrl+B 直接跳到 `Repo.load`，`count` 上 Alt+F7 列出声明和 3 处用法。
- 剩下：`receiver_type` / `element_type` 查成员声明那一行时每次从磁盘读整个文件，可以改读索引里的文本或缓存。

