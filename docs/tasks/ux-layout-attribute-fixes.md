---
id: ux-layout-attribute-fixes
title: 布局属性检查的快速修复：Remove attribute、Insert required attribute
features: 19. Android 资源、M7 编辑器问题高亮
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-layout-attribute-fixes
pr: 618
claimed: 2026-12-17
files: src/domain/layout_inspections.rs, src/ui/file_editor/fixes.rs, src/ui/file_editor/problems.rs
---

## 要做什么

接着 ux-layout-attribute-inspections，给两项布局检查加上 Alt+Enter 的快速修复，照 IntelliJ：

- 未知的 `android:` 属性：`RemoveAttributeIntentionFix`，“Remove attribute android:foo”，删掉整个属性（独占一行时连行一起删），光标停在下一个属性上。
- 缺少 `layout_width` / `layout_height`：`InsertRequiredAttributeFix`，“Insert required attribute android:layout_height”，在最后一个属性后面插入 `android:layout_height=""`（属性各占一行时另起一行、同样缩进），光标放进引号里并弹出取值补全。

## 进度

- 2026-12-17：做完。
  - `src/domain/layout_inspections.rs`：`Finding` 加 `fix: Option<QuickFix>`，`QuickFix { edit: Intention, complete }`。`remove_attribute`（独占一行时删 `\n` 加整行，否则连前面的空白一起删；光标到下一个属性）、`insert_attribute`（最后一个属性独占一行时 `\n` 加同样缩进，否则一个空格；没有属性时接在标签名后）。`fixes_at(text, findings, offset)`：光标所在行的修复，盖住光标的排前面。
  - `src/ui/file_editor/problems.rs`：抽出 `in_layout` / `layout_sdk`，加 `layout_fixes`（同步再算一次检查；SDK 属性表这时已被后台检查读进缓存）。
  - `src/ui/file_editor/fixes.rs`：`Choice::LayoutFix`，应用后 `complete` 为真时 `trigger_completion`，接上值补全。
  - 坑：Xvfb 里用 xdotool 现打 `android:txet=` 会和补全弹窗抢键，实测改成先把测试文件写好再打开。
  - 剩下：`app:` 属性的未知检查、`<include>` / `<merge>` / `<fragment>` 的规则。
