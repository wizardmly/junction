---
id: java-override-completion
title: Java 类体里补全重写方法和 getter / setter
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-override-completion
claimed: 2026-12-26
pr: 785
files: src/index/overrides.rs、src/infra/index_code_model.rs、src/usecase/complete_code.rs、src/domain/overrides.rs、src/index/generate.rs
---

## 要做什么

Java 类体里打 `onCre`，Android Studio 给 `public void onCreate(Bundle savedInstanceState) {...}`，打字段名相关的字母还给 getter / setter，选中写出整个方法；Junction 现在什么也不给。照 IntelliJ 的 `JavaGenerateMemberCompletionContributor`。

## 进度

### 2026-12-26

- `index::overrides::java_methods`：判断光标在类体成员开头（前面是 `{` `}` `;`，语法树里直接在 `class_body` / `enum_body_declarations`），可带 `public` / `protected` / `@Override`；可重写方法复用 `super_members`，getter / setter 复用 `domain::generate` 的模板。候选是带 `overriding` 的 `Candidate`，`complete_code` 里排在其他候选之后（IntelliJ 的 priority -1）。
- 顺带修：`domain::overrides::member` 保留泛型方法的 `<T>`（`split_generics`）；`supertypes` 先压缩 Java 头里的换行；`SuperType::outer` 让 `View.OnClickListener` 取 `View` 里的那个。
- 耗时（intellij Java 源码 356 个有父类型的类）：`java_methods` 中位数 0.45ms，最大 9ms。
- 没做：`equals` / `hashCode` / `toString` 的向导项；`@Over` 的 “Override/Implement methods…”；匿名类写在字段初始化里时，类体里还会列出外层类的成员调用（IntelliJ 不列）。
