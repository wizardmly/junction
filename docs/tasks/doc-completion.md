---
id: doc-completion
title: KDoc / Javadoc 里的代码补全：标签、参数名、[链接] 和 {@link}
features: 代码补全
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/doc-completion
pr: 773
claimed: 2026-12-26
files: src/index/doc_completion.rs、src/usecase/complete_code.rs、src/ui/completion.rs、src/domain/completion.rs、vendor/gpui-base/src/input/base、vendor/gpui-component/src/input/popovers/completion_menu.rs
---

## 要做什么

文档注释里打 `@pa`、`@param `、`[Main`、`{@link Ma`，按 Ctrl+Space 也什么都不出。照 IntelliJ 的 `JavadocModCompletionItemProvider` 和 Kotlin 插件的 `KDocTagCompletionProvider`、`K2KDocParameterNameContributor`、`K2KDocCallableCompletionContributor` 补上：标签名、参数名、引用的类和成员。

## 进度

### 2026-12-26

- 认领。
- `index::doc_completion::place` 判断光标在文档注释的哪个位置：标签名、参数名、引用（类 / 成员）；`java_syntax::doc_end`、`kotlin_syntax::doc_end` 给出注释后面的声明从哪开始，标签按声明的种类过滤。
- `usecase::complete_doc::complete` 列候选：没导入的类和函数写全名，Java 方法写擦除后的参数类型，Java 正文里的类包成 `{@link …}`。界面在 `ui/completion.rs` 的 `doc_items`；`@`（两种语言）和 `#`（Java）是触发字符；文档注释不问语言服务器。
- 补全弹窗里按 Enter 后马上接着打字，字会落在插入前的位置：`completion_menu.rs` 的 `select_item` 原来用异步任务插入，改成 `window.defer`，在下一个按键之前完成。
- Kotlin 注释里打 `[` 补 `]`（`kotlin_typed_pair`）。
- **修复回归**：#758 起 `.kt` / `.kts` 的编辑器用 `kt` / `kts` 作语言名（为了两套颜色），而 gpui-base 里的打字规则比较的是 `"kotlin"`，窗口里所有 Kotlin 专属的打字规则都没生效（`${` 补 `}`、`fun <` 补 `>`、Backspace、Enter 等）。`LayoutMode::language_name` 现在返回解析别名后的名字（`EditorLanguage::canonical_name`），测试 `test_kdoc_link_bracket` 里有用 `kt` / `kts` 的例子。坑：打字规则的单元测试用的都是 `"kotlin"`，测不出这种问题，改语言名后要在真窗口里试。
- 检查：nowinandroid 和 intellij 1248 个 Java 文件上，代码补全的结果和之前逐项一致，耗时不变。
- 没做：Java 的 `##` 片段、`{@snippet}` 的属性、别处同名参数的 `@param` 说明、`@see` 优先列父类、`null` / `true` / `false` 写成 `{@code}`、`@value` 只列常量、Tab 选中时补 `}`、`[kotlin.` 后没打字时列子包、`[A.` 后列扩展函数。
