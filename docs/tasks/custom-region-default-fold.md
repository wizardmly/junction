---
id: custom-region-default-fold
title: 自定义折叠区域按 defaultstate="collapsed" 和设置默认折起
features: [自定义折叠区域, 默认折叠]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/custom-region-default-fold
pr: 695
claimed: 2026-12-19
files: [vendor/gpui-base/src/input/editor/display_map/custom_folding.rs, src/ui/file_editor.rs, src/settings.rs, src/ui/settings_dialog.rs]
---

## 要做什么

IntelliJ 的 `CustomFoldingBuilder.isCollapsedByDefault` 交给 provider：`NetBeansCustomFoldingProvider` 在开头注释匹配 `.*defaultstate\s*=\s*"collapsed".*` 时折起，两种 provider 都还看 `CodeFoldingSettings.COLLAPSE_CUSTOM_FOLDING_REGIONS`（Settings › Code Folding › Fold by default › “Custom folding regions”，默认关，`BaseCodeFoldingOptionsProvider`）。Junction 的自定义区域（#689）打开时都是展开的。

## 进度

### 2026-12-19

- 认领。
- 做完。vendor 加 `custom_regions_folded_by_default(text, all)`（文本里没有 region / editor-fold 时直接返回空，不建 Rope）和 `collapsed_state`，从 gpui-base / gpui-component 的 input 导出；`FileEditor` 打开文件时把它的结果并进 `fold_by_default` 的行（和 File header / Imports 一样，等折叠范围算出来再折）。
- 设置 `diff_fold_custom_regions`（`fold_custom_regions`，默认 false），Code Folding 页 Imports 下面一行 “Custom folding regions”，搜索词也加了。IntelliJ 在 Imports 和它之间还有 Documentation comments、Method bodies，Junction 没有这两项。
- 单测 `editor_folds_marked_collapsed_start_folded`；Linux Xvfb 实测：Kotlin 文件里 `defaultstate="collapsed" desc="Fields"` 的区域打开就折成 `Fields`，另外两个区域展开。
