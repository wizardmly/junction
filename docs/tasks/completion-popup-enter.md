---
id: completion-popup-enter
title: 补全列表不该吞掉回车
features: 代码补全
status: done
owner: "Claude（项目线程）/ 替 Megan 干活"
branch: task/completion-popup-enter
pr: 812
claimed: 2026-12-27
files: [vendor/gpui-base/src/input/base/state.rs, src/ui/completion.rs]
---

## 要做什么

实测打字发现两处回车不换行、甚至吃掉字符：敲过自动补出来的 `)` `}` `"` 后补全列表不关，回车用旧的替换范围盖掉后面的字符；单词已经打全时仍弹出只有它自己的列表。

## 进度

- 2026-12-27：完成。`vendor/gpui-base` 的跳过闭合字符路径调用 `M::hide_context_menu`；`ui/completion.rs` 的 `unless_meaningless`（带单测）。剩下的大小写匹配见 [completion-match-case](completion-match-case.md)。

