---
id: ux-xml-theme-attr-completion
title: XML 属性值里 `?` 后补全主题属性（?attr/、?android:attr/）
features: 19. Android 资源、49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-theme-attr-completion
pr: #613
claimed: 2026-12-17
files: src/domain/xml_value_completion.rs, src/ui/completion.rs
---

## 要做什么

照 Android Studio 的 `ResourceReferenceConverter`：XML 属性值以 `?` 开头时补全主题属性：

- 项目（和已读入的库）里的 `<attr>` 写成 `?attr/name`，框架 `attrs.xml` 里的写成 `?android:attr/name`；输了 `?android:` 就只列框架的，输了 `?attr/` 就只列项目的。
- 只输属性名的一部分（`?colorP`）也能匹配。
- 框架属性按格式过滤：和当前属性的格式有交集、或者是 `reference`、或者没写格式的才列（`android:textColor="?` 不列 dimension 属性）。
- 输入 `?` 自动弹出。

## 进度

- 2026-12-17：
  - `src/domain/xml_value_completion.rs`：`theme_attributes(site, info, project, framework, offset)`，项目属性和框架属性都按 `fits`（格式有交集 / `reference` / 未知）过滤，名字匹配时减 1 分。测试 `completes_theme_attributes`。
  - `src/ui/completion.rs`：值补全分支里 `?` 开头时调用它，排序后截到 300 个；`project_attr_formats` 从声明文件 `parse_attrs` 取项目属性的格式（每个文件只解析一次，超过 512 KB 不读）；值补全的高亮只在标签以输入开头时给；XML 补全触发字符加了 `?`。
  - 没做：库（AAR）里没进资源表的属性；按主题实际定义过滤（AS 也不按主题过滤）。
