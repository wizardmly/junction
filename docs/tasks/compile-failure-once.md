---
id: compile-failure-once
title: 保存后编译的同一个失败只弹一次
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/compile-failure-once
pr: 861
claimed: 2026-12-29
files: src/ui/compile_service.rs, src/domain/build.rs, src/ui/workspace/mod.rs, src/ui/workspace/events.rs, docs/FEATURES.md
---

## 要做什么

保存后编译在编译器没给出错误位置时（构建脚本坏了、离线解析不到插件、没有 JDK）弹通知。现在每保存一次弹一个，叠在一起挡住编辑器；缺 JDK 的那个还不会自动消失。改成：同一个失败只报一次，编译成功后再失败才重新报；新的失败替换旧通知；通知里放 Gradle 的 “What went wrong” 而不是末尾 12 行。

## 进度

- 2026-12-29：`CompileService::failed` 按模块目录记上次报过的内容（`domain::build::failure_message`：“What went wrong”，没有就取末尾几行并去掉会变的 “BUILD FAILED in”），一样就不再发 `CompileEvent::Failed`，编译成功时清掉。弹窗用固定 id（`CompileFailure` / `InvalidGradleJdk`），`Workspace::keep_notification` 记进通知窗口。
- Linux Xvfb 实测（Jetchat，离线解析不到 AGP）：连续保存两次，通知窗口里只有一条，内容是 What went wrong。
