---
id: xml-manifest-completion
title: AndroidManifest.xml 的属性名和取值补全
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/xml-manifest-completion
pr: 862
claimed: 2026-12-29
files: src/domain/manifest_xml.rs, src/ui/manifest_completion.rs, src/domain/xml_value_completion.rs, src/ui/completion.rs, docs/FEATURES.md
---

## 要做什么

布局 XML 有属性名补全，清单文件没有；清单属性的枚举和标志值（`windowSoftInputMode`、`screenOrientation`、`launchMode`）也补不出来，因为只读了 SDK 的 `attrs.xml`。Android Studio 按标签名找 `attrs_manifest.xml` 里的 `AndroidManifest…` styleable 补属性（`uses-permission` → `AndroidManifestUsesPermission`）。照着做。

## 进度

2026-12-29：完成。

- 规则在 `domain::manifest_xml`（styleable 名、子标签表、组件基类、SDK 名单解析），界面在 `ui::manifest_completion`；`completion::manifest_attrs` 读 `attrs_manifest.xml`，清单里的取值补全和属性文档都用它。
- 类名按 `subtypes_of` 从框架和常见 androidx 基类向下找，库没索引到时靠基类名单兜底。
- 坑：容器里没有 Android SDK（`dl.google.com` 被拦），实测用的是假 SDK（`local.properties` 的 `sdk.dir`），真 SDK 上需要看一眼。
- 剩下：标签补全带必填属性、meta-data 名、清单的检查和快速修复。
