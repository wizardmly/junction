---
id: reload-external-changes
title: IDE 在前台时，别的程序改了打开的文件也能马上重载
features: 设置 › Sync external changes
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/reload-external-changes
pr: 927
claimed: 2027-01-01
files: src/infra/disk_state.rs, src/ui/workspace/disk_watch.rs, src/ui/file_editor.rs, src/ui/project_view.rs, src/ui/workspace/mod.rs
---

## 要做什么

现在只在窗口重新激活、离开内置终端时重新读盘（另有可选的空闲时定期同步）。窗口一直在前台时（AI agent 在后台改
代码、Gradle 任务生成或格式化源码），编辑器里一直是旧内容。IntelliJ 靠文件监视器（`SaveAndSyncHandlerImpl` 的
scoped VFS refresh，受 “Sync external changes” 开关控制）随时带进来。这里不加依赖：每秒看一下打开的文件和项目视图里
展开的目录的修改时间 / 大小，有变化就重载。

## 进度

- 2027-01-01：做完。
  - `infra::disk_state` 加了 `stamp` 和 `Watched`（记住上次看到的时间 / 大小；消失的文件要连续两次看不到才算删）。
  - `ui/workspace/disk_watch.rs`：每秒一次，后台线程 stat；打开的文件内容和编辑器已知的不一样（不是自己刚保存的）或展开的目录变了，就 `RepoModel::reload`，之后走原有的 `sync_with_disk` / File Cache Conflict / Local History。
  - Xvfb 实测：外部修改即时重载、未保存时弹冲突框、删除后关标签页、新文件进项目视图。空闲开销比关掉时多约 0.7% 单核。
  - 发现的另一件事（没做）：编辑器打开着、什么都不干时 CPU 约 12%（Xvfb 软件渲染下，光标闪烁导致整窗重绘），有 GPU 的机器会低得多，值得以后量一下。
