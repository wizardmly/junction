---
id: xml-manifest-completion
title: AndroidManifest.xml 的属性名和取值补全
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/xml-manifest-completion
pr:
claimed: 2026-12-29
files: src/domain/xml_value_completion.rs, src/ui/completion.rs, docs/FEATURES.md
---

## 要做什么

布局 XML 有属性名补全，清单文件没有；清单属性的枚举和标志值（`windowSoftInputMode`、`screenOrientation`、`launchMode`）也补不出来，因为只读了 SDK 的 `attrs.xml`。Android Studio 按标签名找 `attrs_manifest.xml` 里的 `AndroidManifest…` styleable 补属性（`uses-permission` → `AndroidManifestUsesPermission`）。照着做。

## 进度
