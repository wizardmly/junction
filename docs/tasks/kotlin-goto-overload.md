---
id: kotlin-goto-overload
title: Ctrl+B 直接跳到调用的那个重载
features: [代码导航]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-goto-overload
pr: 733
claimed: 2026-12-23
files: [src/index/overloads.rs, src/index/nav.rs, src/index/kotlin_types.rs, src/index/quick_doc.rs, src/index/libraries.rs, src/index/store.rs]
---

## 要做什么

- `topics.partition { }` 上按 Ctrl+B（或 Ctrl+点击、快速文档）列出标准库里 12 个 `partition` 让人选；IntelliJ 按编译器的重载决议直接到 `Iterable<T>.partition`。
- 照 Kotlin 的规则缩小：扩展函数要适用于接收者；成员先于扩展；按 import 的层级（逐个 import、同包、`.*`、默认 import）；参数个数、命名参数、默认值、尾随 lambda；参数类型；还剩几个时取接收者和参数最具体的。
- Java 的重载按参数个数和看得出来的类型选。
- 看不出来的时候照旧列出来让人选，不乱猜。

## 进度

### 2026-12-23

- 认领。
- 新文件 `src/index/overloads.rs`：`choose(Use, Found)` 在 `nav::definitions` 里、按接收者分层之前缩小候选，返回留下的下标和 `visible`（全是接收者的成员或文件看得见的声明，这时不再按库文件路径猜）。顺序：接收者适用（`extensions::applying`）→ 调用还是读值 → 别的文件的 `private` 去掉 → 参数放得下（`Call::fit`）→ 成员先于扩展 → import 层级（`Scope::level`）→ `expect` / `actual` 留 `actual`（默认值从 `expect` 抄过来）→ 最近的接收者 → 参数类型代价最小。每一步都“一个都不满足就不筛”，所以看不出来时照旧弹列表。
- 接收者类型不知道时不比代价，成员也都留着；带尾随 lambda 的 `x.apply { }` 直接到 `T.apply`。
- 逐个 import 的名字只能是那个包里的：`import androidx.compose.ui.res.stringResource` 而这台机器上没有这个库时，不再跳到工程里另一个包的 `stringResource`，提示找不到（`imported_from_elsewhere`）。
- 顺带修的：
  - **类型推断每次运行结果不一样**：`kotlin_types::callee` 按哈希表的顺序看前 12 个同名函数，`toSet()` 这种每种数组都有一个的，常常看不到 `Iterable` 的那个，类型就推不出来，补全也受影响。现在按接收者从近到远看，不适用的不占名额；库和工程的名字表都按路径排序。
  - 返回类型不同的重载（`max(Float, Float)` 和 `max(UInt, UInt)`）按实参类型挑（`callee` 里的 `cost`），挑不出来就当类型未知，不再拿第一个；`Iterable<Long>.sum()` 不当成 `List<Int>` 的。
  - `arguments()` 遇到实参前有注释时认不出命名参数。
  - 快速文档和 sticky lines 把上一行自带注解的另一个声明当成注解行（反编译的 stub 里很多）：`quick_doc::is_annotation`。
- 实测（Linux）：nowinandroid 的 .kt 里 10143 个调用和成员名，库是带源码的标准库和协程库。原来有多个候选的 1740 处，现在 976 处只剩一个；原来唯一的结果里有 132 处换成了别的声明，每个名字看了一处，除 `InMemoryDataStore` 的 `transform`（函数参数，实际先走局部变量）外都是改对的。另有 76 处变成“找不到”：名字逐个 import 自没装的库，原来会跳错。单次最慢 0.11 秒。只有二进制 jar 时结果接近。
- 界面上（Linux，只有二进制 jar）：`topics.partition { }`、`listOf(1, 2)`、`.joinToString()` 按 Ctrl+B 都直接到对的那一行，Ctrl+Q 也是。

剩下的（没做）：

- 靠 lambda 的返回类型区分的重载（`flatMap` 的 `Iterable` / `Sequence`、`replaceFirstChar`）仍列出来。
- Kotlin 的次构造函数不在索引里，`Point(1)` 到类名。
- 隐式接收者推不出来的（`flow { emit(x) }`、`buildString { append(x) }`）仍列出来。
- Find Usages / Rename 还不区分同名的顶层重载。
