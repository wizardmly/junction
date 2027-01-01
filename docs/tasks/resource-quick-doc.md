---
id: resource-quick-doc
title: 资源引用的 Quick Documentation 照 AS 显示各配置的值、颜色块和图片
features: [代码智能]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/resource-quick-doc
pr: 923
claimed: 2027-01-01
files: [src/domain/resource_doc.rs, src/usecase/resource_doc.rs, src/usecase/android_resources.rs, src/index/service.rs, vendor/gpui-base/src/text/node.rs, vendor/gpui-component/src/input/popovers/mod.rs]
---

## 要做什么

`R.string.x`、`@color/x` 这类资源引用悬停 / Ctrl+Q 现在只显示默认值和文件路径。Android Studio（`AndroidJavaDocRenderer`）显示各源集、各配置的值表格，颜色画色块，drawable 画出图片并写尺寸，引用链写成 `@color/a => #FF0000`。

## 进度

### 2027-01-01

- `domain::resource_doc` 排版（表格、色块、图片、引用链、values / 颜色状态列表解析），`usecase::resource_doc::ResourceDoc::render` 按资源表收集各声明；`index::service::resource_hover` 在后台线程算。drawable 的 `Lookup` 提成 `usecase::android_resources::with_lookup`，gutter 预览共用。
- 图片用带 `width` / `height` 的 `<img>`：markdown 图片和文字放一起会被缩到行高。悬停弹窗的表格改成按内容量列宽（`TextViewStyle::table` overflow-x scroll），vendor 里量列宽时把图片算进去。
- Linux Xvfb 实测 Jetchat：带 night 的颜色、矢量图、PNG、mipmap（adaptive + xxxhdpi）、主题样式。Windows / macOS 未测；框架资源（`android.R`）只有单元逻辑，没有装 SDK。
- 没做：按模块依赖过滤、plurals、attr。
