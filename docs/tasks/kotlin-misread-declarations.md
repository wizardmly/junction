---
id: kotlin-misread-declarations
title: Kotlin：解析器读错的声明也进索引
features: 索引 / 跳转 / 补全
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/kotlin-misread-declarations
pr:
claimed: 2026-12-24
files: src/index/symbols.rs
---

## 要做什么

语法把几种写法的声明读成表达式或语法错误，它们连同成员就不在索引里，跳转、搜索、补全都找不到：

- `data object X { … }` 后面还有别的声明；
- `object X {`、`@A @B("") public interface X {`（标准库的 `TimeSource`）这样的声明，类体里的内容让语法更愿意读成中缀调用；
- 主构造函数另起一行、前面只有修饰符：`class X⏎internal constructor(…)`（okio 的 `ByteString`、标准库的 `ByteArray`）。

## 进度

### 2026-12-24

- 认领。
