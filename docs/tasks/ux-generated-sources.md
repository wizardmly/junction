---
id: ux-generated-sources
title: "构建生成的代码能跳转（BuildConfig、proto / Wire、SafeArgs、Dagger / Hilt、Room 等）"
features: ["External Libraries：依赖库与 SDK 源码进入索引"]
status: claimed
owner: "Claude Sonnet 5.6 / Megan"
branch: task/ux-generated-sources
pr:
claimed: 2026-12-26
files: [src/index/generated_sources.rs, src/index/libraries.rs, src/index/mod.rs, src/ui/project_view.rs, docs/FEATURES.md]
---

# 构建生成的代码能跳转

## 问题

`build/` 一般在 .gitignore 里，索引不收，所以构建过的工程里 `BuildConfig.APPLICATION_ID`、
Wire / protobuf 生成的类、`FooFragmentDirections`、`DaggerAppComponent` 等按 Ctrl+B 没反应。
Android Studio 把各模块 `build/generated/` 里的源码目录当源码根。

## 做法

把各 Gradle 模块 `build/generated/` 里的 .java / .kt 当只读的“库”文件进索引（不参与重命名，
Find Usages 只搜项目文件）。多个变体生成的同一个类只留一份。

## 进度
