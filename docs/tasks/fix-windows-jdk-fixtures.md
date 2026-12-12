---
id: fix-windows-jdk-fixtures
title: 修复 Windows 上阻塞性能回归验证的两个 JDK 测试样本
features: 第 23 节
status: done
owner: Codex / Jake
branch: task/fix-windows-jdk-fixtures
pr: 554
claimed: 2026-12-13
files: src/infra/jdk_discovery.rs、src/infra/jdk_download.rs（仅测试模块）
---

## 要做什么

性能迭代的本机全量回归在基线与优化后都失败。修正测试构造的 Java properties 字符串和归档内的启动器名，保留全部断言，不改生产行为。

## 进度

- 2026-12-13：`finds_jdks` 往 Java properties 写入本机路径时转义反斜杠，避免解码后路径分隔符丢失。`unpacks_without_the_root_folder` 的 tar.gz 与 zip 样本都按目标平台选择 `bin/java.exe` 或 `bin/java`。只改测试数据，保留查找顺序、去重、解压和 Unix 权限断言。
- 在 Windows GNU 上，和 #551、#552、#553 一起跑全量回归，修改前 1019 项通过、这两项失败，修改后 1021 项通过、0 失败、23 项忽略。测试进程设置 `core.autocrlf=false`，本机 GCC 16 通过临时 specs 去除重复的默认清单。未改全局工具链或 Git 配置。
