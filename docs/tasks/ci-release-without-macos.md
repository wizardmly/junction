---
id: ci-release-without-macos
title: macOS runner 排不上时仍然发布 Windows / Linux
features: []
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: claude/project-thread-rrzilk
pr: 727
claimed: 2026-12-23
files: [.github/workflows/release.yml]
---

## 要做什么

2026-12-22 起 master 上的 Release build 6 次里失败 5 次（9515c86、f041125、007afd4、1cd98ac、8884369）。prepare、windows、linux 都成功；macos 任务一步都没跑，排队 15 分钟后被 GitHub 取消，注解是 “The job was not acquired by Runner of type hosted even after multiple attempts” 和 “Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times”。不是代码问题，是 GitHub 托管的 macOS arm64 runner 没有空位。release 任务依赖 macos，于是被跳过，latest 停在 51a4fc3。

## 进度

- 2026-12-23：`release.yml` 的 release 任务加 `if: always() && …`，只要 prepare、windows、linux 成功就发布。macos 没成功时，从当前 latest 下载 `junction-macos-*` 传进这次的 draft，发布说明末尾写明 macOS 文件来自哪次构建（上一版本也是沿用的，就从它的说明里取原来的提交号），并打一条 `::warning`。整个 run 仍然显示失败，看得出 macOS 没跑。macOS runner 恢复后下一次合入会正常带上新的 macOS 包。
