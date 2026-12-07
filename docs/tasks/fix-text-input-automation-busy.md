---
id: fix-text-input-automation-busy
title: 修复：设备上别的 UI 自动化占着连接时，Direct Text Input 起不来又没法处理
features: 第 1 节 Running Devices 工具窗口
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: claude/project-thread-g5ukgp
pr: 392
claimed: 2026-12-06
files:
  - src/android/text_input.rs
  - src/android/mirror.rs
  - src/ui/running_devices/view.rs
  - src/ui/running_devices/mod.rs
---

## 要做什么

镜像 Pixel 9a（API 37）模拟器时弹出 “Direct text input could not start … Another UI automation holds the device's accessibility connection: com.android.cli.interact.instrumentation. Stop it to type here.”。Android 上同时只能有一个 UiAutomation 连接，我们的写字小程序（assets/text-input）连不上。占用方 `com.android.cli.interact.instrumentation` 不是 junction 启动的：junction 只会启动自己的 `junction-input`（启动前已经 pkill 旧的），这个包是 Google Android CLI（`android` 命令，给 AI agent 用的 `android input …` / Journeys）在设备上留着的 instrumentation 服务。原来的通知只叫用户“去停掉它”，没有办法一键处理，而且通知上的 Show Details 打开的是 Git 控制台，和这件事无关。

Android Studio 的 Running Devices 用自己的 screen-sharing-agent 注入按键，不占 UiAutomation，所以没有这个冲突；我们的小程序需要 UiAutomation 才能直接写中文，占用时只能让用户选择。照 IntelliJ 编辑器通知条（EditorNotificationPanel）的做法，在设备画面上方显示一条提示和动作。

## 进度

- 2026-12-06：
  - `text_input::StartError`（`message` + `automations`）：`TextInput::start` 失败时带上占用连接的 UI 自动化列表（`automation_holders` 从 `ps -A -o ARGS` 里认 `am instrument` 的包和 uiautomator）。
  - `text_input::stop_automations`：对每个 instrumentation 包 `am force-stop <包>` 并 pkill 它的 `am instrument` 进程，uiautomator 直接 pkill；然后最多等约 5 秒直到 `ps` 里不再有它们。命令由 `stop_script` 拼出，只接受包名字符（测试 `stops_automations`）。
  - `mirror::Session::take_over_automation` → `Input::TakeOver` → `Typer::take_over`：在后台停掉占用方再启动小程序，结果照常走 `Event::Helper`。
  - Running Devices：被占用时不再弹通知，而是在设备工具栏下面显示一条提示（`MirrorView::render_automation_busy`）：“Direct text input can't start: <占用方> holds the device's UI automation connection…”，右边 “Stop and Retry”（强停占用方并重试，仍被占用会再显示）和 “Dismiss”。其他启动失败仍弹原来的通知。
  - 不会自动去停占用方：它可能是用户正在跑的 UI 测试或 agent 会话，必须用户点一下。
  - Linux 编译和单元测试通过；没有在真机 / 模拟器上点过 Stop and Retry，需要在 Windows + 模拟器上验证（Android CLI 的服务被强停后，下次 `android input …` 会自己再拉起来，那时又会占住连接）。
