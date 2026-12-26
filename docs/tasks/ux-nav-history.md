---
id: ux-nav-history
title: Back / Forward 照 IntelliJ 记录导航历史（切标签、点击、鼠标侧键）
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-nav-history
pr: 774
claimed: 2026-12-26
files: src/domain/navigation_history.rs, src/ui/workspace/, src/ui/file_editor.rs
---

## 要做什么

对照 IntelliJ 的 `WorkspaceDocumentHistory`：切换文件 / 标签、编辑器里点击、各种跳转都记进 Back；相距不到 4 行的位置合并；最多 150 个；鼠标侧键 = Back / Forward。

## 进度

- 2026-12-26：做完。`NavHistory`（domain）照 `putLastOrMerge` 合并相距不到 4 行的条目、上限 150，Forward 跳过当前位置。记录点：`Workspace::activate_tab`（换到别的文件）、`open_at`、`close_tabs`（关掉当前标签）、编辑器左键单击（`capture_any_mouse_down` 里比较前后光标）。Back / Forward、恢复会话、关闭项目时用 `nav_hold` 挡住记录。鼠标侧键绑在 workspace 根上。
- 剩下的导航和查找体验另见后续任务（Find 栏、实现 / 父类查找）。
