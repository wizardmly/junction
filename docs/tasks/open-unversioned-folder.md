---
id: open-unversioned-folder
title: 打开不是 Git 仓库的文件夹
features: 项目
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/open-unversioned-folder
pr: 810
claimed: 2026-12-27
files: [src/model.rs, src/git/command.rs, src/ui/workspace/chrome.rs]
---

## 要做什么

现在打开一个不是 Git 仓库（下面也没有仓库）的文件夹，欢迎页只报 “Cannot open the folder”。Android Studio 什么文件夹都能打开：没有版本控制时分支处显示 “Version control”，可以从那里启用 Git。

## 进度

- 2026-12-27：完成。
  - `Repository` 多了 `versioned`；`unversioned_folder` 的 `git_dir` 改到 `settings::folder_data_dir(folder)`（配置目录下 `folders/<名字>-<路径哈希>`），索引缓存（`ProjectIndex::cache_path`）对仓库外的文件夹也放在那里。
  - `RepoModel::open`：发现不了仓库、路径是目录、上层没有 `.git` 时按无版本控制打开；`unversioned()` 供界面判断；`reload_unversioned` 不跑任何 git 命令，发现 `.git` 就按仓库重开。
  - 界面：`ui/vcs_empty_state.rs`（两个窗口的空状态）、`chrome.rs` 的 `render_no_vcs_widget`、`menu.rs` 的 VCS 菜单、`vcs.rs` 里提交 / 推送 / 更新 / 分支 / 贮藏在无版本控制时不做事、`clone_dialog::init` 直接在项目目录 `git init`、`project_view.rs` 的 `skipped_folders`。
  - 坑：`git ls-files --ignored` 在仓库外是空的，`list_files` 又跳过 `roots::SKIP` 里的目录，所以要单独把这些目录列给项目树。

