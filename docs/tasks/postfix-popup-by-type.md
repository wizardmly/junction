---
id: postfix-popup-by-type
title: 补全弹窗列出按类型适用的后缀模板（输入 `user.n` 就有 nn / null）
features: [Live Templates]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/postfix-popup-by-type
pr:
claimed: 2026-12-22
files: [src/domain/postfix_templates.rs, src/ui/completion.rs, src/ui/file_editor/postfix.rs, src/index/kotlin_types.rs]
---

## 要做什么

- 弹窗：现在只有打全模板的键（`user.nn`）才列出来。IntelliJ 的 `PostfixTemplatesCompletionProvider` 按前缀匹配（`MyGroupPrefixMatcher`，或经 `LiveTemplateCompletionContributor` 的普通匹配），`user.` 就列出全部适用的模板，`user.n` 列 `nn` / `null`，排在普通补全后面（`LiveTemplateWeigher`）；键打全时排最前。整词匹配（`MyPrefixMatcher`）只用在单元测试里，之前照它做错了。
- Kotlin 模板按表达式类型筛选（`ExpressionTypeFilter`），类型用 `index::kotlin_types`：`if` / `while` / `not` 等只给 Boolean，`nn` / `null` 只给可空类型，`for` / `fori` / `itor` 只给能迭代的，`with` 不给基本类型，`spread` 只在实参里给数组，`sout` 不给 Unit。
- `arrayOf`：基本类型用 `intArrayOf` 等；`arg` 只作为整条语句时提供。

## 进度

### 2026-12-22

- 认领。
