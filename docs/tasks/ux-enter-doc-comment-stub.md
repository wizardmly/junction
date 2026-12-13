---
id: ux-enter-doc-comment-stub
title: "`/**` 后按 Enter 照 IntelliJ 生成 Javadoc 的 @param / @return，单行 KDoc 里按 Enter 拆成多行"
features: 编辑器 Enter（注释）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-enter-doc-comment-stub
pr:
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
