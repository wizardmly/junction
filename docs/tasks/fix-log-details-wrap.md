---
id: fix-log-details-wrap
title: Git 日志详情的作者行在面板窄时折行
features: [详情：完整提交信息、hash、作者/提交者、日期、包含该提交的分支、标签]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-log-details-wrap
pr: 410
claimed: 2026-12-07
files: [src/ui/log_view/details.rs, src/ui/selectable_text.rs]
---

## 要做什么

Git 窗口 Log 右侧的提交详情里，“hash 作者 <邮箱> on 日期 at 时间” 这一行在面板不够宽时直接被截断在边缘（nowinandroid 默认布局下 “at 23:08” 就看不到）。IntelliJ 的 `CommitDetailsPanel` 把 hash 和作者放在一段 HTML 文字里，hash 是链接，太长时整段折行。

## 进度

- 2026-12-07：`render_commit_info` 把 hash 和作者合成一个 `selectable_text`（`commit-author`），hash 部分用 `links` 画成链接色，点击调用 `LogView::go_to` 选中该提交；原来 hash 单独一个元素用的 `SelectableText::font_family` 没人用了，删掉。Linux 实测：默认布局下作者行在 “on” 后折行，日期完整显示；点 hash 不报错。
