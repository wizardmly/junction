---
id: java-nested-class-by-place
title: Java 同名的嵌套类（Builder、Listener、Entry）按写它的地方认准是哪一个
features: "代码补全；Go to Declaration"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-nested-class-by-place
pr: 749
claimed: 2026-12-24
files:
  - src/index/nested_types.rs
  - src/index/java_types.rs
  - src/index/nav.rs
  - src/index/parameter_types.rs
  - src/infra/index_code_model.rs
---

## 要做什么

Java 里 `new Dialog.Builder().setTitle("").` 补全时，`setTitle` 写的返回类型是 `Builder`，索引只按简单名找，于是把所有叫 `Builder` 的类的成员混在一起列出来（安卓 SDK 里有几十个 `Builder`）。`Listener`、`Entry` 这样的字段、参数、`import a.Dialog.Builder` 之后的变量也一样。IntelliJ 按 PSI 解析：在写这个名字的文件和类里找（外层类和它们的父类的嵌套类 → import → 同包）。

## 进度

### 2026-12-24

- 认领。
- 先量了启动和内存（bproj：nowinandroid 加一个 9822 行的文件；4 核、软件渲染）：窗口 0.2 到 0.4 秒，第二次打开约 1 秒就绪，第一次建索引约 6 秒（峰值 521 MB，之后 299 MB）；刚打开约 270 MB，每多开一个文件涨 1 到 5 MB，大文件约 50 MB，反复开关 12 次不再涨。Junction 自己最大的一块是外部库的索引，约 40 MB（21 个库）。没有明显问题，没改；要再省，可以把 `Symbol` 里重复的 `name` / `container` 字符串共用、`ExternalIndex::names` 里的路径换成编号，估计省三四成。
- 新模块 `src/index/nested_types.rs`：类型在索引里是字符串，嵌套类用路径区分（`Builder` → `Dialog.Builder`）。`outer(place, name)` 按 Java 的规则找：外层每个类自己的嵌套类、它继承来的，再往外一层；然后本文件的顶层类、单个 import、同包、`import a.Dialog.*`。`qualified` / `shortened` / `presentable` 改写一个类型里的所有类名。
- `java_types::Infer`：读到的每个类型（变量、转换、`new`、返回类型、参数、父类）都在写它的地方认准（`written_type` / `declared_type` / `parent`）；`this` 也带外层类。往外给要写进代码的类型时用 `written_at` 缩成那里能用的最短写法（Introduce Variable 写 `Dialog.Builder`，import `Dialog`，以前写 `Builder` 并 import `Dialog.Builder`）。
- 补全的 `members`：Java 的接收者直接用 `java_types::value_types`（`nav::member_receivers`），同名的顶层类按 import / 同包挑，不拿 Kotlin 标准库的 `List`、`Map` 当 Java 的。
- 顺手修的：`arr[0].`、`"a".`、`((Foo) bar()).` 以前一个成员也没有；`Dialog.Builder.` 以前列的是实例成员，现在列静态的；类型显示照 `PsiNameHelper.getPresentableText`，不带外层类。
- 对照（IntelliJ 源码 1498 个 Java 文件）：2784 处补全里 142 处变了，抽看的都是去掉别的类的成员或补上缺的；33031 个调用的 Go to Declaration 有 9 处变了，都更准；nowinandroid 549 处 Kotlin 补全没有变化；耗时没变（`x.` 中位 2.2 ms）。
- Linux Xvfb：两个文件都有 `Builder` / `Entry`，`new Dialog.Builder().setTitle("a").entries()[0].inDialog()` 逐步补全、Ctrl+B 都对。Windows 需真机验证。
- 剩下（没有另建任务）：Kotlin 代码里省略外层类的同名嵌套类还按原来的办法；父类是两个包里同名的顶层类时仍按简单名，两边的成员都列；`import static a.Dialog.Builder` 没认。
