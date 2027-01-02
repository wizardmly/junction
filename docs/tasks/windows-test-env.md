---
id: windows-test-env
title: 在云端对 Windows 版做实测和回归
features: 第 1 节
status: claimed
owner: Claude / Megan
branch: claude/project-thread-xyryc3
pr:
claimed: 2027-01-02
files: tools/windows/*, docs/WINDOWS_TEST.md, .github/workflows/ci.yml, src/git/test_support.rs
---

## 要做什么

以前 Windows 只在 CI 里编译检查，行为都写“Windows 需真机验证”，等维护者自己去试。改成 agent 能自己测：

1. 云端容器里用 Wine 跑交叉编译的 Windows 版：单元测试和 GUI。
2. CI 的 `windows-latest`（真正的 Windows）跑单元测试，启动应用并截图。

## 进度
