---
id: ux-xml-app-attributes
title: 布局 XML 补全自定义 View 的 app: 属性（项目 declare-styleable）
features: 19. Android 资源、49. 编辑器基础操作
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-xml-app-attributes
pr: #614
claimed: 2026-12-17
files: src/domain/xml_value_completion.rs, src/ui/completion.rs
---

## 要做什么

照 Android Studio 的 `AndroidDomExtender`（res-auto 命名空间的属性来自项目里与类同名的 `declare-styleable`）：

- 布局里开始标签内补全属性名时，除了 `android:`，再列项目 `declare-styleable` 里的属性：标签的类名、它在项目里的父类名（沿索引的继承链）同名的 styleable，以及父标签的 `*_Layout` styleable。前缀用文件里声明 `http://schemas.android.com/apk/res-auto` 的那个（通常是 `app`）。
- 文件还没声明 res-auto 命名空间时，选中补全项顺便在根标签上加 `xmlns:app="http://schemas.android.com/apk/res-auto"`，和 AS 一样。
- `app:` 属性的值也有补全：枚举 / 标志、按格式列项目资源（属性信息从项目 attrs 里读）。

## 进度

- 2026-12-17：
  - `src/domain/xml_value_completion.rs`：`attribute_names` 的循环抽成 `named_attributes(site, groups, styleables, prefix, offset)`；新 `app_attribute_names`、`RES_AUTO`、`res_auto_prefix`、`xmlns_insertion`（跳过 `<?xml`、注释和 doctype 找根标签，插在最后一个 `xmlns` 属性后）。测试在 `mod app_tests`。
  - `src/ui/completion.rs`：`project_styleables`（资源表里 styleable 的声明文件逐个 `parse_styleables`，超过 512 KB 不读）、`project_class_chain`（索引里 `symbols_named` 的第一个父类，最多 10 层）；`app:` 补全项带 `additional_text_edits` 加命名空间声明（vendor 的 `insert_completion` 会应用在补全位置之前的附加编辑并修正光标）；值补全里 res-auto 前缀的属性从 `project_attr_formats` 取属性信息。
  - 没做：库里没进资源表的 styleable。
