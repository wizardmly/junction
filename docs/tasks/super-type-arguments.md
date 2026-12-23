---
id: super-type-arguments
title: 继承泛型父类型时，成员的类型代入实际类型
features: [代码补全, 类型推断]
status: claimed
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/super-type-arguments
pr:
claimed: 2026-12-23
files: [src/index/super_types.rs, src/index/extensions.rs, src/index/kotlin_types.rs]
---

## 要做什么

- 索引里的父类型只有名字（`class TopicDao : BaseDao<Topic>` 只记 `BaseDao`），所以 `topicDao.load()` 推不出 `Topic`，后面的 `.` 补全和 Ctrl+B 都断掉；`channelFlow<Int> { }` 里 `send(element: E)` 也没代入成 `Int`。
- 从声明处读出父类型的类型实参，逐层代入，补全、类型推断、重载选择共用。

## 进度

### 2026-12-23

- 认领。
