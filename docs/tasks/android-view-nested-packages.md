---
id: android-view-nested-packages
title: Android 视图里子包嵌在父包下面
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/android-view-nested-packages
pr: 914
claimed: 2026-12-31
files: [src/domain/android_view.rs, src/ui/project_view.rs]
---

## 要做什么

Android 视图的 kotlin+java 下每个包都平铺成一行全名。Android Studio（Compact Middle Packages 默认开）是嵌套的：`com.example.app` 下面是 `ui.theme`，只有没有文件又只含一个子包的中间包才并进子包的名字。

## 进度

### 2026-12-31

- `domain::android_view`：按源集组（main 合并、androidTest、test）建包树（`PackageTree`），`package_node` 生成节点；没有文件且只有一个子包的中间包并进子包名。节点的 key 仍是完整包名。
- `ViewNode::dirs`：包节点对应的目录（main 在前），右键菜单、New、Delete、Rename 用它（`ProjectView::real_items`）。
- Android 插件源码的主机在本环境不可访问，嵌套规则按 Android Studio 的默认表现实现（IntelliJ 的 Compact Middle Packages）。
- Linux Xvfb 实测：Jetchat 展开、Select Opened File、方向键、子包 Rename Package 对话框。Windows / macOS 未测。

