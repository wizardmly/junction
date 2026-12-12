---
id: sec33-reformat-rest-75
title: Reformat：Java 的 Extends / implements list 换行
features: 第 33 节
status: done
owner: Codex / Jake
branch: task/sec33-reformat-rest-75
pr: 556
claimed: 2026-12-13
files: src/domain/reformat.rs, src/ui/settings_dialog.rs
---

## 要做什么

Settings › Code Style › Java › Wrapping and Braces 目前跳过了 Extends / implements list。对照 IntelliJ 的 EXTENDS_LIST_WRAP，接通已有的 `Wrapping::extends`，支持四种换行方式，核对与 Extends keyword 和 Align when multiline 的组合。只处理 Java 声明里的列表，泛型类型参数的上界、类型实参里的逗号和注释不能被误拆。

补充短行、超长行、泛型和二次格式化的单元测试。按 HANDOFF.md 第 6.4 节用 Signal 最大的 60 个 Kotlin 文件和 60 个含 `@param` 的 Java 文件跑 `corpus`，对比默认输出并验证开启选项后第二次格式化不再变化。

## 进度

- 2026-12-13：从第 74 批拆出。Java 已有 Extends keyword 和对齐选项，列表换行目前仅 Kotlin 接入。
- 2026-12-13：对照 IntelliJ 的 JavaFormatterUtil、ExtendsListBlock 和 ExtendsListWrapping 三组样例。Java 页复用 Wrapping::extends 的原有配置位。java_supertype_break 先处理关键字，再在顶层逗号后拆分列表。第一项仍跟关键字，后续项可按首项对齐。覆盖 extends、implements、permits、泛型上界、通配符、record、注释、已有换行、选区和二次格式化。未新增依赖或配置位。
- 2026-12-13：Windows 本地构建通过，独立格式化模块 128 项测试通过。[设置截图](../screenshots/java-extends-list.jpg)。Wrap always 保存并重新打开后，LF 示例 Foo 的四个父接口经 Ctrl+Alt+L 排为四行，后三行缩进 8 个空格，第二次提示 No lines changed。混合行尾的重复提示另记 [sec33-reformat-crlf](sec33-reformat-crlf.md)。
- 2026-12-13：按 HANDOFF.md 第 6.4 节，在 Signal-Android a012ce59ad3838d4fa90c0e899cf4c59774abb6f 最大的 60 个 Kotlin 文件及 60 个含 @param 的 Java 文件跑 corpus。默认结果与第 74 批逐字节相同。与默认相比，Wrap if long 改动 2 个文件（+4/-2），Chop down if long 改动 2 个（+6/-2），Wrap always 改动 3 个（+8/-3）。四组各 120 个文件二次格式化均为 0 行变化。
