---
id: param-doc-references
title: 文档注释里的参数名算引用（@param、方括号链接）
features: "代码导航：Go to Declaration、Find Usages；重构：Rename"
status: open
owner:
branch:
pr:
claimed:
files: src/index/locals.rs、src/index/type_parameters.rs、src/index/service.rs
---

## 要做什么

KDoc 的 `@param name`、`[name]` 和 Javadoc 的 `@param name`、`@param <T>` 在 IntelliJ 里是引用：
改参数或泛型参数的名字时跟着改，Find Usages 列出来，Ctrl+点能跳到参数，光标停在参数上时也高亮。
现在 `locals::resolve` 只看代码，改名以后注释里还是旧名字。

注意 `Local::uses` 也给 Inline Variable 用，注释里的位置要另外放。先确认 IntelliJ 的用处分组叫什么。

## 进度
