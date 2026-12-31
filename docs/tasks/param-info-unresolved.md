---
id: param-info-unresolved
title: Parameter Info 调用解析不了时不弹 “No parameters”
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/param-info-unresolved
pr: 905
claimed: 2026-12-31
files: [src/ui/file_editor/parameter_info.rs, src/ui/file_editor.rs]
---

## 要做什么

调用解析不到任何声明时（库没索引、名字写错），Ctrl+P 弹 “No parameters”，看起来像这个方法没有参数。IntelliJ 的 `ShowParameterInfoHandler` 找不到元素时什么都不显示；没有参数的声明在弹窗里显示 `<no parameters>`（这条已有）。

## 进度

- 2026-12-31：`show_parameter_info` 去掉 `explicit` 参数和 “No parameters” 提示，解析不到声明时直接返回。
- Linux Xvfb 实测：Jetchat 里 `pinnedScrollBehavior(`（库未索引）按 Ctrl+P 什么都不弹；`Message(` 照常弹窗。Windows 未实测。
