---
id: completion-implicit-receivers
title: 补全列出继承来的成员和 lambda 接收者的成员
features: [代码补全]
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/completion-implicit-receivers
pr: 734
claimed: 2026-12-23
files: [src/index/implicit_receivers.rs, src/index/kotlin_types.rs, src/index/nav.rs, src/index/overloads.rs, src/infra/index_code_model.rs, src/usecase/complete_code.rs, src/domain/completion.rs]
---

## 要做什么

- 不带 `x.` 直接输入时，只列本文件的成员和顶层声明：父类（写在别的文件或库里）的成员不在补全里，`flow { }`、`buildString { }`、`LazyColumn { }`、`with(x) { }` 里接收者的成员也不在。IntelliJ 都列。
- 推出代码所在位置的所有隐式接收者（由内到外：lambda 的接收者、扩展函数的接收者、匿名对象、所在的类），补全列出它们的成员和适用的扩展；Go to Declaration 和类型推断用同一份。
- Java 同样列继承来的成员。

## 进度

### 2026-12-23

- 认领。
- 新文件 `src/index/implicit_receivers.rs`：`at` 由内到外给出所有隐式接收者（`Receiver { ty, class }`），`classes` 给出按查找顺序排好的类，`known` 说明周围的 lambda 是不是都认识，`expected` 判断光标处能不能直接写成员名。伴生对象里、Java 静态方法里没有外层类的 `this`。
- lambda 的接收者由 `kotlin_types.rs` 的 `Infer::lambda_receiver` 推：找到被调函数，读参数的函数类型（`FunctionType.receiver`），代入类型实参；结果在一次查询里缓存。
- `nav::definitions`、`Infer::callee`、`overloads::receiver_types` 都改用这份接收者；原来的 `nav::scope_receiver`（只认 with / apply / run）和 `lambda_calls` 删掉了。
- 补全：`CodeModel::implicit_members`，新的排序层 `Scope::BaseMember` / `ThisExtension` / `BaseThisExtension`。`describe` 现在会去掉够不着的声明（`out_of_reach`），`completion_texts` 里也有类型的可见性（`is_type`）。
- 顺带修好：`else -> abs(x)`、`{ x -> f(x) }` 里箭头后面的名字被当成类型（`used_as_type`），挑不了重载；顶层函数的重载在补全里只剩一个。
- nowinandroid 上 10143 个调用和成员名，和改之前比 44 处结果变了，都看过：除一处外更准；`append(BuildConfig.X)` 参数类型不知道，从 3 个（都不对）变成 10 个重载。总时间不变（约 11 秒，最慢 0.11 秒）。
- 补全耗时（release，小项目 + 标准库和协程源码）：首次 50 毫秒左右，之后 1 到 40 毫秒。
- 没做：`@DslMarker`；父类型成员的泛型代入（`send(element: E)`，`extensions::direct_supers` 对一般的泛型类不代入）；在 Windows 上手动试。
