---
id: ux-xml-attribute-indent
title: XML 开始标签的属性分多行写时，回车按 Android 风格缩进
features: docs/FEATURES.md 第 49 节
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-attribute-indent
pr: 512
claimed: 2026-12-11
files: vendor/gpui-base/src/input/editor/language_config.rs, vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

Android 布局文件的写法是属性各占一行、比标签多缩进一级：

    <LinearLayout
        android:layout_width="match_parent"
        android:orientation="vertical">

        <TextView
            android:text="@string/a" />

    </LinearLayout>

现在的缩进规则只看当前行：在 `<LinearLayout` 后回车不缩进；在 `/>` 结尾的属性行后回车，下一行停在属性那一级，而不是和 `<TextView` 对齐。要按 Android Studio 的 XML 风格（属性不对齐、续行缩进 4）处理。

## 进度

- 2026-12-11：
  - vendor `LanguageConfig::markup_enter_anchor(before)`：从光标前的文本里找最后一个 `<`（必须是开始标签，跳过结束标签、注释），按引号外的第一个 `>` 判断光标在属性里还是刚写完标签。属性里：锚到标签那行、多缩一级；标签跨行且以 `>` 结尾：多缩一级；以 `/>` 或 HTML 空元素结尾：和标签对齐。标签在一行内、`>` 后还有内容时返回 None，交给原来的按行规则。
  - vendor `InputState::markup_tag_indent` / `push_indent_unit`：`indent_of_next_line_at` 里先走这条；`enter()` 里多行开始标签的 `>|</a>` 也拆成三行，结束标签回到标签那一级。向上最多看 200 行。
  - 测试：vendor `test_enter_in_start_tag_spanning_lines`、`markup_indents_after_an_open_start_tag` 里的断言；Xvfb 里敲出 Android 布局的典型写法，缩进和 Android Studio 一致。
  - 剩下：续行缩进用的是缩进大小，没读 Code Style 里 XML 的 Continuation indent（两者默认都是 4）；IntelliJ 默认风格的“属性对齐到第一个属性”没做（Android Studio 不用）。
