---
id: java-unfinished-statements
title: Java、Kotlin 有没写完的语句时整个类解析不出来
features: 编辑器 › 代码补全、Structure
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/java-unfinished-statements
pr:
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
