---
id: resource-quick-doc
title: 资源引用的 Quick Documentation 照 AS 显示各配置的值、颜色块和图片
features: [代码智能]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/resource-quick-doc
pr:
claimed: 2027-01-01
files: [src/domain/resource_doc.rs, src/usecase/resource_doc.rs, src/index/service.rs]
---

## 要做什么

`R.string.x`、`@color/x` 这类资源引用悬停 / Ctrl+Q 现在只显示默认值和文件路径。Android Studio（`AndroidJavaDocRenderer`）显示各源集、各配置的值表格，颜色画色块，drawable 画出图片并写尺寸，引用链写成 `@color/a => #FF0000`。

## 进度
