---
id: deprecated-more
title: "过时声明的其余部分：重写、ReplaceWith、结构窗口"
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/deprecated-more
pr: 799
claimed: 2026-12-26
files: [src/index/replace_with.rs, src/index/deprecated_uses.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

docs/tasks/deprecated-strikethrough.md 标出了用到过时声明的地方，剩下：

- 重写了过时的方法：Java “Overrides deprecated method in 'X'”，Kotlin 编译器的 `OVERRIDE_DEPRECATION`。
- Kotlin `ReplaceWith` 的快速修复（“Replace with 'area()'”，`DeprecatedSymbolUsageFix`），也可以在整个项目里替换。
- 结构窗口、Go to Class 等列表里过时的名字画删除线（先查现在有没有）。

## 进度

### 2026-12-26

- 本次只做 `ReplaceWith`：`index::replace_with::replace_with`（`deprecated_uses::kotlin_target` 找到过时声明），`fixes.rs` 里作为 `Choice::Typed` 加到 Alt+Enter。
- 做法：模式按语法树填写（参数名换成实参、`this` 换成接收者、模式里属于接收者的名字前面加接收者），和新函数默认值相同的省略实参不写。会让实参或接收者算两次（或不算）、接收者说不清（没有接收者却用了 `this`）、用处里带注释、显式类型实参等情况不给修复。
- 坑：tree-sitter-kotlin 的默认值挂在参数节点外面，参数按文本读；`extract_method::children` 只给具名子节点。
- 核对：IntelliJ `plugins/kotlin/idea/tests/testData/quickfix/deprecatedSymbolUsage` 的 256 个用例，约 130 个结果一致或等价（多数“不一致”是全限定名没缩短、换行没保留）。
- 剩下的部分见 docs/tasks/deprecated-rest.md。
