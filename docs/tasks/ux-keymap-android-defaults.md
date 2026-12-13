---
id: ux-keymap-android-defaults
title: 核对 Android Studio 自有动作和工具窗口默认按键
features: [Keymap 页]
status: claimed
owner: Codex / Jake
branch: task/ux-keymap-android-defaults
pr: 573
claimed: 2026-12-13
files: [src/domain/keymap.rs, src/ui/keymap.rs, src/ui/workspace/mod.rs, src/ui/workspace/panels.rs, src/ui/workspace/navigation.rs, src/ui/workspace/chrome.rs, src/ui/workspace/search.rs, src/ui/run_views.rs]
---

## 要做什么

从 AS 源码和实际 keymap 核对 Logcat、Device Manager、Apply Changes 等动作的默认按键，并核对 Log、Commit 等工具窗口内部动作是否列入 Keymap。覆盖平台和切换方案。

## 核对依据

以 Android Studio 2026.2.2 Patch 2 为准。开发者网页中的 Logcat 及 macOS Apply Changes 按键与该版本源码不同。

- [平台默认键位](https://android.googlesource.com/platform/tools/idea/+/studio-2026.2.2-patch02/platform/platform-resources/src/keymaps/)把 Alt+6 / ⌘6 交给 Problems。[移除 Logcat 重分配的提交](https://github.com/JetBrains/android/commit/1a32c9e30e055597500774e445b4a9f8eb889b9b)说明了原因。Logcat、Device Manager 没有默认按键。
- [Apply Changes 和 Code Swap](https://android.googlesource.com/platform/tools/adt/idea/+/studio-2026.2.2-patch02/execution/common/src/com/android/tools/idea/execution/common/applychanges/)按操作系统设键。两个动作在 macOS 上分别用 ⌃⌘E、⌃⇧⌘E，在 Windows 和 Linux 上用 Ctrl+F10、Ctrl+Alt+F10。
- [Gradle 同步](https://android.googlesource.com/platform/tools/adt/idea/+/studio-2026.2.2-patch02/project-system-gradle/resources/META-INF/project-system-gradle-plugin.xml)、[VCS](https://android.googlesource.com/platform/tools/idea/+/studio-2026.2.2-patch02/platform/vcs-impl/resources/META-INF/VcsActions.xml)和[推送](https://android.googlesource.com/platform/tools/idea/+/studio-2026.2.2-patch02/platform/dvcs-impl/resources/intellij.platform.vcs.dvcs.impl.xml)在插件里注册默认键。[Log](https://android.googlesource.com/platform/tools/idea/+/studio-2026.2.2-patch02/platform/vcs-log/impl/resources/intellij.platform.vcs.log.impl.xml)里 Go to Hash 沿用 Find，Show Diff 与 Commit 共用动作。

## 进度

- 2026-12-13：在 `BundledKeymaps::load` 补入插件默认键，各预设按父子关系继承。Junction 保留 Go to File 和 Optimize Imports 的现有键位，遇到同键时不自动占用 Gradle 同步键。原有 `workspace::` 动作的自定义按键、显式清空和缩写继续生效。
- 2026-12-13：Keymap 增加 Build、Build Variants 和 Version Control Systems 下的 Commit、Log 动作。两个窗口的 Show Diff 用 `binding_entries` 分别在原上下文重绑，共用一项设置。侧栏和切换器读取实际键位，Gradle 同步的工具提示和空状态也随设置变化。

- 2026-12-13：从 [ux-keymap-mouse-abbrev-quicklists](ux-keymap-mouse-abbrev-quicklists.md) 拆出，PR #563 完成动作缩写。
