---
id: perf-find-view-render
title: 性能：Find 工具窗口结果多时每帧不再整份复制、反复数数
features: "Find Usages / Find in Files"
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-find-view-render
pr: 437
claimed: 2026-12-09
files:
  - src/ui/find_view.rs
---

## 要做什么

Find 工具窗口每画一帧都把整份结果复制一遍（Find Usages 的 `Vec<Usage>`、Find in Files 的 `Vec<TextMatch>`，最多各 5000 条，每条带一行文字），`rows()` 还对每个分组、每个文件把全部结果再数一遍，每数一条都复制一次路径字符串。结果多时（几千条、几百个文件）滚动、悬停、选中都要重算这些。

## 进度

- 2026-12-09：`ui/find_view.rs` 的 `Content` 改成 `Usages(String, Rc<Vec<Usage>>)`、`Text { result: Rc<SearchResult> }`、`Items(Rc<Vec<FoundItem>>)`，`render` 只拿 `Rc` 不再复制整份结果。`rows()` 先一遍数好每组、每个（组，文件）的条数（以前每遇到新组 / 新文件就把全部结果再数一遍，结果 × 文件数），排除表转成借用的 `HashSet<(&str, u32)>`（`excluded_lines`），不再每条结果复制一次路径；Find in Files 按目录分组的键改成 `&str`。
- 实测（Xvfb，nowinandroid，临时计时 `render` 里从 `rows()` 到准备好数据这一段，没提交）：Find in Files 搜 `import`（3629 条，4076 行）悬停 / 滚动时每帧 1.4–3.1 ms → 0.6–1.0 ms。Find Usages `userData` 48 条，排除一行后分组计数 4 → 3，正常。
- 剩下：`rows()` 每帧仍重建一次（O(结果数)，0.6 ms 左右）；要再省得按标签页缓存行列表，在折叠、排除、换标签、换分组方式时失效。
