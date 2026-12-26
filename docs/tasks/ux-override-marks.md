---
id: ux-override-marks
title: 常量和私有成员被误标“覆盖父类”图标
features: 第 11 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-override-marks
pr:
claimed: 2026-12-26
files: src/index/hierarchy.rs
---

## 要做什么

子类伴生对象里的 `TAG`、与父类私有字段同名的成员，都显示覆盖图标，Ctrl+U 也会跳过去。IntelliJ 里它们不算覆盖。

## 进度
