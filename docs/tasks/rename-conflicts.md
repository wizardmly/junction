---
id: rename-conflicts
title: 改名撞到已有名字时提示 Problems Detected
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/rename-conflicts
pr: 874
claimed: 2026-12-30
files: [src/index/rename_conflicts.rs, src/ui/workspace/files.rs, src/ui/file_editor/rename_in_place.rs]
---

## 要做什么

现在 Shift+F6 改成一个已经存在的名字会直接写进去，代码编不过。IntelliJ 会先弹 “Problems Detected”（Continue / Cancel）。
查同一作用域里的局部变量 / 参数、同一个类里的属性 / 字段 / 同签名函数、同一个包或外层类里的类型。

## 进度

- 2026-12-30：做完。`src/index/rename_conflicts.rs`（`conflicts`：成员和类型走符号表，函数比参数类型和扩展接收者；局部变量走 `locals::resolve`，按代码块判断）。`workspace/files.rs`：`rename_apply`（对话框和预览先查冲突）、`in_place_conflicts`（编辑器里改名：`set_text_back` 放回原文，Continue 走对话框同一条路）。Jetchat 上实测局部变量、类名撞名，Continue 后 Ctrl+Z 能撤销。
