---
id: ux-keymap-mouse-abbrev-quicklists
title: Keymap 页的 Add Abbreviation 与 Find Action 缩写匹配
features: [Keymap 页]
status: done
owner: Codex / Jake
branch: task/ux-keymap-mouse-abbrev-quicklists
pr: 563
claimed: 2026-12-13
files: [src/domain/keymap.rs, src/ui/keymap.rs, src/ui/keymap_page.rs, src/ui/workspace/search.rs, src/ui/search_everywhere.rs]
---

## 要做什么

接着 [ux-keymap-settings](ux-keymap-settings.md)（PR 399）做。给动作添加或移除可在 Find Action 中查询的缩写。其余工作拆到以下任务。

- [Keymap 的鼠标快捷键](ux-keymap-mouse-shortcuts.md)
- [设置中管理 Quick Lists 并在 Keymap 里绑定](ux-keymap-quick-lists.md)
- [核对 Android Studio 自有动作和工具窗口默认按键](ux-keymap-android-defaults.md)

## 进度

- 2026-12-13：本次只做 Add Abbreviation、移除缩写、持久化和 Find Action / Actions 匹配。鼠标快捷键、Quick Lists、AS 自有动作及工具窗口按键另拆任务。
- 2026-12-13：照 IntelliJ 的 KeymapPanelUi、AbbreviationManagerImpl 和 ActionAsyncProvider。KeymapSettings 按动作 id 保存全局缩写，兼容旧 keymaps.conf。KeymapPage 右键 Add Abbreviation、Remove Abbreviation，Apply / OK 才写盘。无需复制预设。Find Action / Actions 精确匹配，支持一个缩写对应多个动作，保留名称和同义词搜索。补入原来未列出且有缩写的已注册动作，编辑器动作仍需要打开文件。
- 2026-12-13：Windows 本地构建和 12 项相关测试通过。合入 #554 后全量测试 1027 通过、23 忽略、0 失败（GNU 工具链配合 LLD）。用独立配置为 Reformat Code 添加 fmtj，回车返回设置页，[菜单](../screenshots/keymap-abbreviation.jpg) 同时显示原按键和移除入口。保存后 keymaps.conf 多出 abbreviation.ReformatCode=fmtj。Ctrl+Shift+A 被飞书热键拦截，搜索和移除用自动化测试覆盖。
