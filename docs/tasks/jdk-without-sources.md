---
id: jdk-without-sources
title: 没有源码时也能索引 JDK 和 Android SDK，并分清 JDK 和 Kotlin 同名的类
features: 编辑器 / 导航（Go to Declaration）、External Libraries、反编译
status: done
owner: Claude（项目线程）/ 替 Megan 干活
branch: task/jdk-without-sources
pr: 738
claimed: 2026-12-23
files: src/domain/jimage.rs, src/domain/class_stub.rs, src/domain/name_suggestions.rs, src/index/libraries.rs, src/index/java_interop.rs, src/index/nav.rs, src/infra/index_code_model.rs, src/domain/completion.rs
---

## 要做什么

- JDK 没有 `src.zip`、Android SDK 没有装 `sources` 时，它们的类完全不在索引里：`list.` 没有补全，Ctrl+B 到不了 `String`。IntelliJ 直接读 class 文件，这里也从 `lib/modules` / `rt.jar` / `android.jar` 生成存根。
- 存根和 IntelliJ 反编译出来的一样写 `default`、`throws`、`@Deprecated` 和参数名。
- JDK 在索引里时，Java 的 `String` 和 Kotlin 的 `String` 分开：各语言只去自己的那个。

## 进度

### 2026-12-23

- 认领。
- `domain/jimage.rs`（`Image`）读 JDK 9 起的 `lib/modules`，包括 `jlink --compress` 过的 zip 层；`compact-cp` 层不支持，读不出时就没有存根。
- `index/libraries.rs`：`jdk()` 先找有 `src.zip` 的 JDK，都没有时用第一个有 class 文件的（`jdk_classes`），不含桌面包（`java.awt` / `javax.swing`）；`compiled_platform` 读 `android.jar`。存根和 Gradle 库的存根共用 `stubs()`，格式版本号改成 6，旧的会重新生成。
- `domain/class_stub.rs` 读 `MethodParameters`、`LocalVariableTable`、`Exceptions`、`Deprecated`；没有参数名时用 `name_suggestions::compiled_parameter`。
- `index/java_interop.rs`：`foreign` / `Seen` 决定 JDK 和 Kotlin 同名的类用哪一个（跳转和补全）；`Use::reaches` 决定库里的一个声明能不能被这个名字指到；`is_prose`、`is_modifier` 去掉字符串、注释和修饰词。
- 补全：重写的方法参数名不同时不再列两次（`parameter_types` 也认 Java 的写法）。
- 对比（JDK 在索引里时，每个名字按一次 Ctrl+B）：IntelliJ 的 1248 个 Java 文件 33031 个名字，给出多个候选的 1726 → 437；nowinandroid 10143 个名字，842 → 501，用时 12.2 秒 → 11.2 秒。
- Linux Xvfb 实测：`String`、`Bundle` 上 Ctrl+B 打开存根，`List<Book>`、Activity、`Context` 的补全，`add(` 的 Parameter Info。Android 用的是 Maven Central 上的 4.1.1.4 版 `android.jar`，没有用真的 SDK 测。Windows 需真机验证。
- 没做：打开这些存根时 Android Studio 的提示条（“Sources for … not found.” 和 Download）；Kotlin 里 Java getter 的属性写法（`context.resources`）在补全里仍列成 `getResources()`；Parameter Info 里类型参数没换成实际类型（`E e`）。
