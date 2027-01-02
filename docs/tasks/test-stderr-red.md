---
id: test-stderr-red
title: 调试单元测试时错误输出和失败堆栈标红
features: Debug Console、单元测试
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/test-stderr-red
pr:
claimed: 2027-01-02
files: src/ui/test_service.rs, src/ui/debug_service.rs, docs/FEATURES.md
---

## 要做什么

Debug 单元测试时，Debug Console 里测试打到 stderr 的行和失败堆栈没有标红（IntelliJ 标红；Run 工具窗口的测试控制台已经是红的）。

## 进度
