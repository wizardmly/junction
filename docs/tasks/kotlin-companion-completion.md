---
id: kotlin-companion-completion
title: Kotlin 补全区分实例成员和伴生对象成员
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-companion-completion
pr: 664
claimed: 2026-12-18
files: [src/domain/completion.rs, src/usecase/complete_code.rs, src/usecase/import_class.rs, src/infra/index_code_model.rs, src/index/presentation.rs, src/index/nav.rs]
---

## 要做什么

`Repo(1).` 的补全列出了伴生对象里的 `const val MAX`，AS 不会（实例上访问不到伴生对象成员）；反过来 `Repo.` 列出了实例成员
`load()`、`id`，AS 只列伴生对象成员、嵌套类型和枚举项。

## 进度

### 2026-12-18

- `presentation::CompletionText.companion`：声明最近的类一级祖先是 `companion_object`（`in_companion`）。
- `CodeContext.type_access`（`nav::type_qualified`：Kotlin，点前面是大写开头、正好是接收者类型名的单词；`Repo(1).`、常量 `MAX.` 都不算），
  `CodeModel::members(types, type_access)`。
- `IndexCodeModel::members`：Kotlin 声明上，值访问去掉伴生对象成员和嵌套类型；类型名访问只留第一层类型的伴生对象成员、嵌套类型、
  枚举项，`object` 全留；有名字的伴生对象（成员的 container 是 `Repo.Factory`）在类型名访问时也算进来。Java 声明不变。
- 测试 `a_kotlin_value_reaches_instance_members_and_a_type_name_its_companion`。
- 没做：Java 的 static 成员（IntelliJ 在实例后面第一次补全不列 static，类名后面只列 static），symbols 里还没有 static 标记。
