---
id: ux-goto-same-name
title: 同名成员的 Go to Declaration 不该列出别的类
features: 第 11 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-goto-same-name
pr: 788
claimed: 2026-12-26
files: src/index/nav.rs
---

## 要做什么

在 Signal-Android 上抽查 Go to Declaration：`TAG`、`TABLE_NAME` 这类每个类都有的常量会弹出几十个目标。

## 进度

- 2026-12-26：做完。原因：`definitions_until` 用“分数 ≥ 100”判断本文件命中，但 `shared_prefix` 按目录段数加分，目录深的工程里别的文件也过 100。改为直接比路径，并加 `nearest_scope`（同文件多个时取包着使用处的类，companion 算它外面的类）。抽查方法：临时测试对工程里的标识符抽样调 `special::targets` / `nav::definitions`（局部变量先用 `locals::resolve` 排掉），看空结果和多结果。Signal 上 10270 处里多目标从 1694 降到 1426；剩下的主要是没有依赖库源码时的库成员名。
