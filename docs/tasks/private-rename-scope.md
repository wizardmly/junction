---
id: private-rename-scope
title: Rename 不改别的文件里同名的 private 成员，类里的属性解析到本类
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/private-rename-scope
pr:
claimed: 2026-12-18
files: [src/index/nav.rs, src/index/service.rs]
---

## 要做什么

接着 #653（Find Usages 里 private 声明只在本文件找）：
- Rename（Shift+F6）用同一套按名字全工程搜的结果，private 属性改名时会把别的文件里同名的 `.count` 一起改掉。照 IntelliJ 的使用范围，只改声明文件里的。
- 类里不带限定的属性（`count += 1`）Go to Declaration / Quick Documentation 列出本类的 `count` 和别的文件里同名的（Quick Doc 显示 “(+1 more)”）。
  IntelliJ 里类成员优先于别处同名的声明，只有本类的。

## 进度
