---
id: nav-import-types
title: 跳转定义认准 import 和限定名
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-import-types
pr:
claimed: 2026-12-28
files: [src/index/nav.rs]
---

## 要做什么

在 nowinandroid / compose-samples 上逐个名字试 Go to Declaration 看到的：

- 文件 import 了库里的类（`androidx.media3.common.Player`）时，仍跳到项目里同名的声明；
- `Call.Factory` 这样限定的类型，列出别的类的 `Factory`；
- 有明确 import（`…NewsFeedUiState.Success`）时仍把别的同名类一起列出来。

## 进度
