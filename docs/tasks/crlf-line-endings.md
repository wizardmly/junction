---
id: crlf-line-endings
title: CRLF 文件在编辑器里改动后保持 CRLF，新文件按系统换行
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/crlf-line-endings
pr: 953
claimed: 2027-01-02
files: src/domain/line_edit.rs, src/ui/file_editor.rs, src/ui/file_editor/, src/ui/new_file_dialog.rs, src/infra/project_files.rs, src/infra/res_files.rs, vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

Windows（Wine）实测：在 CRLF 文件里按回车插入的是单个 LF，保存后文件变成混合换行。IntelliJ 的文档内部永远是 LF，保存时按文件检测到的换行符写回（`FileDocumentManagerImpl`），没有换行符的文件和模板生成的文件用系统默认（`CodeStyleSettings.getLineSeparator`，`FileTemplateUtil`）。Junction 照做。

## 进度

- 2027-01-02：做完。`FileEditor::new` / `take_from_disk` 读进来就转成 LF（`line_edit::into_lf`），`TextFormat::crlf` 记文件的换行符，`save_now` 用 `line_edit::with_separators` 写回；`knows` / `disk_conflict` 按转换后的内容比较。`DiskFiles::write`（重构写别的文件）、快速修复、新建文件 / 测试类、资源文件按“已有文件保持原样，新文件用 `SYSTEM_CRLF`”写。
- 坑：给 git 的编辑器文字（`blame --contents`、`diff::stage_lines`）要先转回文件的换行符，否则 `core.autocrlf=false` 且仓库里是 CRLF 时整个文件都算改过。以后新增“把编辑器文字交给磁盘或 git”的地方也要这样做。
- 实测：Linux Xvfb（回车、外部改动、改动标记、Annotate），Windows（Wine：回车、单行文件回车、粘贴 CRLF 剪贴板、新建 Kotlin 类）。
- 没做：状态栏换行符切换（Change Line Separator）、Code Style 里的 Line separator 设置、复制到剪贴板时转 CRLF。
