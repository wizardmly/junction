---
id: fix-named-arg-label-usages
title: 命名参数的名字不算外层同名局部变量的用处
features: [光标处标识符的用处高亮, Find Usages, Rename]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/fix-named-arg-label-usages
pr:
claimed: 2026-12-08
files: [src/index/locals.rs, src/ui/file_editor/caret_usages.rs]
---

## 要做什么

`g(deepLinkKey = deepLinkKey)` 里，等号左边是被调函数的参数名，跟外层同名参数无关。现在局部变量解析把它也算成外层参数的用处：光标在外层参数上时左边也被高亮，Find Usages 把它列进去，重命名外层参数时连左边一起改掉（改完调用就错了）。IntelliJ 只算右边。光标在左边时也只该高亮它自己。

## 进度
