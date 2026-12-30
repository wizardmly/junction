---
id: rename-resource-conflicts
title: 改资源名撞到已有资源时提示
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-resource-conflicts
pr:
claimed: 2026-12-30
files: [src/index/service.rs, src/ui/workspace/files.rs]
---

## 要做什么

把资源改成已有的名字（`R.string.a` → `b`）现在会直接写出两个同名声明。像代码改名一样先弹 “Problems Detected”。

## 进度
