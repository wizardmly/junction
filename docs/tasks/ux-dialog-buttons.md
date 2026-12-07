---
id: ux-dialog-buttons
title: 对话框底部按钮靠右、按内容宽度，OK 在 Cancel 前
features: [对话框底部按钮按 IntelliJ 的样子]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-dialog-buttons
pr: 396
claimed: 2026-12-07
files: [vendor/gpui-component/src/dialog/footer.rs, src/ui/dialogs/mod.rs, src/ui/settings_dialog.rs]
---

## 要做什么

所有对话框底部的按钮都被拉宽、平分整行（Settings 里 Cancel 和 OK 各占一大半，Apply 夹在中间很窄），和 AS 差得很明显。IntelliJ 的 `DialogWrapper` 是按钮靠右、按内容宽度，Windows / Linux 上 OK 在 Cancel 前面，Settings 是 OK、Cancel、Apply。

## 进度

- 2026-12-07：
  - gpui-component `DialogClose` / `DialogAction` 的外层原来是 `size_full()`，按钮就跟着撑满。改成竖向 flex、`min_w(72px)`：宽度跟按钮内容走，最窄 72px（IntelliJ 按钮的最小宽度）。`DialogFooter` 本来就是 `justify_end`，按钮自然靠右。
  - `dialogs::CANCEL_LAST`：非 macOS 为 true。`dialogs::footer` / `footer_enabled` 和 `dialogs::choose` 按它排 OK / Cancel。
  - Settings 页脚：OK、Cancel、Apply（macOS：Cancel、Apply、OK），Apply 去掉 `flex_1`。
- 剩下：自己拼页脚的对话框按钮顺序，另开任务 ux-dialog-button-order。
