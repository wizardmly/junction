---
id: ux-inspection-widget-popup
title: 体验：编辑器右上角问题小部件的悬停弹窗和高亮级别（Highlight: None / Syntax / All Problems）
features: "编辑器 error stripe"
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-inspection-widget-popup
pr: 450
claimed: 2026-12-09
files:
  - src/ui/file_editor/error_stripe.rs
  - src/ui/file_editor/inspection_popup.rs
  - src/ui/file_editor/problems.rs
---

## 要做什么

IntelliJ 鼠标停在编辑器右上角的 inspection 小部件上时弹出 `TrafficLightPopup`（可以把鼠标移进去）：上面是 “1 error, 2 warnings” 或 “No problems found”，下面一条是 “Highlight: All Problems ▾”，点开选 None（No highlighting）/ Syntax（Syntax errors only, no inspections）/ All Problems（`TrafficLightRenderer.getAvailableLevels`），按文件生效。None 时小部件换成 `inspectionsTrafficOff` 图标，弹窗写 “No analysis has been performed / Highlighting disabled”。Junction 现在只有一个文字提示，也不能调级别。
