---
id: popups-open-documents
title: Quick Definition、参数信息等弹窗读没保存的文件
features: [M7]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/popups-open-documents
pr:
claimed: 2026-12-18
files: [src/index/service.rs, src/ui/file_editor/quick_definition.rs, src/ui/file_editor/parameter_info.rs, src/ui/file_editor/fixes.rs, src/ui/search_everywhere.rs]
---

## 要做什么

接着 #655 / #656：索引已经跟着没保存的文本走，跳转目标的行号是编辑器里的行号，但下面几处拿到目标后还读磁盘上的文件，
目标文件改过没保存时显示的内容和行对不上：

- Quick Definition（Ctrl+Shift+I）的定义片段；
- Parameter Info（Ctrl+P）和参数名提示（inlay）读声明的参数；
- Search Everywhere 的预览。

IntelliJ 读的都是 document。

## 进度
