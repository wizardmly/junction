---
id: template-select-all-home-end
title: 原地改名和 Live Template 里 Ctrl+A、Home、End 只管当前这一处
features: 29. Live Templates / 改名
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/template-select-all-home-end
pr: 747
claimed: 2026-12-24
files: src/ui/file_editor/templates.rs, src/domain/live_templates.rs
---

## 要做什么

原地改名（Shift+F6）或填 Live Template 时按 Ctrl+A，现在选中整个文件，接着打字会把文件内容全部替换掉。IntelliJ 只选中当前这一处（`SelectAllHandler`）；光标在当前这一处里时，Home / End（带 Shift 也一样）停在它的开头 / 结尾，已经在那儿再按才到行首 / 行尾（`TemplateLineStartEndHandler`）。

## 进度

### 2026-12-24

- 认领。
- `live_templates::Session::around` / `edge` 给出当前变量的范围和 Home / End 的去处；`templates.rs` 的 `template_select_all` / `template_line_edge` 处理，`file_editor.rs` 里先于输入框接住 5 个动作。原地改名、原地 Introduce Variable 都走模板，所以一起修好。
- 当前变量只算主要的那一处（改名时是光标所在的），光标点到别的副本里时照常，和 IntelliJ 一样。
