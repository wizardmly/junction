---
id: kotlin-nested-class-by-place
title: Kotlin 同名的嵌套类（Builder、Listener、Entry）按写它的地方认准是哪一个
features: "代码补全；Go to Declaration"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-nested-class-by-place
pr:
claimed: 2026-12-24
files:
  - src/index/kotlin_types.rs
  - src/index/nested_types.rs
  - src/index/extensions.rs
---

## 要做什么

#749 修的是 Java 文件。Kotlin 文件里同样的情况更严重：`Dialog.Builder().` 就已经列出所有叫 `Builder` 的类的成员，`Dialog.Builder().setTitle("").`、`request.newBuilder().`、`import w.Dialog.Builder` 之后的 `b: Builder`、sealed 类里的 `Shown` 也一样。照 #749 的 `nested_types` 在写这个名字的地方认准。

## 进度

### 2026-12-24

- 认领。
