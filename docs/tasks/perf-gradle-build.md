---
id: perf-gradle-build
title: 性能：大项目 Gradle 构建按 Android Studio 的方式跑（不再多开守护进程、Run 只构建目标设备需要的）
features: "第 16 节、第 19 节"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-gradle-build
pr: 400
claimed: 2026-12-07
files:
  - src/infra/gradle.rs
  - src/usecase/run_app.rs
  - src/ui/run_service.rs
  - src/domain/run.rs
---

## 要做什么

维护者反馈：大项目用 Junction 编译仍比 Android Studio 慢很多。查清相对 AS 慢在哪里并改进。

## 进度

- 2026-12-07：对照 AS 源码（JetBrains/android 的 `GradleTasksExecutorImpl`、`CommandLineArgs`、`MakeBeforeRunTaskProvider`、`AndroidDeviceSpecUtil`）查出 Junction 比 AS 慢的几处并改掉：
  - **并发调用多开守护进程**（大项目上影响最大）：Run / Debug 先 Save All，保存的 Kotlin / Java 文件触发保存后编译，和 Run 的构建几乎同时调 gradlew；两个模块同时保存也会并发编译。Gradle 守护进程一次只跑一个构建，忙时客户端另起一个，新守护进程冷启动、重新配置所有项目、JIT 冷，内存翻倍，两个构建还在同样的任务输出上互相等。现在 `infra::gradle::BuildTurn` 让同一 build root 一次只跑一个 Gradle 调用：`gradle::stream`（Make、Run、Sync、测试、Lint、Gradle 配置都走它）和 `GradleBuild::compile`（保存后编译）先等前一个结束；等待时输出一行 “Waiting for the Gradle build already running in this project to finish...”，Stop 能取消等待。保存后编译排在 Run 后面时，任务大多已是 up-to-date，很快结束。
  - **守护进程 15 分钟就退出**：原来 `-Dorg.gradle.daemon.idletimeout=900000` 为省内存，代价是闲 15 分钟后的构建冷启动。去掉，交给 Gradle 默认（3 小时）或项目的 `gradle.properties`，同 AS。
  - **没带 AS 的 injected 属性**：`gradle()` 每次都加 `-Pandroid.injected.invoked.from.ide=true`；Run 的 Gradle-aware Make 加 `domain::run::device_properties` 算出的 `android.injected.build.api`（目标设备 API 都相同时）/ `build.codename`（预览版）/ `build.abi`（只有一台设备时，`ro.product.cpu.abilist` 顺序）。设备信息在模拟器启动完后从 `DeviceManager` 重新读（`DeviceSpec::from_props`，没 getprop 时用 AVD 的 API / ABI）。
- 没做 / 剩下：AS 走 Tooling API 常驻连接，Junction 每次起一个 gradlew 客户端 JVM（约 1 秒，要改需 JVM 端常驻进程）；`android.injected.enableStableIds`（只为 Apply Changes）；没在真实大项目上计时（容器里没有 Android SDK），需要维护者在 macOS 上实测对比。
