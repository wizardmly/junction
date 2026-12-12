---
id: ux-xml-proper-indent-tags
title: 空行按 End / 缩进里按 Backspace 时 XML 多行开始标签后的“该有的缩进”算对
features: 编辑器 › 空行按 End、Unindent on Backspace
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-proper-indent-tags
pr: 533
claimed: 2026-12-12
files: vendor/gpui-base/src/input/base/state.rs
---

## 要做什么

“空行按 End 把光标放到缩进位置”和 Unindent on Backspace 用的“该有的缩进”（vendor `proper_indent`）只看上一行的缩进和括号，
不认 XML 属性分多行写的开始标签：`<View` 换行 `    android:id="@+id/a" />` 下面的空行按 End 会缩 4 格（应该和 `<View` 对齐，0 格）；
XML 续行缩进设成 8 时，`android:orientation="vertical">` 下面的子元素空行按 End 会缩 8 格（应该是 4）。Enter 已经按标签算对了（`markup_tag_indent`），这里照用。

## 进度

- 2026-12-12：做完。vendor `state.rs`：把 Enter 里按标签算缩进的那段抽成 `markup_enter_indent(rules, offset)`，`proper_indent` 对上面最近一行有文字的行，先问 `markup_enter_indent(rules, 那行行尾)`，有结果就用它代替“上一行缩进 + 括号”的近似（以 `</` 开头的行再少一级照旧）。End on blank line 和 Unindent on Backspace 都用 `proper_indent`，一起修好。
- Linux Xvfb 实测（XML 续行 8）：`android:orientation="vertical">` 下面的空行按 End → 缩 4（原来 8）；`<View` / `    android:id="@+id/a" />` 下面的空行按 End → 和 `<View` 对齐缩 4（原来 8）。
