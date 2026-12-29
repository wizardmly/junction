---
id: word-search-without-git
title: 项目不在 git 里时改名、查找引用照样能用
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/word-search-without-git
pr: 857
claimed: 2026-12-29
files: [src/index/word_search.rs, src/index/nav.rs, src/index/replace_with.rs, src/index/related.rs, src/index/xml_refs.rs, src/index/view_binding.rs]
---

## 要做什么

改名、查找引用、XML 里的类引用等靠 `git grep` 找候选文件。项目不是 git 仓库（Android Studio 新建项目默认就不是）或没装 git 时什么都查不到，改名直接报 “Cannot perform refactoring”。另外 git 默认给非 ASCII 文件名加引号，中文名文件里的引用也会漏。

## 进度

2026-12-29：完成。
- `index::word_search::search`：有仓库时走 `git grep`（`core.quotePath=false`，中文文件名不再漏），没有仓库或没装 git 时按 `list_files` 自己读文件。改名、查找引用、XML 类引用、ReplaceWith 全项目替换、布局相关跳转都走它。
- Xvfb 实测：不在 git 里的 Jetchat 副本，Shift+F6 改 `addMessage` 成功，三处调用一起改（之前直接报错）。
- 没验证：Windows；大型非 git 项目里自己读文件的耗时。
