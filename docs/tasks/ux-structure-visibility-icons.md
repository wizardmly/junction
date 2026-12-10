---
id: ux-structure-visibility-icons
title: 体验：Structure 工具窗口和 File Structure 弹窗的可见性图标
features: Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08）；File Structure（Ctrl+F12）
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/ux-structure-visibility-icons
pr: 466
claimed: 2026-12-10
files: src/domain/structure_order.rs, src/ui/structure_view.rs, src/ui/navigate.rs, src/ui/workspace/navigation.rs, src/index/service.rs
---

## 要做什么

IntelliJ 的结构树元素图标带可见性（`PsiTreeElementBase.getIcon` 要 `ICON_FLAG_VISIBILITY`，图标是 RowIcon：元素图标后面跟 public / protected / 包内 / private 小图标；Kotlin 的 `KotlinIconProvider.getVisibilityIcon`：internal 用包内图标，没写修饰词就是 public）。Junction 的 Structure 工具窗口和 File Structure 弹窗都没有。

- Kotlin / Java 的声明后面画可见性图标（复用 `as_icons::VISIBILITY_*`）；
- 顺带修 Java 接口成员、枚举常量没写修饰词时被当成包内可见（影响 By Visibility 排序、Non-public 过滤和继承成员）。

## 进度

- 2026-12-10：做完。`domain::structure_order`：`Visibility`（Public / Protected / Package / Private）、`visibility(kotlin, access)`（Kotlin 的 2 = internal 用 Package）、`member_access(kotlin, line, name, implicitly_public)`（Java 接口成员、枚举常量没写修饰词算 public），`Node` 加 `visibility`；测试 `interface_members_are_public_and_icons_follow_the_language`。`ui::navigate::visibility_icon` 把它换成 `as_icons::VISIBILITY_*`；File Structure 弹窗在元素图标后面留一列画它，Structure 工具窗口的 `Node::visibility` 同样。`CodeIndex::inherited_members` 判断声明它的超类型是不是接口，接口成员按 public 算（原来按包内算，File Structure 和 Non-public 过滤会出错）。
- Linux 实测只测了 Kotlin（nowinandroid 没有 Java 文件），Java 的规则由单元测试覆盖。
