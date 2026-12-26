---
id: background-sync
title: 窗口一直在前台时，别的程序改的文件也会自己刷新
features: System Settings › Sync external changes；重构（原地改名）
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/background-sync
pr:
claimed: 2026-12-26
files: src/infra/disk_state.rs、src/ui/workspace/background_sync.rs、src/settings.rs、src/ui/settings_dialog.rs、src/ui/file_editor/rename_in_place.rs
---

## 要做什么

外部程序（比如在别的窗口里跑的 AI agent、脚本、git）改了文件，Junction 要等窗口重新激活才刷新；窗口放在副屏上看着，或者一直在前台时，内容一直是旧的。IntelliJ 有 “Sync external changes: Periodically when the IDE is inactive”，默认开：15 秒没有操作就在后台检查，之后每 15 秒一次。

顺带：原地改名开始时 IntelliJ 把光标留在原来的位置（名字全选），我们挪到了名字末尾，于是按 End 直接到行尾，接着打字会改坏那一行。

## 进度

### 2026-12-26

- 认领。
