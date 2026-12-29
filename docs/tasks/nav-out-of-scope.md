---
id: nav-out-of-scope
title: 裸名字不跳到够不着的成员
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-out-of-scope
pr: 851
claimed: 2026-12-29
files: [src/index/nav.rs, src/index/overloads.rs]
---

## 要做什么

不带 `x.` 的名字跳到了别处某个类里够不着的成员：别的文件里 `private` 的成员，或文件按名 import 了库里的同名声明（`Text`、`key`、`alpha`）却跳到项目里某个类的成员。在 nowinandroid / compose-samples 上量出来并修掉。

## 进度

2026-12-29：完成。
- `nav::definitions`：不带 `x.` 的名字不再认别的文件里 `private` 的声明（`overloads::private_in_its_file`，含 `private` 类的成员）；文件按名 import 了这个名字时，不在当前位置作用域里（`implicit_receivers::classes`）的别处类成员不再算（`overloads::in_scope`）。
- 语料上 161 处跳错变为不跳（库里的 `Text(`、`device`、`dependencies {}`、`project()`、别的测试类的 `getString` 等），其余结果不变；查找引用和跳转对照仍一致。

剩下：没 import 也没 `private` 的同名成员还可能认错（LazyColumn 里的 `item {}` 到某个类的 `val item`），要靠库源码或按可调用性判断。
