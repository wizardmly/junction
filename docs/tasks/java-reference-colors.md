---
id: java-reference-colors
title: "Java 里要查别的文件才知道的颜色"
features: 编辑器
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-reference-colors
pr: 761
claimed: 2026-12-25
files: [src/index/java_syntax/, src/index/java_reference_colors.rs, src/index/kotlin_reference_colors.rs, src/ui/file_editor/reference_colors.rs]
---

## 要做什么

docs/tasks/java-colors.md 只看当前文件。剩下的要用索引解析：

- 从别的文件里的父类继承来的字段（现在没有颜色）和静态方法（现在不是斜体）。
- `A::b` 里 `A` 在别的文件时，`b` 是不是静态方法。
- 按样子猜的：`Upper.call()`、`Upper.x`、`x.y`、`UPPER_CASE`，用索引确认。
- 重载：同名方法里有静态也有非静态时，按参数选。

和 docs/tasks/kotlin-reference-colors.md 用同一套后台计算，编辑后旧的颜色跟着文字移动，不能拖慢输入。

## 进度

### 2026-12-25

- 认领。
- **哪些名字要查**：`java_syntax/names.rs` 的 `Lookup::unsure()`，只给文件自己说不清的：没声明过的小写名字（`Kind::Field`）、没声明过或有静态也有非静态的方法（`Kind::Method`）、别的文件里的类的 `A::b`（`Kind::MethodOf`）、可能是注解的类（`Kind::Class`）。每个带着它外面的类，从里到外。
- **怎么查**：`index/java_reference_colors.rs`。按 Java 的规则从里到外、沿父类往上找第一个有这个名字的类（父类的 `private` 跳过，接口里的字段算静态）；同名方法有静态也有非静态时才走 Go to Declaration 选重载。同一个类里同一个名字只查一次。
- 编辑器那边和 Kotlin 同一套（`ui/file_editor/reference_colors.rs`），`CodeIndex::reference_colors` 按扩展名分。
- **和 Java 编译器核对**：IntelliJ 平台的 1248 个 Java 文件（java-psi-api、core-api、core-impl），编译器能解析的 122734 个名字，只看当前文件 99.80% 一致，现在 99.99%；剩下 12 个是编译器在缺库时选错了重载。按样子猜的（`Upper.call()`、`UPPER_CASE`）在这批文件里没有猜错的，没有另外查。
- **速度**：全部文件 1.1 秒，最慢的 0.05 秒。
- `overloads::modified` 只看名字前面同一条声明的修饰词：`static class A { int b; }` 写在一行时 `b` 以前被当成静态的。Kotlin 里用 Java 接口的常量也是斜体了。
- 跳转（4.3 万处）和补全（3333 处）的结果不变。Linux 实测，Windows 需真机验证。
