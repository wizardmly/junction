---
id: colors-follow-edits
title: 改代码后语义颜色按编辑后的位置认声明
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/colors-follow-edits
pr: 855
claimed: 2026-12-29
files: [src/index/service.rs, src/ui/file_editor/reference_colors.rs]
---

## 要做什么

着色在改动后 300 ms 跑，索引要到 400 ms 才跟上编辑中的文本：同一文件里声明的位置对不上，颜色会标错并一直留着（Jetchat：插一行后 `Message(…)` 构造调用变成 Composable 色）。

## 进度

2026-12-29：完成。
- `CodeIndex::follow_text`：着色前先让索引跟上编辑器里的文本（别的版本、只读的视图不跟）。
- Xvfb 实测：Jetchat 插一行后 `Message(…)` 构造调用保持普通颜色（之前变 Composable 色且不恢复）。
