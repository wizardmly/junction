---
id: vendor-stale-tests
title: 修好 vendor/gpui-base 里 8 个过时的单测
features: 编辑器内核测试
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/vendor-stale-tests
pr: 685
claimed: 2026-12-19
files:
  - vendor/gpui-base/src/input/base/state.rs
  - vendor/gpui-base/src/toast.rs
  - HANDOFF.md
---

## 要做什么

`vendor/gpui-base` 的单测（`cargo test --offline --lib`，不在 workspace 里，CI 不跑）在 master 上一直有 8 个失败，
之前的任务都写“和 master 一样”跳过。逐个查清是行为有 bug 还是测试过时：都是 Junction 照 IntelliJ 有意改了行为、测试没跟上，
改测试让它们测现在的行为，组件库测试恢复全绿。

## 进度

### 2026-12-19

- 认领。
- 8 个失败逐个查过，都是测试过时，行为没问题：
  - `test_alt_drag_selects_a_block_and_replaces_each_row` / `test_alt_drag_over_a_short_row_keeps_the_block_width`：
    把 Alt+Shift+拖动当成块选择。Junction 照 IntelliJ 默认键位，Alt+Shift+点击是加 / 删光标（`EditorAddOrRemoveCaret`），
    拖动从新光标选起；块选择是 Alt+拖动（Linux 也认 Ctrl+Alt）。去掉 Alt+Shift 这一组，短行那个改用 Alt。
  - `test_multi_cursor_alt_click_dispatch`：Alt+点击只放光标（Alt+拖动的起点），加光标改用 Alt+Shift+点击。
  - `test_shift_end_respects_soft_wrap_end`：End 第一次停在行尾空白前（IntelliJ `EditorActionUtil.moveCaretToLineEnd`
    的 `ignoreTrailingWhitespace`），期望改成 `len - 1`。
  - toast 4 个：Junction 让通知气泡一直展开、底部锚定时最老的贴在锚点、新的叠在上面（`stack_geometry` 和 `ToastStack::render`
    里的 Junction 注释）。几何期望按新排法改；悬停测试先让高度的弹簧动画走完（一直展开时悬停区域就是动画中的实际高度）；
    顶部 reflow 测试改成老气泡下移“新气泡高度 + 间距”、宽度相同；底部 reflow 测试改成老气泡全程不动、新气泡停在它上面一个间距处。
- HANDOFF.md 的编译测试命令里加了 vendor 单测的跑法。
- 测过：组件库 `cargo test --offline --lib` 1367 个全过（以前 8 个失败），`cargo test --release` 1136 通过，release 构建 12 个警告（和 master 一样）。
