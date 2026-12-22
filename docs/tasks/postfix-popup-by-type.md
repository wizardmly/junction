---
id: postfix-popup-by-type
title: 补全弹窗列出按类型适用的后缀模板（输入 `user.n` 就有 nn / null）
features: [Live Templates]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/postfix-popup-by-type
pr: 725
claimed: 2026-12-22
files: [src/domain/postfix_templates.rs, src/ui/completion.rs, src/ui/file_editor/postfix.rs, src/index/kotlin_types.rs, src/index/postfix.rs, vendor/gpui-component/src/input/popovers/completion_menu.rs]
---

## 要做什么

- 弹窗：现在只有打全模板的键（`user.nn`）才列出来。IntelliJ 的 `PostfixTemplatesCompletionProvider` 按前缀匹配（`MyGroupPrefixMatcher`，或经 `LiveTemplateCompletionContributor` 的普通匹配），`user.` 就列出全部适用的模板，`user.n` 列 `nn` / `null`，排在普通补全后面（`LiveTemplateWeigher`）；键打全时排最前。整词匹配（`MyPrefixMatcher`）只用在单元测试里，之前照它做错了。
- Kotlin 模板按表达式类型筛选（`ExpressionTypeFilter`），类型用 `index::kotlin_types`：`if` / `while` / `not` 等只给 Boolean，`nn` / `null` 只给可空类型，`for` / `fori` / `itor` 只给能迭代的，`with` 不给基本类型，`spread` 只在实参里给数组，`sout` 不给 Unit。
- `arrayOf`：基本类型用 `intArrayOf` 等；`arg` 只作为整条语句时提供。

## 进度

### 2026-12-22

- 认领。
- `domain::postfix_templates`：`at_kotlin` / `at_java` 多收 `Match`（`Key` 是 Tab 展开，`Prefix` 是弹窗列表），都返回 `Found`；`Ty` 按 IntelliJ 的 filter 拆细，`kotlin_fits` / `java_fits` 返回 `Option<bool>`，None 是类型推不出：键名打全时放行，只打了前缀时不列。`is_statement` 认单行 lambda，也排除 `(`、`,`、`=` 后面换行的表达式。
- 新文件 `index::postfix`：弹窗和 Tab 都从这里问，两边结果一致。弹窗选中的模板用示例文字指明是哪一个。
- `kotlin_types`：`?.`、`map[key]`、`Map.get`、`takeIf` 的结果带 `?`，`!!` 去掉 `?`，`vararg` 参数是数组；新增 `expression_type`、`iterates`。之前 `?.` 的结果当作非空，提取函数和 Specify type explicitly 会少写 `?`。
- 补全弹窗：换了一批项后仍按上一批的宽度量，宽度不跟着变，长的参数和名字被挤掉；现在每批重新量，超过最大宽度的类型 / 参数按字数截断加省略号。点后面不再列普通的 live template（`topics.i` 里的 `ifn`）。模板有了图标。
- 性能：nowinandroid 里 21209 个 `.` 处各问一次，平均 0.5 ms，最慢 45 ms，在后台线程算。
- 测试：单测；Xvfb 实测 Kotlin（`topics.fo`、`topics.firstOrNull().n`、`topics.`）和 Java（`items.fo`）。
- 没做：`a == b.if` 取整条语句、`a + b.par` 选表达式；`if (x != null)` 里的智能转换；Postfix Completion 设置页。退格后弹窗会关掉，IntelliJ 会留着。
