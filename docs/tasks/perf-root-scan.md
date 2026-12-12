---
id: perf-root-scan
title: 项目首次刷新、目录映射和索引共用单次根扫描结果
features: 第 9 节
status: claimed
owner: Codex / Jake
branch: task/perf-root-scan
pr:
claimed: 2026-12-13
files: [src/git/roots.rs, src/index/store.rs, src/infra/excluded_store.rs, src/model.rs, src/ui/mappings_dialog.rs]
---

## 要做什么

每次操作只定位一次映射文件并至多遍历一次嵌套目录。首次刷新区分自动检测、忽略和失效提示，保留后续刷新复用根列表的行为。设置页与索引仍需列出被忽略的嵌套根，索引沿用同一映射位置读取排除目录。验证顺序、关闭自动检测时保留已有根、非仓库文件夹与索引结果，记录 Windows 前后耗时。

## 进度
