---
id: ux-dialog-button-order
title: 自己拼页脚的对话框按 IntelliJ 排按钮（Windows / Linux 上 OK 在 Cancel 前）
features: [对话框底部按钮按 IntelliJ 的样子]
status: open
owner:
branch:
pr:
claimed:
files: []
---

## 要做什么

ux-dialog-buttons 只改了 `dialogs::footer`、`dialogs::choose` 和 Settings。下面这些对话框自己拼 `DialogFooter`，在 Windows / Linux 上还是 Cancel 在前，要按 `dialogs::CANCEL_LAST` 调顺序：主按钮在左，Cancel 在它右边，其余按钮照 IntelliJ 对应对话框的顺序；macOS 不变。

remote_dialogs.rs、rename_dialog.rs、log_view/go_to.rs、running_devices/capture.rs、breakpoints_dialog.rs、wifi_pairing.rs、dialogs/merge_rebase.rs、dialogs/push_multi.rs、dialogs/push.rs（两处）、sdk_manager.rs、clone_dialog.rs、mappings_dialog.rs、evaluate_dialog.rs、commit_view.rs、rebase_dialog.rs（两处）、device_explorer/mod.rs、accounts_dialog.rs。

## 进度
