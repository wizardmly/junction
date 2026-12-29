---
id: manifest-inspections
title: AndroidManifest.xml 的检查和快速修复
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/manifest-inspections
pr: 863
claimed: 2026-12-29
files: src/domain/manifest_inspections.rs, src/ui/file_editor/problems.rs, src/index/xml_refs.rs, docs/FEATURES.md
---

## 要做什么

清单文件现在没有任何检查。先补三个最常见的：带 `intent-filter` 的组件没写 `android:exported`（快速修复加上 `true` / `false`）、解析不到的相对类名（`.Foo`）、SDK 里没有的 `android:` 属性（快速修复删掉）。

## 进度

2026-12-29：完成。

- 检查在 `domain::manifest_inspections::check`，沿用 `layout_inspections` 的 `Finding` / `QuickFix`；接线在 `file_editor/problems.rs` 的 `manifest_check`。
- 类名用 `xml_refs::resolves` 查索引；索引没建完（`CodeIndex::settled` 为假）时不报，索引变化后重新检查。
- 只查相对类名（`.Foo`），带包名的可能来自没索引到的库。
- 用 nowinandroid 和 compose-samples 的 41 个清单跑过，没有误报。
- 剩下：创建类的快速修复、权限检查、`tools:ignore`。
