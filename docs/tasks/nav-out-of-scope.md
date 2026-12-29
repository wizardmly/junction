---
id: nav-out-of-scope
title: 裸名字不跳到够不着的成员
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-out-of-scope
pr:
claimed: 2026-12-29
files: [src/index/nav.rs, src/index/overloads.rs]
---

## 要做什么

不带 `x.` 的名字跳到了别处某个类里够不着的成员：别的文件里 `private` 的成员，或文件按名 import 了库里的同名声明（`Text`、`key`、`alpha`）却跳到项目里某个类的成员。在 nowinandroid / compose-samples 上量出来并修掉。

## 进度
