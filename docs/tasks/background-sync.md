---
id: background-sync
title: 窗口一直在前台时，别的程序改的文件也会自己刷新
features: System Settings › Sync external changes；重构（原地改名）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/background-sync
pr: 772
claimed: 2026-12-26
files: src/infra/disk_state.rs、src/ui/workspace/background_sync.rs、src/settings.rs、src/ui/settings_dialog.rs、src/ui/file_editor/rename_in_place.rs、src/domain/debugger.rs
---

## 要做什么

外部程序（比如在别的窗口里跑的 AI agent、脚本、git）改了文件，Junction 要等窗口重新激活才刷新；窗口放在副屏上看着，或者一直在前台时，内容一直是旧的。IntelliJ 有 “Sync external changes: Periodically when the IDE is inactive”，默认开：15 秒没有操作就在后台检查，之后每 15 秒一次。

顺带：原地改名开始时 IntelliJ 把光标留在原来的位置（名字全选），我们挪到了名字末尾，于是按 End 直接到行尾，接着打字会改坏那一行。

## 进度

### 2026-12-26

- 认领。
- `infra::disk_state::fingerprint`：把项目文件的修改时间和大小、所在文件夹的修改时间、git 目录里的 HEAD / index / MERGE_HEAD / refs 等揉成一个数，不读内容。nowinandroid 715 个文件约 2 毫秒（第一次 40 毫秒）。
- `Workspace::sync_when_idle`（src/ui/workspace/background_sync.rs）：每 5 秒看一眼有没有操作，15 秒没有按键和鼠标移动就在后台算一次，和上次不同才 `RepoModel::reload`（和切回窗口时走同一条路，改过没保存的编辑器不动）。间隔 15 秒，或上次用时的 100 倍，取大的。
- 设置 `sync_in_background`（默认开），System Settings › Sync external changes 下的第二个勾选框，文字照 IdeBundle。
- `rename_in_place` 用 `set_selected_range_with_caret` 把光标留在原位；End / Home 的处理本来就有，只是光标已经在末尾所以直接到了行尾。
- 实测时发现：文件写成 `package demo; class Agent {}` 一行时，Go to Class 里包名显示成 `demo;classAgent{}`。取 `package` 行的几处（`package_of`、`package_in`、`package_line`、navigation.rs）都改成只到第一个分号。
- Xvfb 实测：窗口不动，外面追加一行、新建 Agent.java、切分支，约 15 秒后编辑器、工具栏分支名、Go to Class 都更新。空闲 45 秒 CPU：开 610、关 627（1/100 秒，软件渲染，差别在误差内）。
- 原地改名按 Escape 后再 Ctrl+Z 会回到改过的名字，和 IntelliJ 一样（`revertState` 本身是一条可撤销的命令），没改。
- 剩下：选中编辑器标签时单独同步那个文件；Windows 需真机验证。
