---
id: ux-ctrl-click
title: Ctrl+单击跳转 / 列出用处没反应
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-ctrl-click
pr: 832
claimed: 2026-12-28
files: vendor/gpui-base/src/input/editor/lsp/{definitions,hover,mod}.rs, vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

Ctrl+单击声明不弹 Usages、单击调用处不跳到声明。#763 把悬停弹窗和问题提示合并后，按着 Ctrl 时关弹窗会连带取消刚发起的定义查询（两者共用 `_hover_task`），下划线和单击都拿不到结果。

## 进度

### 2026-12-28

- 认领。
- 原因确认：`InputBaseState::handle_mouse_move` 先调 `handle_hover_definition`（任务存进 `Lsp::_hover_task`），接着因为按着修饰键走 `close_hover_popup`，把 `_hover_task` 换掉，查询被丢弃。#763 起所有平台的 Ctrl+悬停下划线和 Ctrl+单击都失效（Ctrl+B 正常）。
- 定义链接用自己的 `Lsp::_hover_definition_task`，松开 Ctrl 移动或离开编辑器时一起丢掉（`clear_hover_definition`）。
- `handle_click_hover_definition` 不再看悬停结果，左键 + Ctrl（不带 Alt）且没点在行尾之后时，光标移到点击处、现查定义再 `go_to_definition`。
- 测试：vendor `test_ctrl_click_goes_to_the_definition`，在 `vendor/gpui-base` 下 `cargo test --lib`，1382 个全过。
- Linux Xvfb 实测：调用处单击跳到声明，Ctrl+Alt+← 回到点击处；声明处单击弹 Usages；按着 Ctrl 悬停有下划线。Windows 需真机验证。
