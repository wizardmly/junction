---
id: word-search-without-git
title: 项目不在 git 里时改名、查找引用照样能用
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/word-search-without-git
pr:
claimed: 2026-12-29
files: [src/index/word_search.rs, src/index/nav.rs, src/index/replace_with.rs, src/index/related.rs, src/index/xml_refs.rs, src/index/view_binding.rs]
---

## 要做什么

改名、查找引用、XML 里的类引用等靠 `git grep` 找候选文件。项目不是 git 仓库（Android Studio 新建项目默认就不是）或没装 git 时什么都查不到，改名直接报 “Cannot perform refactoring”。另外 git 默认给非 ASCII 文件名加引号，中文名文件里的引用也会漏。

## 进度
