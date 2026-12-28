---
id: nav-local-names
title: 命名参数和软关键字局部变量的跳转、重命名
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-local-names
pr: 847
claimed: 2026-12-28
files: [src/index/special.rs, src/index/locals.rs, src/index/nav.rs, src/index/symbols.rs, src/index/kotlin_types.rs]
---

## 要做什么

在 nowinandroid / compose-samples 上逐个名字试 Go to Declaration 发现的问题：

- `f(x = 1)` 的 `x` 只能指 f 的参数：现在库函数的命名参数会跳出一堆同名属性，重命名 / 查找引用同名构造参数时还会把它们和别的类的命名参数一起改掉；
- 叫 `data`、`value`、`open` 这类软关键字的局部变量 / 参数认不出来；
- `x::member` 里的 `x` 认不出来；
- 几个模块有同名函数时，lambda 参数的类型是随机挑的。

## 进度

2026-12-28：完成。
- `special::named_argument`：命名参数只指被调函数的参数；被调函数看不见（没索引到的库）时什么都不指，`nav::definitions_until` 和 `SameSymbol::other_at` 用它。
- `symbols::NodeAt::node_at`：tree-sitter 里软关键字作名字时叶子节点是关键字 token，要取外面的 `simple_identifier`；`src/index` 里都换成它。以后按字节找节点用它，不要直接用 `descendant_for_byte_range`。
- `locals::is_reference_receiver`：`x::member` 的 `x` 在语法树里是 `type_identifier`。
- `kotlin_types::packages_of`：lambda 参数类型推断时，同名函数优先取本文件 import 或同包的，再按路径排（索引里同名符号的顺序每次启动不一样）。

剩下（同一次排查看到的，没改）：import 了库里的类（`import androidx.media3.common.Player`）时仍会跳到项目里同名的；`Call.Factory` 这样限定的类型会列别的类的 `Factory`；`assertIs<Success>` 有明确 import 时仍列两个；`Message(…)` 在同名的函数和数据类之间没按参数挑。
