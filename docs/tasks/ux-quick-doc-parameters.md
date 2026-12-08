---
id: ux-quick-doc-parameters
title: 参数、局部变量和命名参数的 Quick Documentation
features: [Quick Documentation, Go to Declaration]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-doc-parameters
pr:
claimed: 2026-12-08
files: [src/index/quick_doc.rs, src/index/service.rs]
---

## 要做什么

没有语言服务器时，悬停 / Ctrl+Q 不走 Ctrl+B 的解析：参数的用处、局部变量、命名参数（`topLevelKeys = …`）都按名字在全工程找，显示成别处同名的属性。IntelliJ 对参数显示 `name: Type` 和函数 KDoc 里这个参数的 `@param` 说明。另外 `deepLinkKey = deepLinkKey` 这种写法，Ctrl+B 在等号左边也跳到了外层同名参数，应该跳到被调函数的参数。

## 进度
