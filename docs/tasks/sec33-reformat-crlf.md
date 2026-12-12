---
id: sec33-reformat-crlf
title: Reformat Code 保留 Windows 行尾，避免反复报告同一行变化
features: 第 33 节
status: claimed
owner: Codex / Jake
branch: task/sec33-reformat-crlf
pr:
claimed: 2026-12-13
files: src/ui/file_editor.rs, src/domain/line_edit.rs
---

## 要做什么

编辑器 Ctrl+Alt+L 格式化时保持文件的换行风格，避免把 CRLF 从中间切开。验证只改动代码、不引入混合行尾，第二次应提示 No lines changed。覆盖纯 LF、纯 CRLF、混合行尾、选区和多字节字符。核对保存结果和单步撤销。

## 进度

- 2026-12-13：第 75 批 Windows 实测发现。以 `public interface Foo extends Bar1,\n        Bar2,\n        Bar3,\n        Bar5 {\n}\r\n` 为例，编辑器反复提示 Formatted 1 line，Ctrl+S 后哈希不变。对照纯 LF 输入第二次提示 No lines changed。优先检查 FileEditor::run_reformat 求最小替换范围时是否只选中 CRLF 的一半。
