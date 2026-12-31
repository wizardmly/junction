---
id: find-popup-preview-fill
title: Find in Files 的预览占满列表和底栏之间的空间
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/find-popup-preview-fill
pr: 900
claimed: 2026-12-31
files: src/ui/find_popup.rs
---

## 要做什么

Find in Files / Replace in Files 弹窗里预览固定 250px 高，下面和底栏之间空着约 40px。IntelliJ 的预览占满结果列表下面的全部空间。

## 进度

- 2026-12-31：`find_popup.rs` 预览改为 `flex_1`，`update_preview` 里调 `scroll_caret_to_center_on_layout(true)`。Linux Xvfb 实测；Windows 需真机验证。
