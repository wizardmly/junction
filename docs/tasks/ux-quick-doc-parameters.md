---
id: ux-quick-doc-parameters
title: 参数、局部变量和命名参数的 Quick Documentation
features: [Quick Documentation, Go to Declaration]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-quick-doc-parameters
pr: 430
claimed: 2026-12-08
files: [src/index/quick_doc.rs, src/index/service.rs]
---

## 要做什么

没有语言服务器时，悬停 / Ctrl+Q 不走 Ctrl+B 的解析：参数的用处、局部变量、命名参数（`topLevelKeys = …`）都按名字在全工程找，显示成别处同名的属性。IntelliJ 对参数显示 `name: Type` 和函数 KDoc 里这个参数的 `@param` 说明。另外 `deepLinkKey = deepLinkKey` 这种写法，Ctrl+B 在等号左边也跳到了外层同名参数，应该跳到被调函数的参数。

## 进度

- 2026-12-08：`IndexService::hover` 的无 LSP 分支先看命名参数（`special::Special::NamedArg`，解析到 parameter 才用），再看 `locals::resolve`，最后才按名字找。显示由新函数 `quick_doc::binding(source, at)` 生成：往回扫到所在列表的 `(` / `,` 或行首（多行参数列表用 `list_opener` 找到开括号），往后扫到深度 0 的 `,` `)` `=` `;` 换行（lambda 的 `a ->` 也停，函数类型 `(Int) -> Unit` 不停），去掉注解、合并空白；有开括号就是参数，开括号所在行就是声明行，`quick_doc::parameter_doc` 在它上方（最多往上 3 行找声明开头）的 KDoc / Javadoc 里取 `@param name` / `@property name` 的说明。`special::byte_offset` 改为 `pub(super)`。`goto` 也把命名参数放到局部变量前面判断，修了 `deepLinkKey = deepLinkKey` 左边跳到外层参数的问题。实测（Xvfb、nowinandroid）：NiaAppState.kt 第 51、52 行的命名参数悬停显示 `topLevelKeys: Set<NavKey>` / `deepLinkKey: NavKey?` 和 NavigationState.kt 里的 @param 说明，右边的 `deepLinkKey` 显示本函数的参数；Ctrl+B 左边的 `deepLinkKey` 打开 NavigationState.kt 第 46 行。
- 没做：光标处用处高亮、Find Usages 对 `key = key` 左边仍按局部变量算（`caret_usages.rs`），可以另开任务。
