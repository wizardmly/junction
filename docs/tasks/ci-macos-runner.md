---
id: ci-macos-runner
title: 修复自动发版：macOS 构建的 runner 已不可用
features: []
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ci-macos-runner
pr: 386
claimed: 2026-12-06
files: [.github/workflows/release.yml]
---

## 要做什么

合入 master 后 Release build 不再出新版本。查 Actions：从 2026-11-05（`51a39bc`）之后的 Release build 全部是 cancelled——prepare、linux、windows 都成功，macos 任务 1 秒内被取消、没有分到 runner，注解是 “The configuration 'macos-14-arm64-us-default' is not supported”（GitHub 已下线 macos-14 镜像），于是最后的 release 任务被跳过，“latest” 一直停在 11 月 5 日的版本。

## 进度

- 2026-12-06：`release.yml` 的 macos 任务 `runs-on: macos-14` 改成 `macos-latest`（Apple silicon，交叉编译 x86_64 的步骤不变），以后镜像换代不用再改。合入后看 master 上这次 Release build 是否全绿、latest 是否更新。
