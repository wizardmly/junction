---
id: fix-guess-plugin-modules
title: 没同步时 build-logic 的 convention 模块被当成 app
features: [标题栏运行配置下拉]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-guess-plugin-modules
pr: 395
claimed: 2026-12-06
files: [src/infra/gradle_sync.rs]
---

## 要做什么

打开 nowinandroid 后、Gradle 同步之前，标题栏运行配置下拉里多出一个 “convention”。它是 build-logic 里的 convention plugin 构建，构建文件里写着 `libs.plugins.nowinandroid.android.application…` 这些它注册的插件 id，`guess_modules` 看到 “android.application” 就把它当成了 application 模块。AS 不会给它建运行配置。

## 进度

- 2026-12-06：`gradle_sync::is_plugin_build`：构建文件用了 `kotlin-dsl` 或 `java-gradle-plugin`，或者有 `gradlePlugin { }` 块，就当 JVM 模块，不再看里面的插件 id。测试 `a_convention_plugin_build_is_no_app`。同步过 Gradle 后用的是 Gradle 报的真实插件，本来就没问题。
