---
id: ux-xml-class-refs
title: 清单、布局里的类名能跳转，Find Usages 和重命名带上它们
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-class-refs
pr: 796
claimed: 2026-12-26
files: src/domain/xml_classes.rs, src/index/xml_refs.rs, src/index/service.rs
---

## 要做什么

`AndroidManifest.xml`、布局、菜单、导航图里写的类名：现在 Ctrl+B 没反应，类的 Find Usages 不列出它们，重命名类也不改（应用会因此启动失败）。照 Android Studio 补上。

## 进度

- 2026-12-26：做完。`domain::xml_classes`（XML 里哪些位置是类名）+ `index::xml_refs`（解析到声明、反查用处）；`service.rs` 在 `go_to`、`usages`、`rename_target` 三处接入。剩下：`Outer$Inner` 里改外层类名（`apply_all` 把 `$` 当单词字符）、Move / 改包名时改 XML、`android:onClick` 和 data binding 表达式。
