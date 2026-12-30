---
id: move-name-clash
title: 移动代码到已有同名声明的包时提示冲突
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/move-name-clash
pr: 880
claimed: 2026-12-30
files: [src/index/move_clashes.rs, src/index/service.rs, src/ui/workspace/files.rs, src/ui/file_menus.rs]
---

## 要做什么

F6 / 拖放 / 剪切粘贴把 `.kt` / `.java` 移到另一个包时，目标包里已经有同名的类（或同签名的顶层函数、属性）会直接移过去，编译就坏了。IntelliJ 先弹 Conflicts（`checkNameClashConflicts`）。

## 进度

- 2026-12-30：做完。`index::move_clashes::clashes` 比对目标包的顶层声明；`workspace/files.rs` 的 `move_code` 先问再 `carry_out_move`。要覆盖的目标文件（上一轮的 Overwrite）改到确认之后才删，Cancel 不丢文件。Linux Xvfb 在 Jetchat 上测过 Cancel 和 Continue。
  剩下：库里的同名声明；其他 Move 冲突（可见性、模块依赖、sealed 层级）。
