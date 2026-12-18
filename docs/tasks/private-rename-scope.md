---
id: private-rename-scope
title: Rename 不改别的文件里同名的 private 成员，类里的属性解析到本类
features: [M7]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/private-rename-scope
pr: 654
claimed: 2026-12-18
files: [src/index/nav.rs, src/index/service.rs]
---

## 要做什么

接着 #653（Find Usages 里 private 声明只在本文件找）：
- Rename（Shift+F6）用同一套按名字全工程搜的结果，private 属性改名时会把别的文件里同名的 `.count` 一起改掉。照 IntelliJ 的使用范围，只改声明文件里的。
- 类里不带限定的属性（`count += 1`）Go to Declaration / Quick Documentation 列出本类的 `count` 和别的文件里同名的（Quick Doc 显示 “(+1 more)”）。
  IntelliJ 里类成员优先于别处同名的声明，只有本类的。

## 进度

- 2026-12-18：
  - service.rs 抽出 `private_to_file(index, root, decl_path, line, word, open)`（声明行有 `private` 的 Kotlin / Java 声明），Find Usages 和
    `rename_target` 共用；Rename 的出现位置只留声明文件里的。Rename 前本来就会保存所有编辑器，没保存的文本不是问题。
  - nav.rs `definitions`：不带限定、小写开头、不在类型位置的名字都按隐含的 `this` 找接收者（以前只对调用），类成员赢过别处同名的声明；
    不在声明它的类里时没有接收者候选，结果不变。单测 `an_unqualified_property_is_the_enclosing_class_member`。
  - Linux Xvfb 实测：Usages.kt 里 `count += 1` 上 Ctrl+Q 是 “property · Kotlin · Counter · Usages.kt”，没有 “(+1 more)”；
    `private var count` 上 Shift+F6 列出 4 处、1 个文件。
  - 没做：Kotlin private 类成员的范围按文件算，不是按类（IntelliJ 是类）；`internal` / 包可见的范围没区分。
