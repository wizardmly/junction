---
id: ux-xml-attribute-indent
title: XML 开始标签的属性分多行写时，回车按 Android 风格缩进
features: docs/FEATURES.md 第 49 节
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-attribute-indent
pr:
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
