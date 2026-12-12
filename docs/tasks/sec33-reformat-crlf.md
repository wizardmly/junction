---
id: sec33-reformat-crlf
title: Reformat Code 保留 Windows 行尾，避免反复报告同一行变化
features: 第 33 节
status: done
owner: Codex / Jake
branch: task/sec33-reformat-crlf
pr: 570
claimed: 2026-12-13
files: src/ui/file_editor.rs, src/domain/line_edit.rs
---

## 要做什么

编辑器 Ctrl+Alt+L 格式化时保持文件的换行风格，避免把 CRLF 从中间切开。验证只改动代码、不引入混合行尾，第二次应提示 No lines changed。覆盖纯 LF、纯 CRLF、混合行尾、选区和多字节字符。核对保存结果和单步撤销。

## 进度

- 2026-12-13：第 75 批 Windows 实测发现。以 `public interface Foo extends Bar1,\n        Bar2,\n        Bar3,\n        Bar5 {\n}\r\n` 为例，编辑器反复提示 Formatted 1 line，Ctrl+S 后哈希不变。对照纯 LF 输入第二次提示 No lines changed。优先检查 FileEditor::run_reformat 求最小替换范围时是否只选中 CRLF 的一半。
- 2026-12-13：定位到编辑器按公共后缀计算替换范围时只选中了 CR，输入控件会自动避开 CRLF 中间的边界。对照 IntelliJ 的 FileDocumentManagerImpl，编辑器入口先按原文计算选区行号、光标行和列，再由 ReformatSeparators::normalize 转成 LF。对比、格式化和行数提示都用 LF。ReformatSeparators::edit 在输出时还原实际字节范围、行尾和光标，仍只执行一次替换。新增行使用文件第一个行尾，混合文件中替换段内已有的行尾按原顺序复用，未改动的首尾不重写。
- 2026-12-13：Windows 构建无新增警告，GNU 工具链配合 LLD 全量 1031 通过、24 忽略、0 失败。3 项新增回归覆盖原始复现文本、纯 LF / CRLF、选区外字节、UTF-8 光标、插入删除整行及逆向还原。临时穷举短文本和光标位置共 48828 组通过。原始问题在 Windows 桌面复现，修复后用编辑器实际调用的纯函数验证输出与逆操作，未在桌面复测保存和 Ctrl+Z。本任务仅涉及编辑器 Reformat Code，批量文件清理不在本次改动内。
