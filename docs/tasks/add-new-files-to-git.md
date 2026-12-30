---
id: add-new-files-to-git
title: 新建文件时询问是否加入 Git（Add File to Git）
features: [M4]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/add-new-files-to-git
pr: 878
claimed: 2026-12-30
files: [src/settings.rs, src/ui/add_to_git.rs, src/ui/file_menus.rs, src/ui/settings_dialog.rs, src/ui/workspace/files.rs]
---

## 要做什么

IntelliJ / Android Studio 默认在 IDE 里新建文件后弹 “Add File to Git”（Version Control › Confirmation › When files are created: Show options before adding）。Junction 现在不问，新文件一直是未跟踪的。

- New › File、模板、复制出来的文件：问 Add / Cancel，带 “Don't ask again”。
- Settings › Version Control › Confirmation：ask / 静默添加 / 不添加。

## 进度

- 2026-12-30：做完。弹窗在 `src/ui/add_to_git.rs`（`offer` 先用 `git ls-files --others --exclude-standard` 挑出未跟踪且没忽略的文件），创建处发 `FileAction::Created(paths)`；设置是 `settings::AddNewFiles`（`add_new_files=ask|add|never`），页面 `Page::Confirmation`。Linux Xvfb 在 Jetchat 上测过 Add 和 “Don't ask again” + Cancel。
  剩下：Create Test 等其他创建文件的入口；IDE 外部新建的文件（IntelliJ 另有开关）。
