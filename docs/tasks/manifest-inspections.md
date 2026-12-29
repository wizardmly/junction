---
id: manifest-inspections
title: AndroidManifest.xml 的检查和快速修复
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/manifest-inspections
pr:
claimed: 2026-12-29
files: src/domain/manifest_inspections.rs, src/ui/file_editor/problems.rs, docs/FEATURES.md
---

## 要做什么

清单文件现在没有任何检查。先补三个最常见的：带 `intent-filter` 的组件没写 `android:exported`（快速修复加上 `true` / `false`）、解析不到的相对类名（`.Foo`）、SDK 里没有的 `android:` 属性（快速修复删掉）。

## 进度
