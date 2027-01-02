---
id: crlf-line-endings
title: CRLF 文件在编辑器里改动后保持 CRLF，新文件按系统换行
features: 编辑器
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/crlf-line-endings
pr:
claimed: 2027-01-02
files: src/ui/file_editor.rs, vendor/gpui-base/src/input/base/state.rs, docs/FEATURES.md
---

## 要做什么

Windows（Wine）实测：在 CRLF 文件里按回车插入的是单个 LF，保存后文件变成混合换行。IntelliJ 的文档内部永远是 LF，保存时按文件检测到的换行符写回（`FileDocumentManagerImpl`），没有换行符的文件和模板生成的文件用系统默认（`CodeStyleSettings.getLineSeparator`，`FileTemplateUtil`）。Junction 照做。

## 进度
