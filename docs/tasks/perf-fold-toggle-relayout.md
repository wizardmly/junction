---
id: perf-fold-toggle-relayout
title: 光标进出折叠行时不再把全文件的折叠重新排版
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-fold-toggle-relayout
pr: 630
claimed: 2026-12-17
files: [vendor/gpui-base/src/input/base/inline_tokens.rs]
---

## 要做什么

字符串引用折叠在光标所在行展开，离开再折上。每次折叠集合变了，vendor 的 `set_display_folds` 把内联标记的排版缓存整个丢掉（`token_layout_cache = None`），下一帧 `measure_tokens` 把全文件的折叠重新排版。17500 行、2500 处 `@string/title` 的布局 XML 里，跳转或上下移动光标进出折叠行时会卡一帧 55–62ms。

折叠的宽度和位置无关：保留已量的宽度，只让位置和行宽重算。

## 进度

- 2026-12-17：`InputBaseState::set_display_folds`（`vendor/gpui-base/src/input/base/inline_tokens.rs`）折叠集合变了时不再清掉 `token_layout_cache`：把缓存的 `revision` 设成 `u64::MAX`，让下一帧 `measure_tokens` 重算位置、`metrics` 和不换行时的行宽；已量的宽度（按 `InlineToken` 存）照用，只有新出现、没量过的折叠和看得见的才排版。传给 display map 的 inline metrics 也不再先清空，而是用新折叠集合和已有宽度算好（原来清空后到下一帧之间所有折叠宽度为 0）。
  - 实测（Xvfb，`big.xml` 17506 行、2500 处 `@string/title`，给 `measure_tokens` 临时加计时）：跳到 7000 行后往下移、再跳到 7004 行 / 300 行，折叠展开或折上那一帧从 55.8ms、62.1ms 降到 3.0ms、3.0ms，其余帧约 0.25ms 不变。
  - Xvfb 截图：光标在 291 行时这一行显示 `"@string/title"`，298 行显示 `"Title"`；移到 298 行后两行对调，折叠框位置正确。
  - `cargo test` 全过；vendor 单测与 master 相同（8 个已有失败）。
