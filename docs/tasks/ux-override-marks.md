---
id: ux-override-marks
title: 常量和私有成员被误标“覆盖父类”图标
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-override-marks
pr: 791
claimed: 2026-12-26
files: src/index/hierarchy.rs
---

## 要做什么

子类伴生对象里的 `TAG`、与父类私有字段同名的成员，都显示覆盖图标，Ctrl+U 也会跳过去。IntelliJ 里它们不算覆盖。

## 进度

- 2026-12-26：做完。`hierarchy::Scopes::overridable` 在向上、向下两个方向都过滤；伴生对象按大括号判断（`in_plain_companion`，不要对每个候选文件做语法解析，抽查耗时会从 7 秒涨到 30 秒）。Signal-Android 抽查 2939 个向上图标：`TAG` 0 个，父类侧都有对应的向下图标。
