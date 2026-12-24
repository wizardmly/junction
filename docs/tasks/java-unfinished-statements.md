---
id: java-unfinished-statements
title: Java、Kotlin 有没写完的语句时整个类解析不出来
features: 编辑器 › 代码补全、Structure
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-unfinished-statements
pr: 754
claimed: 2026-12-24
files:
  - src/index/broken_bodies.rs
  - src/index/symbols.rs
---

## 要做什么

- 方法体里有一条语句没写分号，下一行又只写了一个词时，tree-sitter-java 认不出外面的类：

  ```java
  class Semi {
      void refresh() {}
      static void help() {}
      void run(Semi semi) {
          Runnable r;
          r = () -> refresh()
          Semi
      }
  }
  ```

  `symbols::extract` 只得到没有类的 `refresh`、`help`，`Semi`、`run` 都没了。自动保存后索引也变成这样，`Semi.` 后面什么也列不出来，直到语句写完并再次保存。
- IntelliJ 的解析器对每条语句单独恢复，类和其他成员不受影响。可以照 `kotlin_reread` 的做法：根节点有错误时，把没写完的语句补上分号或涂成空格再解析一次。

## 进度

### 2026-12-24

- 认领。
- 先量了问题有多大（真实文件里随机改一处）：Kotlin 也一样严重，所以两种语言一起修。原来丢声明的文件：Java 语句 `foo.bar(` 53%、没写右引号 94%、漏分号又另起一个词 40%；Java 成员 `private String x =` 94%、`void foo(` 87%；Kotlin 语句 `foo.let { it.` 62%；Kotlin 成员 `val` 60%、`val x =` 94%、`val x = foo(` 97%。做完后多数在 1% 上下，最高的是漏分号又另起一个词 6%、Kotlin `foo.let { it.` 3%。
- 新模块 `src/index/broken_bodies.rs`，由 `symbols::recovered` 先调用（原来按 ERROR 行涂空的循环接在后面）：
  - `pieces` 不靠解析树，按关键字、括号和缩进在文本里找出文件和类里的声明：`Body`（函数体、初始化块、lambda）、`Declaration`（没有体的）、`Unclosed`（体没有 `}`，下一个声明就开始了）。`body_end` 先认括号配对，对不上时认缩进和开头一样的 `}`。
  - 树里已经好好的（`Sound`、`in_tree`、`kept_apart`）跳过；其余单独解析，解析不过才改：`repaired` 从最里面的块开始涂空一两行，不行才涂空整块；`finished` 依次试去掉末尾的 `=` `.` `:`、去掉初始化部分、整个涂空。Java 需要的 `;` 写在后面的空格上。所有位置不变。
  - `cut_short`：Kotlin 语法会把下一个声明的 `fun` 当成名字（`val x:` 换行 `fun f()`），树里没有错误，所以按行尾另查一遍。`symbols::misses` 合并了这两个条件，`extract`、`member_texts`、`completion_texts` 都用它。
  - `extract` 选结果时不再只比个数：被吞掉的代码会变成一堆假字段、假方法。只要涂空的行里最多少一个类 / 函数就用恢复后的。
- 坑：ERROR 节点可能直接挂着整个文件的 token，在里面按位置找节点很慢，所以先用 `Sound` 收集没有错误的最大节点再二分。
- 核对：`cargo test` 1329 过；跳转 43175 处不变；补全 3333 处变 3 处（同一个 Java 文件）；nowinandroid 索引耗时不变，9800 行的文件有没写完的代码时 `extract` 65 → 83 ms。
- 没做：Java 可变参数前的注解（`Object @NotNull ... args`）tree-sitter-java 认不了，含这种写法的文件恢复得差一些；语法错误波浪线仍按原来的树画；`Half().` 在类外面也列出 Kotlin 的 private 属性（原有问题）。
