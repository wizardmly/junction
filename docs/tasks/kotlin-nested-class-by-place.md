---
id: kotlin-nested-class-by-place
title: Kotlin 同名的嵌套类（Builder、Listener、Entry）按写它的地方认准是哪一个
features: "代码补全；Go to Declaration"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-nested-class-by-place
pr: 750
claimed: 2026-12-24
files:
  - src/index/kotlin_types.rs
  - src/index/nested_types.rs
  - src/index/extensions.rs
  - src/index/super_types.rs
  - src/infra/index_code_model.rs
---

## 要做什么

#749 修的是 Java 文件。Kotlin 文件里同样的情况更严重：`Dialog.Builder().` 就已经列出所有叫 `Builder` 的类的成员，`Dialog.Builder().setTitle("").`、`request.newBuilder().`、`import w.Dialog.Builder` 之后的 `b: Builder`、sealed 类里的 `Shown` 也一样。照 #749 的 `nested_types` 在写这个名字的地方认准。

## 进度

### 2026-12-24

- 认领。
- `nested_types`：`Place` 的文件改成 `File::Indexed(路径)` / `File::Typed(文本)`，索引里的文件的 package / import 按版本缓存；新加 `above_class`（一个类的声明头里写的父类是哪一个，防止互相嵌套时死循环）、`declared_type`（某个文件某个类里写的类型）、`declared`（一个名字能指的类，没带外层类就先认顶层的）、`path_of`、`well_known`（`Dialog.Entry` 不当成 `Map.Entry`）。
- 父类：`super_types::of` / `classes` 给出认准的父类，`nav::with_supers`、`special::super_chain`、`extensions::above` 都走它；`AlertDialog.Builder : Dialog.Builder` 这样同名的父类以前会被当成重复去掉。Java 的 `java_types::above` 也改用它，自己那份删了。
- `kotlin_types::Infer`：声明、`as` / `is`、构造、类型实参、lambda 参数、`for` 变量写的类型用 `scoped` 认准；函数签名读出来就换成认准的（`Signature::placed`）；`class_ending` 给出 `a.b.Dialog.Builder` 是哪个类；给要写进代码的类型时用 `written_at` 缩短。隐式接收者里的类也带外层类。
- 补全的成员类型显示带外层类（`seen`），照 Kotlin 插件的 `KaRenderer.withShortNames`；没找到带嵌套类的测试数据，这一点是按渲染器推断的，没有逐项对过真机。`data_class::of` 的参数类型也认准，解构用它，不再取第一个同名的数据类。
- 对照：nowinandroid 549 处 Kotlin 补全变了 6 处（`Modifier.` 不再列 `java.lang.module` 里嵌套 `Modifier` 的 5 个常量，等等），10143 个调用的 Go to Declaration 变了 5 处；1498 个 Java 文件 2784 处补全变了 7 处，33031 个调用变了 3 处；逐个看过都更准。耗时和 master 交替各跑两遍：`x.` 中位 2.9 / 3.0 ms 对 3.0 / 3.2 ms，其他 11.2 / 12.3 ms 对 11.2 / 11.5 ms。
- Linux Xvfb：`Dialog`（Java）和 `Request`（Kotlin）都有 `Builder` / `Entry`，链式调用、`setListener { it. }`、`val b = …` 之后的 `b.`、Ctrl+B 都对。Windows 需真机验证。
- 剩下（没有另建任务）：扩展函数体里的 `= this` 推不出类型；`import w.Request.Entry as E` 的别名没认；两个包里同名的顶层类作父类时仍按简单名。
