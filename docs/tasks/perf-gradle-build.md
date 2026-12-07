---
id: perf-gradle-build
title: 性能：大项目 Gradle 构建按 Android Studio 的方式跑（不再多开守护进程、Run 只构建目标设备需要的）
features: "第 16 节、第 19 节"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-gradle-build
pr:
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
