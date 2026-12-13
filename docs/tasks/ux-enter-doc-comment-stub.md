---
id: ux-enter-doc-comment-stub
title: "`/**` 后按 Enter 照 IntelliJ 生成 Javadoc 的 @param / @return，单行 KDoc 里按 Enter 拆成多行"
features: 编辑器 Enter（注释）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-doc-comment-stub
pr: 588
claimed: 2026-12-13
files: vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

接着 ux-enter-in-comments 做剩下的部分：

- Java 里没关上的 `/**` 后按 Enter，照 IntelliJ 的 `JavaDocumentationProvider.generateDocumentationContentStub` 按下面的声明生成 `@param 参数`、`@param <T>`、`@return`（返回类型不是 void）、`@throws 异常`；类的类型参数和 record 的组件也生成 `@param`（用例：`enterAction/javaDoc` before2–5）。
- 生成时 `/**` 按下面声明的缩进重新缩进（javaDoc before2）。
- Kotlin 单行 KDoc `/** 文字 */` 里按 Enter，照 `KotlinEnterHandler.prepareKDocEndOnSeparateLine` 把 `*/` 放到单独一行，光标在开头时整段移到 ` * ` 后面（用例：`editor/enterHandler/SingleLineKDoc*`）。

不做：从父类方法继承参数说明（javaDoc before6）。

## 进度

- 2026-12-13：都在 vendor 的 `InputBaseState::comment_on_enter()` 里。
  - 没关上的 `/**` / `/*` 分支：先找下面第一个非空行（`below`）。`/**` 单独一行时整行换成按 `below` 的缩进写的 `/**` + ` * ` + 标签 + ` */`（`below` 是 `}` 时不跟它的缩进），同一行后面有代码时照旧在光标处插入、代码移到 ` */` 下面。
  - 新的模块级函数 `java_doc_stub(code)`：按文字解析声明头（跳过开头的注解，截到 `{` / `;` / `=`），方法给 `@param` 参数名（去掉参数上的注解、`final`、`[]`、`...`）、`@param <T>`、`@return`（有返回类型且不是 void，构造函数没有）、`@throws`；`class` / `interface` / `enum` / `record` 给类型参数，record 再给组件。字段、`@interface` 没有。辅助函数 `matching`、`top_level_paren`、`split_top_level`、`strip_annotations`。
  - Kotlin 单行 KDoc：光标在 `/**` 那一行而同一行后面有 `*/` 时，`/**`（或光标前去掉尾随空格的位置）到 `*/` 之间换成 `\n{行缩进} * 文字\n{行缩进} `，光标在 ` * ` 后（照 `KotlinEnterHandler.prepareKDocEndOnSeparateLine` / `splitInlineKDocAtContentStart`）。
  - 修上一轮的问题：没关上的判断以前只看“光标后不是 `*/` 开头”，`/** |Doc */` 会被当成没关上而多补一个 `*/`，现在要求这一行光标后没有 `*/`。
  - 单测：`test_enter_in_comments` 加了 javaDoc before2–5（before3 我们不把 `/**` 缩进到类体缩进，IntelliJ 会，因为它整体重新格式化）、Kotlin `SingleLineKDoc*` 全部 6 个；新 `test_java_doc_stub`。
  - 剩下：javaDoc before6 从父类方法继承参数说明；“Insert documentation comment stub” 设置项。
