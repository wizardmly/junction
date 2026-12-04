---
id: perf-idle-redraw
title: 性能：空闲时不再每 2 秒整窗重画
features: "性能"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-idle-redraw
pr: 358
claimed: 2026-12-04
files:
  - src/ui/device_manager/mod.rs
---

## 要做什么

什么都不做时 Junction 仍占 3–7% CPU（软件渲染下）：设备列表每 2 秒扫描一次（标题栏的设备下拉框一直让它跟着 adb），`DeviceManager::apply_scan` 每次都 `cx.notify()`，Profiler、App Inspection、Layout Inspector 等观察它的视图跟着通知，整个窗口重画。改成扫描结果有变化才通知。

## 进度

- 2026-12-04：gdb 在 `App::notify` / `Window::refresh` 上下断点记 25 秒，发现除了每帧绘制里的调用，唯一的来源是 `DeviceManager` 的扫描循环（每 2 秒一次，连带 ProfilerView、AppInspectionView、LayoutInspector 的 observer）。`apply_scan` 现在比较 SDK / adb / emulator 路径、adb 错误、`loaded`、设备列表、进行中的启动 / 停止、选中项和详情面板，有变化才 `notify`。Signal-Android 里空闲 CPU 约 3.5% → 0.7%（Linux 容器，llvmpipe 软件渲染；真机 GPU 下绝对值更小，但每 2 秒重画一次的唤醒同样省掉了）。编辑器有焦点时光标闪烁照常重画。
