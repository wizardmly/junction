---
id: param-doc-references
title: 文档注释里的名字算引用（@param、方括号链接、{@link}）
features: "代码导航：Go to Declaration、Find Usages；重构：Rename"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/param-doc-references
pr:
claimed: 2026-12-25
files: src/index/doc_references.rs（新）、src/index/locals.rs、src/index/nav.rs、src/index/service.rs、src/ui/file_editor/caret_usages.rs
---

## 要做什么

KDoc 的 `@param name`、`[name]` 和 Javadoc 的 `@param name`、`@param <T>` 在 IntelliJ 里是引用：
改参数或泛型参数的名字时跟着改，Find Usages 列出来，Ctrl+点能跳到参数，光标停在参数上时也高亮。
现在 `locals::resolve` 只看代码，改名以后注释里还是旧名字。

注意 `Local::uses` 也给 Inline Variable 用，注释里的位置要另外放。先确认 IntelliJ 的用处分组叫什么。

## 进度

### 2026-12-25

- 认领。
