---
id: ux-copy-reference
title: Copy Reference（Ctrl+Alt+Shift+C）
features: [M9]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-copy-reference
pr:
claimed: 2026-12-18
files: [src/domain/copy_reference.rs, src/ui/file_editor/editing.rs, src/ui/copy_path.rs, src/ui/keymap.rs]
---

## 要做什么

照 IntelliJ 的 CopyReferenceAction（Edit › Copy Path/Reference › Copy Reference，Ctrl+Alt+Shift+C）：
编辑器里光标在声明名或引用上时复制它的限定名（Java / Kotlin：`pkg.Outer.Inner`、`pkg.Cls#member`，
Kotlin 属性用 getter 名、顶层函数用文件 facade `FileKt`），否则复制 `项目相对路径:行号`；
状态提示 “Reference to 'X' has been copied”。Copy Path/Reference 弹窗里加一行 “Copy Reference”。

## 进度
