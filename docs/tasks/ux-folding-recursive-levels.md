---
id: ux-folding-recursive-levels
title: Folding 补 Expand / Collapse Recursively、Expand to Level、Expand All to Level
features: 代码折叠
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-folding-recursive-levels
pr: 478
claimed: 2026-12-10
files: src/domain/fold_levels.rs（新）, src/domain/keymap.rs（小键盘键名）, vendor/gpui-base/src/input/base/state.rs（加 fold_regions / set_folds 两个方法）, src/ui/file_editor/editing.rs（动作和快捷键）, src/ui/file_editor.rs（右键 Folding 子菜单几行）, src/ui/workspace/menu.rs（Code › Folding）, src/ui/keymap.rs
---

## 要做什么

照 IntelliJ 的 ExpandRegionRecursivelyAction / CollapseRegionRecursivelyAction（BaseFoldingHandler.getFoldRegionsForCaret）和 BaseExpandToLevelAction：

- Expand Recursively（Ctrl+Alt+=，macOS ⌘⌥=）/ Collapse Recursively（Ctrl+Alt+-，macOS ⌘⌥-）：光标所在行开头的折叠区（没有时取包住光标、状态相反的最里层那个）和它里面所有的折叠区一起展开 / 折叠。
- Expand to Level ▸ 1–5：光标处的折叠区展开到第 N 层（第 N 层折叠，更浅的展开）；Expand All to Level ▸ 1–5：整个文件。
- 放进 Code › Folding 和编辑器右键 Folding 子菜单，keymap 里能改键。

## 进度

- 2026-12-10：做完。
  - `src/domain/fold_levels.rs`：纯函数 `recursively(regions, line, collapse)` 和 `to_level(regions, line, level)`，输入是 vendor 编辑器给的 `(起行, 止行, 是否折起)` 列表，输出要改的 `(起行, 折起)`。根：光标所在行开头的折叠区；Collapse Recursively 要求它是展开的，否则取包住光标的最里层展开区，Expand 反过来。层级按包含关系算深度，相对根的深度小于 N 的展开、等于 N 的折起、更深的不动（同 IntelliJ `BaseExpandToLevelAction`）。
  - vendor `state.rs` 补 `fold_regions()` / `set_folds()`（标 `Junction:`），一次改完再重排版。
  - 动作 `editing::{Collapse,Expand}RegionRecursively`、`ExpandToLevel1..5`、`ExpandAllToLevel1..5`；Code › Folding 和编辑器右键 Folding 子菜单都有 Expand to Level ▸ / Expand All to Level ▸；keymap 用 IntelliJ 的 action id，默认键来自 default.xml（Ctrl+Alt+NumPad + / -、Ctrl+NumPad * 后按数字、Ctrl+Shift+NumPad * 后按数字）。
  - 顺带修了 Linux 上的小键盘组合键：GPUI 在 Linux 上把小键盘的 `* + - / .` 叫 `multiply` / `add` / `subtract` / `divide` / `decimal`，而且保留 Shift，原来 IntelliJ 的 `control shift MULTIPLY` 转成 `ctrl-shift-*` 永远匹配不上，按键又通过字符回退匹配到不带 Shift 的 `ctrl-*`，所以 Ctrl+Shift+NumPad * 跑成了 Expand to Level、Ctrl+Shift+NumPad - 跑成了 Collapse。现在 `keystroke_from_intellij` 在 Linux / FreeBSD 上用 GPUI 的名字，显示成 IntelliJ 的 “NumPad *”。Windows 上 GPUI 报的是字符，不变；macOS 不变。
  - Linux 实测（Xvfb，nowinandroid 的 OfflineFirstNewsRepository.kt）：54 行 Ctrl+Alt+- 把类体折成 `{...}`，Ctrl+Alt+= 连同方法一起展开；菜单 Expand All to Level ▸ 1 和 Ctrl+Shift+NumPad * 1 都是版权头、import、类展开，方法折起；Ctrl+Shift+NumPad - 全部折起，Ctrl+NumPad + 只展开光标处。
  - 看到但没修（不在本任务）：表达式体函数（`fun f(...) = dao.call(...)\n.map {...}`）的折叠区从参数表折到调用参数结尾，下一行 `.map` 露在外面、首行没有占位符；Ctrl+- 折起类体后，被折起的方法的 gutter 图标画到了折叠后面那一行（147 行）。

