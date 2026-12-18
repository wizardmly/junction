---
id: nav-speed
title: Go to Declaration 的解析提速（Find Usages 逐处判断也用它）
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/nav-speed
pr:
claimed: 2026-12-18
files: [src/index/nav.rs, src/index/special.rs, src/index/symbols.rs, src/index/store.rs]
---

## 要做什么

`nav::definitions` 在 Big.kt（7270 行）上逐个跳转 2152 处成员访问共 6.2 s，平均每处约 2.9 ms；Find Usages 对每处用法都要调一次。
拆开量：

- `special::enclosing_type`（不带限定的名字找所在类时用）每次用 tree-sitter 把整个文件重新解析一遍，约 9.4 ms；
- `nav::declared_type` 每次编译 3 个带名字的正则、扫整个文件，约 1.5 ms。

## 进度
