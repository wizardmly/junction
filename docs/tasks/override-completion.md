---
id: override-completion
title: 类体里补全 override
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/override-completion
pr: 781
claimed: 2026-12-26
files: src/usecase/complete_code.rs、src/infra/index_code_model.rs、src/index/overrides.rs、src/domain/completion.rs、src/domain/overrides.rs、src/ui/completion.rs、src/ui/file_editor/overrides.rs
---

## 要做什么

Kotlin 类体里打 `onCre`，Android Studio 给 `override fun onCreate(savedInstanceState: Bundle?) {...}`，选中写出整个重写；Junction 现在什么也不给。照 IntelliJ 的 `OverrideKeywordHandler`。

## 进度

### 2026-12-26

- `index::overrides::overridables`：光标在类 / object / companion 的声明开始处，或在 `override fun ` 之后时，给出还没声明的可重写成员；`Candidate::overriding`（代码、要替换的起点、要 import 的类）。成员查找和模板与 Ctrl+O 共用（`index::overrides::undeclared`、`domain::overrides::generate_with`）。
- 按成员名或 `override` 匹配，抽象成员在前；选中替换掉已打的修饰词，光标停在方法体第一行末尾，一起加 import。
- 顺带改 Ctrl+O：`super<X>` 只在两个直接父类型都带实现时写（`Member::ambiguous`，照 `KtOverrideMembersHandler` 的 `QualifiedSuper`），以前多个父类型就写。
- 测试里 `completion_texts` 按项目内路径缓存，两个测试用同一路径会读到别人的内容，测试文件要起不同的名字。
- 耗时（nowinandroid 106 个有父类型的类里打一个字母）：中位数 1.1ms，最大 25ms。
- 没做：Java 类体里的重写补全；泛型父类型的类型参数替换沿用 Ctrl+O 的做法。
