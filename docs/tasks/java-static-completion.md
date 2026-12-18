---
id: java-static-completion
title: Java 补全区分 static 成员
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-static-completion
pr: 666
claimed: 2026-12-18
files: [src/index/presentation.rs, src/infra/index_code_model.rs, src/index/nav.rs, src/domain/completion.rs]
---

## 要做什么

接着 kotlin-companion-completion（#664）：Java 类型的成员在值后面和类名后面都全列。IntelliJ 的 `JavaCompletionProcessor`
在第一次补全时（`withFilterStaticAfterInstance(first)`）值后面不列 static，类名后面从不列实例成员（`instanceAfterStatic`）。

## 进度

### 2026-12-18

- `presentation::CompletionText.companion` 改名 `class_level`：Kotlin 伴生对象成员，或 Java 的 static 成员（`java_static`：
  声明带 `static`，或接口 / 注解里的字段）。
- `nav::type_qualified` 也认 Java；`IndexCodeModel::members` 对 Java 声明同样按 `class_level` 分，类名访问时父类的 static 也列
  （Kotlin 的伴生对象成员不继承，只看第一层）。读不到声明文本时（没源码的库）照旧都列。
- 测试 `a_java_value_reaches_instance_members_and_a_type_name_its_static_ones`。
- 没做：第二次 Ctrl+Space 在值后面也列 static（Junction 的补全没有调用次数）。
- 发现：Java 方法的补全项 `use(Stat s)` 在窄列表里被截成 `use…`，列表没有按尾巴文字放宽，另开任务。
