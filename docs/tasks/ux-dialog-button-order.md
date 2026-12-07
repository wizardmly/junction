---
id: ux-dialog-button-order
title: 自己拼页脚的对话框按 IntelliJ 排按钮（Windows / Linux 上 OK 在 Cancel 前）
features: [对话框底部按钮按 IntelliJ 的样子]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-dialog-button-order
pr: 397
claimed: 2026-12-07
files: [src/ui/dialogs/mod.rs, src/ui/dialogs/push.rs, src/ui/dialogs/push_multi.rs, src/ui/rename_dialog.rs, src/ui/log_view/go_to.rs, src/ui/running_devices/capture.rs, src/ui/breakpoints_dialog.rs, src/ui/wifi_pairing.rs, src/ui/sdk_manager.rs, src/ui/clone_dialog.rs, src/ui/evaluate_dialog.rs, src/ui/commit_view.rs, src/ui/rebase_dialog.rs]
---

## 要做什么

ux-dialog-buttons 只改了 `dialogs::footer`、`dialogs::choose` 和 Settings。下面这些对话框自己拼 `DialogFooter`，在 Windows / Linux 上还是 Cancel 在前，要按 `dialogs::CANCEL_LAST` 调顺序：主按钮在左，Cancel 在它右边，其余按钮照 IntelliJ 对应对话框的顺序；macOS 不变。

remote_dialogs.rs、rename_dialog.rs、log_view/go_to.rs、running_devices/capture.rs、breakpoints_dialog.rs、wifi_pairing.rs、dialogs/merge_rebase.rs、dialogs/push_multi.rs、dialogs/push.rs（两处）、sdk_manager.rs、clone_dialog.rs、mappings_dialog.rs、evaluate_dialog.rs、commit_view.rs、rebase_dialog.rs（两处）、device_explorer/mod.rs、accounts_dialog.rs。

## 进度

- 2026-12-07：`dialogs/mod.rs` 加了两个辅助函数：
  - `ok_cancel(footer, ok, cancel)`：按 `CANCEL_LAST` 追加主按钮和 Cancel。用在 Go to Line（Logcat）、Rename（预览勾选框和占位之后）、SDK Manager 的 Accept / Decline、Rebase（两处）、Evaluate（Add to Watches 靠左，后面是 Evaluate、Close）。
  - `in_platform_order(footer)`：Windows / Linux 上把整排按钮反过来。用在按钮多、写法复杂的页脚：Push（主页脚和 Push Rejected）、Push 多仓库、Clone、Wi-Fi 配对、Commit 的警告页脚。坑：反过来以后要靠右，得用 flex 的 `FlexStart`；gpui 的 `justify_start()` 是书写方向的 start（左边），会把按钮挤到左边，所以直接改 `style().justify_content`。
  - 截屏（running_devices/capture.rs）用 `.when` 把 Cancel 放在 Save 前或后；断点对话框的 View Source 不再撑满一列，改成最窄 72px。
  - remote_dialogs.rs、merge_rebase.rs 用的是通用 `dialogs::footer`，已经对了；mappings、accounts、device_explorer 只有一个按钮，不用改。
  - Linux 实测 Push 对话框：`Push▾` 在左、Cancel 在右，整排靠右。macOS 上顺序不变（没实测）。

