---
id: ux-find-action-all-keymap
title: Find Action 列出 Keymap 页的全部动作
features: [M9]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-find-action-all-keymap
pr: 647
claimed: 2026-12-18
files: [src/ui/workspace/menu.rs, src/ui/workspace/search.rs]
---

## 要做什么

IntelliJ 的 Find Action（Ctrl+Shift+A）能搜到 Keymap 里的所有动作。Junction 只列了 Editor Actions 组和设了缩写的动作，
Edit 菜单组（Copy Reference、Paste as Plain Text、Paste from History…）、Find 组（Next Occurrence of the Word at Caret）等都搜不到。
改成 Keymap 页的动作都列出来：工作区动作随时可用，编辑器动作要有打开的编辑器，只在特定视图里有效的（Commit、Log）不列；同名去重。

## 进度

- 2026-12-18：做完。
  - `workspace::menu::find_action_entries`：原来只把 Keymap 页 “Editor Actions” 组的动作加进 Find Action，现在遍历 `keymap::ENTRIES` 全部：`workspace::` 动作从工作区派发（没有编辑器也列），`commit_view::` / `git_log::` 只在各自视图里有效，不列，其余（editing / file_editor / input / breakpoints 等）要有打开的编辑器，先聚焦它再派发。名字用 `Entry::search_name`，分组去掉 `Main Menu/`、`/` 换成 ` | `；和已有条目同名的不加，ENTRIES 里重名的只留第一个。
  - `workspace::search::action_entries` 末尾 “有缩写的 keymap 动作” 那段删掉了，上面已经全覆盖（缩写匹配在 search_everywhere 里按名字查，不受影响）。
  - 核对了 FEATURES.md 里写 “Find Action 里也有” 的行：Paste as Plain Text、Paste from History…、Word at Caret 等以前其实搜不到，现在能搜到；Copy Reference 那行改了说明。
  - Linux Xvfb 实测：“copy reference”（回车后执行，提示 `Reference to 'demo.data.Repo#load' has been copied.`）、“paste as plain”、“word at caret”、“commit”（Commit / Commit… 各一条，不重复）；没打开编辑器时 Copy Reference 不出现。
  - 没做：IntelliJ 会把当前不可用的动作列出来并置灰，Junction 是不列。
