---
id: rename-resource-conflicts
title: 改资源名撞到已有资源时提示
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-resource-conflicts
pr: 875
claimed: 2026-12-30
files: [src/index/service.rs, src/ui/workspace/files.rs]
---

## 要做什么

把资源改成已有的名字（`R.string.a` → `b`）现在会直接写出两个同名声明。像代码改名一样先弹 “Problems Detected”。

## 进度

- 2026-12-30：做完。`CodeIndex::resource_conflicts`（资源表里项目内的声明）+ `resource_rename::conflicts`（id 只在声明旧 id 的布局里算撞名），`workspace/files.rs` 的 `rename_apply` 一起弹 “Problems Detected”。Jetchat 实测 `author_me` → `now`。
