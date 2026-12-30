---
id: create-variable-from-usage
title: Kotlin 里对找不到的名字按 Alt+Enter 生成局部变量 / 参数 / 属性
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/create-variable-from-usage
pr: 886
claimed: 2026-12-30
files: [src/domain/create_function.rs, src/index/create_variable.rs, src/index/create_function.rs, src/ui/file_editor/fixes.rs]
---

## 要做什么

AS 里在找不到的变量名上 Alt+Enter 有 “Create local variable 'x'”、“Create parameter 'x'”、“Create property 'x'”（带接收者时是成员 / 扩展属性），Junction 只有函数版本（#885）。照 Kotlin 插件 `createFromUsage/createVariable` 的测试用例做。

## 进度

- 2026-12-30：做完。`index::create_variable::candidates` 和函数版本共用 `index::create_function` 的类型推断、类定位和跨文件写入（结构改名为 `FromUsage`，类成员用 `Declared::Function` / `Declared::Property`）。没做：就地模板、改已有调用、单行 lambda / 表达式体里的局部变量。下一步可以做 Create class from usage。
