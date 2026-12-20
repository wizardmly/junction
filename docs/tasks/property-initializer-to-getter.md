---
id: property-initializer-to-getter
title: Kotlin 意图 Convert property initializer to getter
features: [意图（Alt+Enter）]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/property-initializer-to-getter
pr: 696
claimed: 2026-12-20
files: [src/index/intentions.rs, src/ui/file_editor/fixes.rs, src/domain/intentions.rs, src/ui/settings_dialog.rs]
---

## 要做什么

AS 在 Kotlin 属性上 Alt+Enter 会列出 “Convert property initializer to getter”，Junction 在 nowinandroid 的 ForYouViewModel.kt 属性名上 Alt+Enter 什么都没有。照 IntelliJ 的 `ConvertPropertyInitializerToGetterIntention`（plugins/kotlin/code-insight/intentions-k2）和 `ConvertPropertyInitializerToGetterUtils.kt` 做，测试数据在 plugins/kotlin/idea/tests/testData/intentions/convertPropertyInitializerToGetter。

## 进度

### 2026-12-20

- 认领。
- 做完。`index::intentions::property_initializer_to_getter(text, caret, classes) -> Option<(Intention, Vec<String>)>`，在 `show_context_actions` 的 Kotlin 分支里排在 Specify type explicitly 后面，走 `Choice::Typed`（推出的类型要补 import 时一起补）。
- 判断照 `canConvertPropertyInitializerToGetterByPsi`：父节点是 source_file / class_body / enum_class_body（不是局部变量）、没有 receiver_type（扩展属性）、没有 getter / property_delegate、modifiers 里没有 const 和 @JvmField；`stopSearchAt` 用从光标往上找时碰到 lambda_literal / anonymous_function / 其他 *_declaration 就停。`uses_constructor_parameter` 按名字比对主构造函数里没有 val/var 的参数（IntelliJ 是 resolve，这里不处理同名遮蔽），`x.name` 的成员名不算。
- tree-sitter-kotlin 的坑：属性后面跟 `;` 再跟 setter 时，setter 是 property_declaration 的兄弟节点而不是子节点，所以 setter 两处都看。
- 生成：类型（显式写了就不动，否则 `introduce::kotlin_type` 或 `types::type_of`，Unit 不写，推不出不写）+ 换行 + 属性缩进加一级 + `get() = 初始化式`，多行初始化式每行加一级缩进（IntelliJ 靠格式化）；`var` 没 setter 再加 `set(value) = TODO()`（`KtPsiFactory.createPropertySetter`）。光标放在 `get()` 前。
- `FAMILIES` 加一行，Settings › Intentions 可关；设置搜索词加 “property initializer” / “getter”。
- 单测 `converts_a_property_initializer_to_a_getter` 覆盖 IntelliJ 测试数据里的 onPropertyName、propertyWithInitializerWithoutAccessors、semicolon、topLevelDeclaration、propertyWithInitializerWithSetter、errorType、hasReferenceToPrimaryCtorParameter/Property、const、jvmField、inapplicableIfExtensionProperty、inapplicableIfLocalVariable*、inapplicableIfNoInitializer、notInLambda。
- Linux Xvfb 实测（nowinandroid ForYouViewModel.kt）。没做：Convert property to function（要改所有用到它的地方，属于重构）。
