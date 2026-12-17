---
id: perf-follow-lines-trim
title: 大文件里每次输入不再对整个文件做行 diff
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-follow-lines-trim
pr: 626
claimed: 2026-12-17
files: [src/domain/debugger.rs]
---

## 要做什么

在 17500 行的布局 XML 里输入时用 gdb 采样，约 7% 的主线程样本在 `debugger::follow_lines` 里：Recent Locations（`RecentPlaces::follow`）和断点（`DebugService::follow_edit`）在每次编辑后都拿编辑前后的整个文件做一遍 `similar` 的行 diff，文件越长越慢。

改成先跳过两边相同的开头和结尾（按整行），只对中间改动的几行做 diff，结果不变。

## 进度

- 2026-12-17：做完。`debugger::follow_lines` 先比字节找两边相同的开头（退到行首）和结尾（两边都要在行首，否则往后挪到下一行），开头的行不动，结尾的行按中间增减的行数平移，中间交给原来的整段 diff（改名 `diffed_lines`）。`similar` 的 Myers 自己也会先去掉相同的首尾行，所以结果和以前一样；只有在重复的行（比如连续空行）里改时，按哪一行算被改的可能和以前不同，两种都对。最后一行之后的“行”（文件末尾换行后的空行）现在跟着上面的行移动，以前留在原地。
- 测试：`lines_follow_an_edit_as_markers`（随机单次编辑，各行内容不同：改动上面的行不动、下面的行到同样内容的那一行且保持顺序、改动里的行落在改动处；本地跑过 6 万次）；`follows_a_keystroke_in_a_long_file_quickly`（`#[ignore]`，2 万行，`cargo test --release follows_a_keystroke -- --ignored --nocapture`：0.49ms 对 5.2ms）。
- 采样里剩下的：同一处的 `Workspace::on_file_editor_event` 每次编辑还会 `editor.text(cx)` 复制一份全文作下次的基准，2 万行约 0.1ms 量级，没动。
