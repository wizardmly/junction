---
id: nav-import-types
title: 跳转定义认准 import 和限定名
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-import-types
pr: 848
claimed: 2026-12-28
files: [src/index/nav.rs, src/index/overloads.rs, src/index/kotlin_types.rs, src/index/store.rs]
---

## 要做什么

在 nowinandroid / compose-samples 上逐个名字试 Go to Declaration 看到的：

- 文件 import 了库里的类（`androidx.media3.common.Player`）时，仍跳到项目里同名的声明；
- `Call.Factory` 这样限定的类型，列出别的类的 `Factory`；
- 有明确 import（`…NewsFeedUiState.Success`）时仍把别的同名类一起列出来。

## 进度

2026-12-28：完成。
- `overloads::imported_from_elsewhere` 现在也管别的文件里的嵌套类 / object（按 `包.外层类` 比 import）；`overloads::of_missing_library`：`Foo.bar` 的 `Foo` 是从本机没有的库 import 的时，只剩扩展。
- `store::insert_by_path`：同名符号的倒排按路径插入，和 `rebuild_maps` 一个顺序（以前首次索引和保存后的顺序是随机的，同名声明取第一个时结果不稳定）。
- `nav::receiver_type` 读成员类型时，同名类优先取本文件包 / import 的（`kotlin_types::in_packages`）；`declared_type` 认 `name: Outer.Inner`。

剩下：`Message(…)` 在同名函数和数据类之间没按参数挑；本机没有库源码时接收者类型未知的成员名仍会列出项目里的同名成员。
