---
id: windows-test-env
title: 在云端对 Windows 版做实测和回归
features: 第 1 节
status: claimed
owner: Claude / Megan
branch: claude/project-thread-xyryc3
pr: 951
claimed: 2027-01-02
files: tools/windows/*, docs/WINDOWS_TEST.md, .github/workflows/ci.yml, src/git/test_support.rs
---

## 要做什么

以前 Windows 只在 CI 里编译检查，行为都写“Windows 需真机验证”，等维护者自己去试。改成 agent 能自己测：

1. 云端容器里用 Wine 跑交叉编译的 Windows 版：单元测试和 GUI。
2. CI 的 `windows-latest`（真正的 Windows）跑单元测试，启动应用并截图。

## 进度

2027-01-02：

- 完整的 Windows 虚拟机在云端容器里不现实（没有 `/dev/kvm`，微软的镜像下载站也连不到），改用 Wine 和 CI 的真 Windows，用法见 [docs/WINDOWS_TEST.md](../WINDOWS_TEST.md)。
- `tools/windows/win.sh`（setup / test / run / shot / stop / wine / ci-shot）、`run_tests.py`（分片并行，卡住的测试单独重跑）、`wine.patch`（补 Wine 的字体选择、触摸板、终端改大小三处空壳）、`alias_font.py`、`icuuc.c`；编好的 Wine 在 `/mnt/project-files/windows-env/`。
- CI：`windows` 跑 `cargo test --release`，新的 `windows-app` 编译正式版、用 `smoke.ps1` 启动并截图。
- 第一次在 Windows 上跑全部单元测试：1666 过、4 个失败，Wine 和真 Windows 一样。失败都是 Git for Windows 默认 `core.autocrlf=true`，测试仓库改成关掉。
- GUI 在 Wine 里点过：双击 Shift、Go to File、编辑和撤销、Commit 面板提交、Diff、Git Log、设置和搜索、主菜单、分支弹窗、Find in Files、就地重命名、编辑器右键菜单、终端（ConPTY + cmd）。
- 修掉两处：没有 PowerShell 时终端打不开，改用 cmd（`terminal::default_shell`）；Live Templates 和“和某个版本比较”里写死的 `monospace` 字体族在 Windows 上不存在、会变成比例字体，改用主题的等宽字体。
- 剩下：Wine 和 CI 都测不了的见 WINDOWS_TEST.md 最后一节。
