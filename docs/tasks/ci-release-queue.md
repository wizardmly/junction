---
id: ci-release-queue
title: 发版构建排队，不再被下一次合入取消
features: []
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ci-release-queue
pr: 391
claimed: 2026-12-06
files: [.github/workflows/release.yml]
---

## 要做什么

ci-macos-runner（#386）修好 macOS runner 后，master 上的发版仍然没有完成：release.yml 的 `concurrency` 是 `cancel-in-progress: true`，macOS 那一步（两个架构）要 15 分钟以上，两次合入间隔比这短，前一次就被取消。2026-12-06 的 run 47684695024 已经在 macOS 上编译了 16 分钟，被 #387 合入触发的下一次取消。

## 进度

- 2026-12-06：改成 `cancel-in-progress: false`。同一组同时只跑一个，新的排队；GitHub 只保留最新的一个排队中的 run，旧的排队 run 会被取消（还没开始，不会留下 draft）。prepare 本来就会删掉取消或失败的 build 留下的 draft，排队后不会删到正在跑的那个。
