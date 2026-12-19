---
id: copy-reference-overloads
title: Copy Reference：Java 重载方法带参数类型（IntelliJ 的 `pkg.Cls#m(int, java.lang.String)`）
features: "编辑器：Copy Reference"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/copy-reference-overloads
pr:
claimed: 2026-12-19
files:
  - src/index/reference.rs
---

## 要做什么

FEATURES.md 的 Copy Reference 一行记着“和 IntelliJ 不同：重载方法不带参数类型”。IntelliJ `JavaQualifiedNameProvider.getQualifiedName`：方法 `MethodSignatureUtil.hasOverloads` 时在 `pkg.Cls#name` 后面加 `getParameterString`：`(` + 各参数 `PsiType.getCanonicalText()` 用 `", "` 连起来 + `)`，例如 `a.b.Main#run(int, java.lang.String)`、`(java.util.List<java.lang.String>)`、`(int[])`、`(java.lang.String...)`。

这次只做 Java；Kotlin 函数在 IntelliJ 里走 light class 的 Java 签名（`Int` → `int`、`String` → `java.lang.String`），另开任务。

## 进度

### 2026-12-19

- 认领。
