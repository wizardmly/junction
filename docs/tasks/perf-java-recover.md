---
id: perf-java-recover
title: 大的 Java 文件里打到一半的行不再整个从头解析
features: 代码补全、大文件里打字
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/perf-java-recover
claimed: 2026-12-26
pr: 793
files: src/index/symbols.rs（recovered / parse_blanked）
---

## 要做什么

6000 行的 Java 文件（EditorImpl.java）里打字，只要当前行还没打完（`foo("x`、`if (a.b(c`、`y.`），补全取本文件声明时 `symbols::recovered` 就把整个文件从头解析一到几遍，每遍约 20 ms。

## 进度

### 2026-12-26

- `recovered` 里抹掉几行后的重新解析改走 `parse_blanked`：Java 从手上的语法树增量解析（约 3 ms），增量结果里还有 ERROR 节点时仍从头解析（两种解析的错误恢复会不一样）。Kotlin 的树可能是改写过文字再解析的，照旧从头解析。
- 验证：IntelliJ 的 1248 个 Java 文件插入 11 种没写完的行、共 30050 次，收集到的声明和改动前逐条相同。一开始只要“没有超过 3 行的 ERROR”就用增量结果，有 123 处声明变少，所以收紧到没有任何 ERROR 节点。
- 实测（release，EditorImpl.java 6094 行，方法体里）：`foo("some wor` 30 ms → 15 ms，`if (a.b(c` 22 → 11 ms，`x = y.` 14 → 7 ms；`this.ge` 基本不变（约 4.5 → 5 ms，多一次增量解析）。
- 坑：tree-sitter 的 `InputEdit` 按行给（抹掉只改字节不改长度，位置都不变）。
- 剩下（没有另建任务）：Kotlin 大文件同样从头解析；每次解析后仍要把整棵树的声明收集两遍（各约 4 ms）；出错行离得远、第一遍抹掉后仍有 ERROR 时还是要从头解析。
