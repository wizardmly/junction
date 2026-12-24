---
id: java-nested-class-by-place
title: Java 同名的嵌套类（Builder、Listener、Entry）按写它的地方认准是哪一个
features: "代码补全；Go to Declaration"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-nested-class-by-place
pr:
claimed: 2026-12-24
files:
  - src/index/nested_types.rs
  - src/index/java_types.rs
  - src/infra/index_code_model.rs
---

## 要做什么

Java 里 `new Dialog.Builder().setTitle("").` 补全时，`setTitle` 写的返回类型是 `Builder`，索引只按简单名找，于是把所有叫 `Builder` 的类的成员混在一起列出来（安卓 SDK 里有几十个 `Builder`）。`Listener`、`Entry` 这样的字段、参数、`import a.Dialog.Builder` 之后的变量也一样。IntelliJ 按 PSI 解析：在写这个名字的文件和类里找（外层类和它们的父类的嵌套类 → import → 同包）。

## 进度

### 2026-12-24

- 认领。
