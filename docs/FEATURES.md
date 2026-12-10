# Junction 功能清单：一比一复刻 Android Studio / IntelliJ 的 Git 客户端

对照基准：Android Studio（基于 IntelliJ Platform，新 UI）里的 Git 功能，也就是 git4idea + VCS Log + Commit 工具窗口 + Diff/Merge 工具。
状态：✅ 已实现　🟡 部分实现　⬜ 未开始。阶段：M1–M6，见文末。

## 1. 窗口外壳（新 UI）

| 功能 | 细节 | 阶段 | 状态 |
|---|---|---|---|
| 玻璃窗口 | macOS vibrancy / Windows Mica-Acrylic / Linux 半透明（KDE 模糊） | M1 | ✅（Windows 11 用 Mica，macOS 与 Linux 用模糊背景，配色半透明；Linux 是否模糊取决于桌面合成器，如 KDE） |
| 自定义标题栏 | 主菜单（汉堡按钮）、项目名组件、VCS 分支组件、右侧工具按钮 | M1 | ✅（汉堡主菜单带 File / Edit / View / Navigate / Code / Refactor / Build / Run / Tools / Git / Window / Help 子菜单，含 Tool Windows、Appearance、Recent Projects、Keyboard Shortcuts、About；2026-12-10：Navigate 照 IntelliJ 的 GoToMenu + GoToCodeGroup 排：Back / Forward、Search Everywhere、Class… / File… / Symbol… / Line/Column…、Next / Previous Highlighted Error、Last Edit Location、Previous / Next Occurrence、Select in Project View、Declaration or Usages / Implementation(s) / Type Declaration / Super Method（文字跟着光标变）/ Test、File Structure 和 Type / Method / Call Hierarchy，编辑器命令显示当前 keymap 的快捷键，没有打开的编辑器时灰掉；Recent Files / Recent Locations / Recent Changes 照 AS 在 View 里；Last Edit Location 后面是 Next Edit Location，Navigate in File ▸ Next / Previous Method / Move Caret to Matching Brace；和 AS 不同：没有 Related Symbol、File Path、Navigate in File 里的 Custom Folding；2026-12-10：照 IntelliJ 的 EditMenu 加 Edit：Undo / Redo、Cut / Copy / Copy Path/Reference… / Paste / Delete、Find ▸（Find… / Replace… / Find Next / Previous Occurrence / Select All Occurrences / Add Selection for Next Occurrence / Unselect Occurrence / Find in Files… / Replace in Files…）、Find Usages ▸、Select All / Extend / Shrink Selection、Toggle Case / Join Lines / Duplicate Line or Selection / Unindent Line or Selection，都在打开的编辑器里执行；Find Action… 和 AS 一样挪到 Help，Find / Replace in Files… 挪到 Edit › Find；Edit 里没有 Paste Special、Column Selection Mode、Fill Paragraph、Sort Lines、Macros；照 IntelliJ 的 CodeMenu 加 Code：Override / Implement Methods…、Generate…、Code Completion ▸ Basic、Surround With… / Unwrap/Remove…、Folding ▸（Expand / Expand Recursively / Expand All / Collapse / Collapse Recursively / Collapse All、Expand to Level ▸ 1–5、Expand All to Level ▸ 1–5）、Comment with Line / Block Comment、Reformat Code / Reformat File… / Optimize Imports / Rearrange Code、Move Statement / Element / Line，没有 Inspect Code… / Code Cleanup…（在 Project 视图右键里）、Live Template、Auto-Indent Lines；照 RefactoringMenu 加 Refactor：Rename… / Change Signature…、Extract/Introduce ▸（Variable… / Constant… / Parameter… / Method…）、Inline…、Safe Delete…，没有 Refactor This…、Move、Copy、Pull Up / Push Down；右侧 Update / Commit / Push / History 加 Search Everywhere 与 Settings 按钮，提示里带各平台快捷键） |
| 项目组件 | 最近项目列表、打开、克隆、新建仓库 | M1/M4 | ✅（欢迎页 + 项目组件下拉：最近项目、Open、Get from VCS、Create Git Repository。2026-12-07：有最近项目时欢迎页照 AS 的 Projects 页排：上面一行是 “Search projects” 搜索框（按名字和路径过滤，搜不到显示 No projects found）和 Open / Get from VCS / New Repository，下面是项目列表（多了可滚动）；没有最近项目时仍是居中的欢迎和按钮。没做：AS 欢迎窗口左边的 Projects / Customize / Plugins / Learn 栏，欢迎页仍在主窗口里。Linux 实测） |
| VCS 分支组件 | 当前分支名、进行中的操作（Rebasing/Merging/Cherry-picking）、点击弹出分支弹窗 | M1 | ✅（显示 “Merging master” 等；进行中时分支弹窗顶部有 Continue Rebase / Cherry-Pick / Revert、Skip Commit（rebase）、Abort；Update Project… / Commit… / Push… 右边显示快捷键，取自当前键位表（2026-12-07，Linux 实测）） |
| 左/右/下 工具窗口条 | Commit、Git（Log/Console）、可拖拽、可隐藏、记住尺寸 | M1 | ✅（Project、Commit、Pull Requests、Changes、Find、Terminal、Git、Notifications；按钮可拖到左 / 右 / 下或在右键菜单 Move to，Hide；每侧同时开一个；Hide All（Ctrl+Shift+F12）、Hide Active（Shift+Esc）；布局和三侧尺寸写入设置） |
| 空编辑区和首次打开的布局（2026-12-06） | 没有打开文件时编辑区的提示；第一次打开项目时展开哪些工具窗口 | — | ✅（没有打开文件时编辑区像 IntelliJ 的 `EditorEmptyTextPainter` 一样在 3/8 高度居中列出：Search Everywhere Double Shift、Project View Alt+1（Project 工具窗口收起时才有）、Go to File Ctrl+Shift+N、Recent Files Ctrl+E、Drop files here to open them，16px，快捷键蓝色（macOS 显示 ⇧ / ⌘ 符号）；把文件拖到这里就打开。以前显示的是 Diff 视图的 “Select a file to view changes”。第一次打开项目（没有保存过布局）只展开 Project 工具窗口，以前默认展开 Commit 和底部 Git Log；之后仍按上次的布局恢复。没做：IntelliJ 的 Navigation Bar Alt+Home 一行（没有 Navigation Bar）。Linux 实测） |
| Find 工具窗口 | 与 Git 同级的独立工具窗口（`Alt+3`） | M9 | ✅（不再是 Git 窗口里的标签；像 AS 一样第一次搜索后才出现在侧边栏，默认在下方、Terminal 和 Git 上面；关掉最后一个结果标签或点 Hide 收起；可拖到左/右侧） |
| Terminal 工具窗口 | `Alt+F12`，侧边栏按钮，在项目目录打开终端 | M9 | ✅（alacritty_terminal 做终端仿真，Windows 用 ConPTY；Windows 默认 PowerShell，Linux/macOS 用 $SHELL（macOS 为登录 shell）；"Local"、"Local (2)"… 多标签，+ 新建（Ctrl+Shift+T），⌄ 选其他 shell（Windows：Windows PowerShell / Command Prompt / PowerShell 7 / Git Bash / WSL，按已安装的列出；Linux/macOS：/etc/shells），⋮ 里 New Tab / Close Tab / Clear Buffer；shell 退出时关标签；256 色和真彩色、粗体/下划线、中文宽字符、输入法；鼠标拖选、双击选词、三击选行，Ctrl+C 有选区时复制否则发中断，Ctrl+V / Shift+Insert 粘贴（支持 bracketed paste），右键 Copy / Paste / Select All / Clear Buffer；滚轮看历史（全屏程序如 less/vim 里滚动发方向键）；Ctrl+E、Ctrl+N 等交给 shell，Alt+F12、Shift+Esc、Alt+数字、Ctrl+Shift+A 仍归 IDE。Linux 实测，Windows 需在真机验证） |
| Device Manager 工具窗口 | 右侧栏按钮（Notifications 下面），像 AS 一样管理安卓设备和模拟器 | M10 | ✅（SDK 按 AS 的顺序找：项目 local.properties 的 sdk.dir、ANDROID_HOME、ANDROID_SDK_ROOT、默认安装目录（Windows `%LOCALAPPDATA%\Android\Sdk`、macOS `~/Library/Android/sdk`、Linux `~/Android/Sdk`）、PATH 上的 adb；AVD 从 ANDROID_AVD_HOME 或 `~/.android/avd` 读。表格列：状态（在线绿点、启动中转圈、未授权警告）、Name（设备图标，第二行 `Android 14.0 ("UpsideDownCake") \| x86_64` 或 Starting up / Shutting down / Booting / 错误）、API、Type（Virtual / Physical）；点列头排序（默认 Name 升序），分组按钮 Group By None / Form Factor / Status / Type，组可折叠；虚拟设备 ▶ 启动（Quick Boot）/ ■ 停止（`adb emu kill`），启动失败弹通知并带模拟器日志里的原因；⋮ 菜单和右键：Cold Boot、Wipe Data、Delete（确认，运行中先停）、View Details（Summary：API、分辨率 px/dp、密度、ABI、存储、电源、磁盘占用；AVD 的 config.ini 属性；复制到剪贴板）、Show on Disk；真机只有 ⋮；空列表 "No devices connected." + "Add a new device..."；只在窗口打开时每 2 秒刷新 adb。Wi‑Fi 配对（工具栏 Wi‑Fi 按钮或 + 菜单）：AS 同款对话框 "Pair devices over Wi-Fi"，"Pair using QR code" 标签显示 `WIFI:T:ADB;S:studio-…;P:…;;` 二维码，设备扫码后自动 `adb pair`、等它连上（最多 2 分钟）并提示 "<设备> connected over Wi-Fi"，"Scan new device" 重新生成；"Pair using pairing code" 标签列出等待配对的设备，Pair 打开 6 格配对码输入（逐格跳、可整段粘贴），Pairing with device… → Connecting… → connected / 失败提示；adb 太旧或不支持 mDNS 时显示 AS 的错误文案。真机行有 Start Mirroring / Stop Mirroring 按钮（见 Running Devices）。开着无线调试、但 adb 没有通过 Wi‑Fi 连上的手机（`adb mdns services` 里的 `_adb-tls-connect` 服务）像 AS 一样单独列一行，第二行 "Available for Wi-Fi pairing"，名称和 API 取自之前连过时记下的信息（~/.cache/Junction/known-devices.json，没连过就显示序列号），行上 Wi‑Fi 按钮（⋮ 里也有 Pair device over Wi-Fi）先 `adb connect`，连上提示 "<设备> connected over Wi-Fi"，没配对过则打开配对对话框；连过的手机（known-devices.json 里有）出现无线调试服务时自动 `adb connect`（同一地址 30 秒最多一次），不用手动点；关掉再打开无线调试后端口会变，同一次刷新里连上新端口、断开旧地址，同一行原地从 Offline 变成在线（Wi‑Fi 连接的行按设备硬件序列号标识，换端口不换行；连不上时这一行改为 "Available for Wi-Fi pairing"），不再出现两条。API 36 起 API 列带小版本（36.0、37.0），API 37 显示 Android 17.0 ("CinnamonBun")。不做：+ 新建虚拟设备向导、Firebase 云端设备。用模拟的 adb / 模拟器在 Linux 实测，Windows 需真机验证） |
| Running Devices 工具窗口（设备镜像） | 右侧栏按钮（Device Manager 下面），像 AS 一样实时显示并操作设备屏幕 | M10 | ✅（通过 adb 推送 scrcpy-server 3.3.3（Apache 2.0，assets/scrcpy）到设备，adb forward 取 H.264 视频流，OpenH264 解码。Device Manager 真机行点 Start Mirroring 打开标签（再点 Stop Mirroring 关闭）；标签名 "<设备> API <n>"，绿点表示在线，× 停止；+ 菜单：Connected Devices（未镜像的已连接设备）、Virtual Devices（启动 AVD，开机后自动镜像）、Pair Devices Using Wi-Fi；空状态显示 AS 文案和 Device Manager 链接；⋮：Show Zoom Controls、Close Tab。工具栏：Power、Volume Up/Down、Rotate Left/Right（关自动旋转并设 user_rotation）、Back/Home/Overview、Hardware Input（开启后所有按键包括 IDE 快捷键都发到设备）、Direct Text Input（铅笔图标，默认开，关掉即结束设备上的写字小程序、释放 UI 自动化连接给 UI 测试用，再点打开）、Take Screenshot（对话框预览，Recapture / Copy to Clipboard / Save）、Record Screen（设备上 screenrecord，按钮显示计时，再点停止并保存 mp4）。屏幕：单击/拖动为触摸，滚轮滚动，键盘输入（ASCII 按字符，中文等非 ASCII 由推到设备上的小程序（assets/text-input，源码 tools/text-input，以 shell 身份通过 UiAutomation 设置焦点输入框的文字和光标）直接写进输入框，不经过输入法和剪贴板，不弹"已粘贴"提示和剪贴板浮窗；写不进去时（比如没有焦点输入框）退回 AS 的 Gboard Unicode 组合输入（Ctrl+Shift+U、十六进制码、Enter，需默认输入法是较新版 Gboard），都不行就丢弃并通知原因，不再用剪贴板粘贴；小程序在镜像连上时就后台启动（ASCII 不等它），启动成功、被占用（列出占用的 UI 自动化程序，如 Maestro）或失败都弹通知（同样结果不重复弹），失败后打字时每 30 秒后台重试，启动时等手机释放旧的 UI 自动化连接（最多约 5 秒），失败时通知里列出手机上占用的进程；被别的 UI 自动化（如 Android CLI 的 com.android.cli.interact.instrumentation、Maestro、uiautomator）占用时改为在设备画面上方显示提示条，点 Stop and Retry 强停占用方（am force-stop）并重新启动小程序（只在 Linux 编译和单元测试，Windows 模拟器待验证），启动后跟镜像会话同生命周期；连续输入来不及发的文字合并成一段一次写入，不再逐字出现，Enter/Backspace/方向键/Ctrl 组合按键码），输入法组合输入；剪贴板双向同步（设备复制自动到电脑，电脑剪贴板变化自动到设备，最长 5000 字符）；右侧浮动缩放按钮（放大、缩小、1:1、适应窗口），缩放后右下角短暂显示百分比；右键菜单 Take Screenshot / Record Screen；收起 Running Devices 时保持连接（不绘制画面），再打开立即显示，收起超过 10 分钟才结束设备上的 scrcpy-server，之后再打开自动重连；关标签、Stop Mirroring、退出程序都会结束它；断开时显示原因和 Reconnect，设备从 adb 消失则关闭标签。不做：Backup/Restore App Data、设备外框、多屏、音频转发、Device UI Shortcuts。用模拟的 adb 和设备端在 Linux 实测，Windows 需真机验证） |
| Device Explorer 工具窗口 | 右侧栏按钮（Running Devices 下面），像 AS 一样浏览设备文件和可调试进程 | M10 | ✅（Device Manager 在线设备行 ⋮ 菜单 Open in Device Explorer 直接打开并选中该设备；顶部设备下拉（名称 + 灰色 `Android 13.0 ("Tiramisu")`），没有设备时显示 AS 文案。Files 标签：`adb shell ls -al` 列目录，树表格列 Name（文件夹/文件类型图标，符号链接带箭头角标，链接到目录的可展开，悬停显示 Link target）、Permissions、Date（yyyy-MM-dd HH:mm）、Size（B/KB/MB，同 AS 算法）；有 root（adb root 或 su 0）时直接访问，否则像 AS 一样 /data 下显示 app、data、local，/data/data 下按 `pm list packages` 列出应用，进入应用目录用 `run-as`；工具栏 New Directory、Save As、Upload、Delete、Synchronize、包过滤（只看项目 applicationId 的 /data/data 目录，项目里找不到 applicationId 时禁用）；右键单选：New › File / Directory、Open、Save As… Ctrl+Shift+S、Upload… Ctrl+Shift+O、Delete… Delete、Synchronize Ctrl+F5、Copy Path Ctrl+Shift+C，多选：New 置灰、Save To…、Delete…、Synchronize、Copy Paths；New 对话框（默认 NewTextFile.txt / NewFolder，名字含 / 或为空时提示并禁用 OK，失败弹错误后重新输入）；Delete 确认文案同 AS，失败列出出错项；Save As 单文件选保存路径，目录或多选选目标文件夹，`adb pull`（run-as 文件用 `exec-out run-as cat`），完成后通知 "Successfully downloaded N files … in …"；Upload 选本机文件（没有系统文件对话框时改为输入路径），也可以把文件拖到目录上，`adb push`（run-as 目录先推到 /data/local/tmp 再 cp）；双击文件或 Enter 拉到 `~/.cache/Junction/device-explorer/<设备>/` 并在编辑器只读打开；方向键/Shift/Ctrl 多选、左右键展开收起；窄窗口时表格横向滚动。Processes 标签：通过 adb server 的 track-jdwp 列出可调试进程，再对每个进程发 DDM HELO 取名称、包名、ABI、VM、User ID、是否 Waiting for debugger（不回应的进程用 ps 补名称）；列 Process Name、PID、ABI、VM、User ID、Debugger，按名称排序，每 2 秒刷新；工具栏和右键：Kill process（JDWP VM Exit）、Force stop process（am force-stop）、Clear app data（pm clear）、Uninstall app、Refresh、包过滤；Ctrl+C 复制 "名称: PID"；没有进程时显示 "No debuggable process on device"。不做：Attach debugger（没有调试器）、Backup/Restore app data、传输进度条和取消。用模拟的 adb（含 JDWP 服务端）在 Linux 实测，Windows 需真机验证） |
| 状态栏 | 分支、行分隔符、后台任务进度、通知 | M1 | ✅（面包屑 项目 › 路径、后台任务转圈、索引状态、行:列（点开 Go to Line）、LF/CRLF、UTF-8、缩进、只读锁（2026-12-07 去掉了状态栏的当前分支：新 UI 显示了标题栏时 IntelliJ 默认不放 Git 分支组件（`GitBranchWidget.Factory.isEnabledByDefault`），分支在标题栏）；通知进右侧 Notifications 工具窗口，未读时铃铛带点） |
| VCS 操作弹窗 | `Alt+\``（macOS `Ctrl+V`）快速操作列表 | M3 | ✅（数字键 1–9 快选、上下键、回车，显示各平台快捷键） |
| 对话框与弹窗 | 居中打开；Esc 关闭；拖动标题栏移动 | M9 | ✅（所有对话框、列表弹窗（Choose Declaration、Usages、Recent Files、File Structure…）拖标题栏移动，开着时位置保持；Find in Files / Search Everywhere 拖标题行空白处移动，位置记住；这两个弹窗焦点在结果列表或预览里时 Esc 也能关闭；右键菜单打开期间不弹悬停提示，移到标签上马上右键时路径提示不再盖住菜单第一项） |
| 通知气泡 | 操作结果、错误、可点击的动作（View、Undo、Show details） | M2 | ✅（右下角弹出，不挡冲突横幅；View Commit、Show Details、提交后 Undo；错误只摘 fatal/error 行） |
| 主题 | 亮/暗、跟随系统、Int UI 配色、紧凑模式 | M1 | ✅（Settings › Appearance：和 AS 一样是 Theme 下拉框（Dark / Light）加旁边的 Sync with OS 勾选框，Compact mode 在 UI Options 组里、说明 “UI elements take up less screen space”（2026-12-07，以前是三个单选按钮）；在下拉框里选主题会取消 Sync with OS；系统切换时跟着变（macOS / Windows 读系统设置；Linux 用 XDG portal 的 color-scheme，portal 尚未回答或不存在时看 GTK_THEME、GNOME 的 color-scheme / gtk-theme）；Compact mode 行高 20、工具栏 28；也在主菜单 View › Appearance） |
| 快捷键 | 与 IntelliJ 默认 keymap 一致（`Ctrl+K` 提交、`Ctrl+Shift+K` 推送、`Ctrl+T` 更新…） | M2 | ✅（Windows/Linux 用 IntelliJ 默认 keymap，macOS 用 macOS keymap：Ctrl/⌘+K、Ctrl/⌘+Shift+K、Ctrl/⌘+T、Alt/⌘+1/0/9、Ctrl+Alt+S/⌘,、Ctrl+G/⌘L、Ctrl+Alt+←→/⌘[ ]、Ctrl+Shift+F12、Shift+Esc、Ctrl+Enter / Ctrl+Alt+K 提交、F7、Ctrl+D、F4、Ctrl+Alt+Z 等；菜单显示 mac 符号；Help › Keyboard Shortcuts 列表） |

## 2. Git 工具窗口 › Log

### 2.1 分支面板（左侧，可隐藏）
| 功能 | 阶段 | 状态 |
|---|---|---|
| 树：HEAD (Current Branch)、Local、Remote（按 remote 分组）、Tags | M1 | ✅ |
| 收藏分支（星标）、置顶 | M2 | ✅（分支弹窗与 Log 分支面板：星标切换，收藏排在组内最前；默认收藏 main/master） |
| 按 `/` 分组为目录（feature/xxx） | M1 | ✅ |
| 分支搜索（直接输入） | M1 | ✅（Log 分支面板顶部搜索框，过滤并展开所有匹配、高亮匹配文字，Esc 清空；在树里直接输入即开始搜索；分支弹窗打开即聚焦搜索） |
| 单击定位到分支顶端、双击按分支过滤 Log | M1 | ✅（过滤后树的展开状态和选中项不变；分支顶端被当前过滤条件挡住时不选中列表外的提交，像 AS 一样提示 “… does not match active filters”，View and Reset Filters 清空过滤后定位；键盘：Enter 展开/折叠目录或按分支过滤，←/→ 折叠/展开或到父/子节点） |
| ahead/behind 指示（↑↓ 箭头） | M2 | ✅ |
| 工具栏：New Branch、Update Selected、Delete、Compare with Current、Show My Branches、Fetch、展开/折叠 | M2 | ✅（New Branch、Fetch、Update Selected、Delete、Compare with Current、Show My Branches（含我提交的分支）、展开/折叠、按分支过滤） |
| 多仓库根：Commit 和 Log 同时列出所有根 | M5 | ✅（像 AS 一样：Commit 窗口列出所有根的改动，Group By › Repository 每个根一个节点并显示其分支；勾选跨多个根的文件提交时每个根各提交一次（同一条信息），Stage/Unstage、Rollback、Add to VCS、Shelve、Diff 预览都按文件所在的根执行。Log 把所有根的提交按时间合并显示，左侧 Root 色条区分仓库（悬停显示根名），详情里显示 Root；Paths 过滤器多了 Roots 勾选项，可只看某几个根，Paths 路径可跨根；Branch 过滤按名字作用于所有有该分支的根；选中某个根的提交后，右键操作、详情、交互式 Rebase 等都在该根执行。分支弹窗 Repositories 区仍可切换当前根） |
| 右键菜单：与分支弹窗动作一致（见 §4） | M2 | ✅（与分支弹窗相同的动作 + Add to / Remove from Favorites） |

### 2.2 提交列表（中间）
| 功能 | 阶段 | 状态 |
|---|---|---|
| 提交图（彩色泳道、合并线、长边折叠为箭头） | M1 | ✅（跨 30 行以上的长边默认只画两端，以箭头收尾，点击箭头跳到另一端；View Options › Show Long Edges 画出整条边；每行的泳道按 IntelliJ 的方式依次排位，空泳道不占地方，git/git 上九成的行从 181 条泳道降到 3 条。Linux 实测） |
| 列：Subject（含分支/标签标签）、Author、Date、Hash；列可显示/隐藏、可拖宽 | M1 | ✅（View Options › Show Columns：Author / Date / Hash 显示隐藏并记住；拖动列的左边缘改宽度，宽度记住） |
| 引用标签：本地分支、远程分支、标签、HEAD；左/右侧显示；紧凑引用视图 | M1 | ✅（本地/远程/标签/HEAD 标签；默认在右侧，与 IntelliJ 一致；View Options：Compact References View、Show References on the Left） |
| 跟踪分支合并标签（2026-10-21，照 IntelliJ 的 `GitRefManager.groupForTable`）：本地分支和它跟踪的远程分支（没设 upstream 时找同名的 `<remote>/<分支>`）在同一个提交上时合成一个标签 “origin & main”，图标叠两个标签（下面紫色只露左边，上面绿色）；当前分支的标签排第一，+N 按合并后的标签数算。详情面板仍逐个列出 | M1 | ✅ |
| 虚拟滚动，几十万提交流畅 | M1 | ✅ |
| 分段加载（先加载最近的，滚动时加载更多） | M2 | ✅（先 1000 条，其余后台加载） |
| 多选（Shift/Ctrl） | M2 | ✅（多选后可 Cherry-Pick / Revert / 复制哈希；键盘：↑↓、PageUp/PageDown、Home/End，Shift+↑↓/Home/End 扩展选择，Ctrl+A 全选） |
| 高亮：我的提交（粗体）、合并提交（灰色）、当前分支提交、未合并到当前分支的提交 | M2 | ✅（View Options › Highlight：My Commits（粗体）、Merge Commits（灰色）、Current Branch（底色）、Not Merged into Current Branch（灰色）） |
| IntelliSort / 按拓扑 / 按日期排序 | M2 | ✅（View Options › Sort：IntelliSort（拓扑序）/ By Date（--date-order）） |
| 折叠/展开线性分支、显示长边 | M3 | ✅（View Options → Collapse Linear Branches，“⋯ N commits”点击展开；Show Long Edges） |
| 日期格式：相对时间 / 绝对时间 | M1 | ✅（View Options › Relative Dates：“5 minutes ago”；否则 Today/Yesterday/日期） |
| `Ctrl+F` 跳转到 hash / 分支 / 标签 | M2 | ✅（输入时在下方列出匹配的分支和标签，↑↓ 选择，Enter 跳转） |
| 多个 Log 标签页（从分支打开新标签） | M3 | ✅ |

### 2.3 过滤栏
| 功能 | 阶段 | 状态 |
|---|---|---|
| 文本/哈希搜索，选项：正则、区分大小写 | M1 | ✅（搜索框内 Cc（区分大小写）、.*（正则）开关；hash 前缀也能搜） |
| Branch 过滤（多选、收藏） | M1 | ✅（All、HEAD、Favorites、Select…（多选对话框）、Recent、本地/远程列表） |
| User 过滤（me、作者列表） | M2 | ✅（All、me（标签显示 “User: me”）、Select…（勾选作者或输入多个名字/邮箱）、Recent、作者列表（不随过滤变化）） |
| Date 过滤（最近 24h/7 天/自定义） | M2 | ✅（最近 24h / 7 天 / 30 天 / 1 年；Select… 自定义 From / To） |
| Paths 过滤（结构过滤：选择目录/文件） | M2 | ✅（Paths 下拉：All、Select Folders…（应用内的仓库目录树，勾选文件或目录，可多选）；文件夹不加 --follow） |
| 过滤历史记录 | M3 | ✅（Branch / User / Paths 下拉里的 Recent：最近 5 个过滤条件（当前会话）） |

### 2.4 提交详情 + 变更树（右侧）
| 功能 | 阶段 | 状态 |
|---|---|---|
| 变更文件树：按目录分组、按模块分组、扁平列表；文件状态颜色（新增绿、修改蓝、删除灰、重命名） | M1 | ✅（详情上方工具条：Expand All、Collapse All、View Options › Group By Directory / Module，都关时为扁平列表；状态颜色，重命名显示 from 旧路径） |
| 详情：完整提交信息、hash、作者/提交者、日期、包含该提交的分支、标签 | M1 | ✅（作者与提交者不同时显示提交者；超过 5 个分支时 Show all 展开全部；hash 和作者行是一段文字，面板窄时折行，不再截断，hash 是链接，点了在日志里选中该提交（2026-12-07，Linux 实测）） |
| 双击文件打开 Diff；Diff 预览（编辑器区或面板内） | M2 | ✅ |
| 多选提交时显示合并后的变更 | M3 | ✅ |
| 签名信息（GPG 验证） | M4 | ✅（详情面板显示 Verified / Bad / 无法校验 与签名者、key；GPG 与 SSH 签名） |
| 提交信息里的 issue 链接 / URL 可点击 | M3 | ✅（URL 和提交哈希） |

### 2.5 提交右键菜单
| 动作 | 阶段 | 状态 |
|---|---|---|
| Copy Revision Number（含 `Ctrl+C`） | M1 | ✅ |
| Create Patch… | M4 | ✅（多选时合并为一个补丁；保存到文件或剪贴板，可反向） |
| Cherry-Pick | M3 | ✅（冲突走进行中操作横幅；改动已在当前分支的（空）提交自动跳过，不留下进行中状态） |
| Checkout Revision | M2 | ✅ |
| Show Repository at Revision | M4 | ✅（提交右键 → 显示该版本的文件树，双击打开只读编辑器） |
| Compare with Local | M3 | ✅（提交详情里文件的右键菜单也有 Compare with Local / Compare Before with Local） |
| Reset Current Branch to Here…（Soft / Mixed / Hard / Keep） | M2 | ✅ |
| Revert Commit | M3 | ✅（冲突走进行中操作横幅） |
| Undo Commit（最新的未推送提交） | M2 | ✅ |
| Edit Commit Message…（reword） | M3 | ✅ |
| Fixup… / Squash Into… | M3 | ✅（预填 fixup!/squash! 提交信息，交互式 Rebase 自动归位） |
| Drop Commits | M3 | ✅（通知带 Undo：分支未再变化时恢复被删除的提交） |
| Squash Commits…（多选） | M3 | ✅ |
| Interactively Rebase from Here… | M3 | ✅ |
| Push All up to Here… | M3 | ✅（打开 Push 对话框，只列出到该提交为止的提交；没有 upstream 的分支也可用，推送后设置 upstream） |
| New Branch… / New Tag… | M2 | ✅ |
| Go to Child Commit / Go to Parent Commit | M2 | ✅（提交右键 Go to Child Commit / Go to Parent Commit） |
| Open on GitHub/GitLab | M5 | ✅（Log 提交右键、变更文件右键、文件编辑器 Git 菜单（带选中行）；支持 GitHub / GitLab / Bitbucket / Gitea 类主机） |

## 3. Commit 工具窗口（非模态提交）

| 功能 | 阶段 | 状态 |
|---|---|---|
| 变更树：Changes（changelist）、Unversioned Files、Ignored Files | M1 | ✅（Changes、Unversioned Files、Ignored Files 可在 View Options 显示） |
| 复选框选择要提交的文件；全选 | M1 | ✅（文件、目录、changelist 节点都有复选框，节点勾选即全选其下文件；部分勾选时显示三态 “—”，点它全选；点节点复选框不会折叠节点；新出现的改动（含提交 / Undo 后再次出现的路径、Add to VCS 后的文件）默认勾选；重命名作为一个改动提交 / 回滚 / unstage / shelve，旧路径的删除一起处理） |
| 分组：目录 / 模块 / 仓库；展开全部/折叠全部 | M2 | ✅（View Options › Group By Repository / Module / Directory，可组合，都关为扁平；模块按 build.gradle、Cargo.toml、CMakeLists.txt 等构建文件识别；展开全部、折叠全部） |
| 多个 Changelist：新建、移动文件到、设为活动 | M4 | ✅（New / Edit / Delete / Set Active；Move to Another Changelist；活动列表粗体，新改动进入活动列表） |
| Staging 模式（启用暂存区）：Staged / Unstaged 两棵树，Stage/Unstage 按钮 | M2 | ✅ |
| 部分提交：按 chunk / 按行勾选（diff 中的复选框） | M4 | ✅（changelist 模式：diff 中每个 chunk 有复选框，提交时用临时 index 只提交勾选的 chunk；暂存区模式按 chunk Stage / Unstage） |
| 提交信息编辑器：拼写检查、右边距线、首行长度提示、提交信息历史（`Ctrl+M`） | M1/M3 | ✅（等宽字体、右边距线、首行长度提示、Ctrl+M 历史；拼写检查：错词绿色波浪线，`Alt+Enter` 或右键错词弹出 Change to 建议和 Save to dictionary，内置 SCOWL 英文词表加开发常用词，用户词典存在配置目录 dictionary.txt，代码样式的词如 camelCase、路径、反引号内容不检查） |
| Amend 复选框（自动载入上次提交信息） | M1 | ✅（取消勾选时恢复原来输入的信息，载入的信息被改过则保留） |
| Commit / Commit and Push… | M1 | ✅（Ctrl+Enter 提交，Ctrl+Alt+K 提交并推送（macOS ⌘⏎ / ⌥⌘K），提交成功后弹出 Push 对话框；Amend 时为 Amend Commit / Amend Commit and Push…；按钮像 IntelliJ 一样只在有未解决冲突或提交进行中时禁用，没勾选文件 / 信息为空时点 Commit 在信息框里提示 “Select files to commit” / “Specify commit message”（都缺时合成一句），改勾选、改信息或勾 Amend 时消失；提交失败时保留提交信息、Amend 和作者） |
| 提交选项：作者、Sign-off、GPG 签名、运行 Git hooks、清理 | M3 | ✅（Author 输入框可输入空格） |
| 提交前检查：Reformat、Optimize imports、Analyze code、Check TODO（IDE 特有，客户端只保留 hooks） | — | — |
| 工具栏：Refresh、Rollback、Show Diff、Shelve、Stash、Update | M2 | ✅ |
| Diff 预览（选中文件即预览） | M2 | ✅（提交、回滚、stage 后刷新；“N of M” 和 Alt+←/→ 按变更树顺序；重命名文件与旧路径对比） |
| 变更树速搜（直接输入定位文件，Esc 关闭） | M2 | ✅ |
| 快捷键：Delete、Ctrl+Alt+Z、Alt+Shift+M、Ctrl+D、F4、Ctrl+Alt+A、Ctrl+Alt+H | M2 | ✅（Delete / Rollback / Move 作用于选中的文件或节点，不是已勾选的文件） |
| Rollback Changes 对话框（删除本地副本选项） | M2 | ✅（列出要回滚的文件（可取消勾选）、修改/新增/删除计数、“Delete local copies of added files”；暂存模式下未暂存的从 index 回滚；文件右键 Rollback…） |
| 添加到 VCS / 添加到 .gitignore | M2 | ✅（未版本化文件右键：Add to VCS、Add to .gitignore、Add to .git/info/exclude；已跟踪文件的菜单不显示 Add to .gitignore） |
| 变更树右键菜单 | M2 | ✅（按 IntelliJ `ChangesViewPopupMenu`：Commit File(s)…、Rollback…、Move to Another Changelist…、Show Diff、Show Diff in a New Tab、Jump to Source、Copy Path/Reference…（与 Project 视图同一个 Copy 面板，多选时每个文件一行）、Delete…、Add to VCS、Create Patch / Copy as Patch、Shelve、Refresh、Local History、Git。Linux 实测） |
| 提交完成通知 + Undo | M2 | ✅（Undo：soft reset 并恢复提交信息） |

### 3.1 Shelf / Stash
| 功能 | 阶段 | 状态 |
|---|---|---|
| Stash Changes 对话框（消息、Keep index） | M2 | ✅（含 Include untracked） |
| Stashes 列表：查看内容、Apply、Pop、Drop、Clear、Unstash as branch、Reinstate index | M2 | ✅（查看、Apply、Pop、Unstash As…（Pop、Reinstate index、As new branch）、Drop（确认）、Clear（确认）） |
| Shelf（IntelliJ 特有补丁货架）：Shelve、Unshelve、Shelve silently、Recently deleted | M4 | ✅（Shelf 标签页；Unshelve…（对话框：目标 changelist 或新建、“Remove successfully applied files from the shelf”）、Unshelve and Keep、Rename、Delete、Restore、Import Patches；Shelve Silently（Ctrl+Alt+H、右键菜单）；已添加的文件和重命名恢复为已添加状态；补丁文件 + refs/junction 保存） |

## 4. 分支弹窗（标题栏 VCS 组件 / `Ctrl+Shift+\``）

| 功能 | 阶段 | 状态 |
|---|---|---|
| 顶部动作：Update Project、Commit、Push、New Branch、Checkout Tag or Revision | M1 | ✅（Update Project…、Commit…、Push…、New Branch…、Checkout Tag or Revision…） |
| 搜索框（直接输入过滤） | M1 | ✅（输入时高亮第一个匹配；↑↓ 移动、Enter / → 展开分支动作、Enter 执行、← 返回分支；列表可用滚轮滚动；`Ctrl+Shift+\``（X11/Wayland 上报为 Ctrl+~ 也可）打开） |
| Recent、Local、Remote、Tags 分组；收藏星标 | M1 | ✅（Recent（reflog 最近签出）、Local、Remote、Tags 可折叠分组，Tags 默认折叠；收藏星标） |
| 当前分支标记、跟踪分支、ahead/behind 箭头 | M2 | ✅ |
| 分支子菜单：Checkout、New Branch from…、Checkout and Rebase onto Current、Compare with Current、Show Diff with Working Tree、Rebase Current onto Selected、Merge into Current、Pull into Current Using Rebase / Merge、Update、Push…、Rename…、Edit Tracking Branch、Delete | M2 | ✅（Checkout 遇到会被覆盖的本地改动时弹出 Git Checkout Problem：Smart Checkout / Force Checkout / Don't Checkout，Smart Checkout 恢复改动出现冲突时如实报告并保留 stash；签出远程分支而同名本地分支已存在时询问 Checkout Existing / Overwrite；删除未合并的分支时列出会丢失的提交并提供 Force Delete，删除后通知里有 Restore） |
| 进行中的操作：Continue / Abort / Skip（rebase、merge、cherry-pick、revert） | M3 | ✅（Abort 先确认；rebase 时标题栏显示 “Rebasing main”，即被 rebase 的分支名） |
| 多仓库：同步分支控制开关 | M5 | ✅（Execute branch operations on all roots：Checkout、New Branch 同步到所有根，设置会记住） |

## 5. 远程操作

| 功能 | 阶段 | 状态 |
|---|---|---|
| Fetch（全部 remote） | M2 | ✅ |
| Update Project（`Ctrl+T`）对话框：Merge / Rebase；Using Stash / Shelve | M2 | ✅（Merge / Rebase；Using Stash / Shelve，选择会记住；Don't show again 后 Ctrl+T 直接更新，设置 › Git 可恢复对话框；Merge 产生 “Merge remote-tracking branch 'origin/main'”；结果只统计收到的远程提交，View Commits 只列这些提交） |
| 更新结果：Updated files 树、被更新的提交 Log 标签页 | M3 | ✅（通知：文件数 / 提交数；View Files 打开更新文件树，View Commits 打开 Update Info 日志标签页） |
| Pull 对话框：remote、分支、选项（--rebase、--ff-only、--no-ff、--squash、--no-commit） | M2 | ✅（Pull to <分支>：remote 下拉、分支输入+远程分支列表、--rebase/--ff-only/--no-ff/--squash/--no-commit/--no-verify，互斥项置灰，预览命令） |
| Push 对话框：每个仓库待推送的提交列表 + 变更树、目标分支可编辑（新分支标记）、Force push（--force-with-lease）、Push tags（All / Current branch）、Run hooks、Set upstream | M2 | ✅（左侧提交列表，右侧变更文件；点选提交只看该提交的文件；改目标分支或从 remote 下拉换 remote 时实时重算提交和 New 标记；没有可推送内容时 Push 置灰；Force Push 像 AS 一样在 Push ▾ 下拉里，先弹出确认（Cancel 回到 Push 对话框），受保护分支时该项禁用） |
| 推送被拒：提示 Merge / Rebase 后重推，"自动更新"选项 | M3 | ✅（Push Rejected 对话框：Rebase / Merge / Cancel，默认按钮跟随设置的更新方式；“Remember the update method choice and silently update in future” 勾选后打开自动更新并记住方式；更新后自动重推） |
| 受保护分支禁止 force push | M3 | ✅ |
| Manage Remotes 对话框：添加/编辑/删除 | M2 | ✅（Git Remotes：列表、+ 添加 / − 删除 / 编辑（改名 + 改 URL），双击编辑；新 URL 先用 ls-remote 校验，删除前确认） |
| 凭据：HTTPS 密码/Token 对话框、SSH passphrase、使用 credential helper | M2 | ✅（已配置的 credential helper 优先） |
| Clone 对话框：URL、目录、GitHub/GitLab 账号仓库列表 | M4 | ✅（URL + 目录自动填充 + Test，填 URL 前不检查目录；已登录 GitHub 账号的仓库列表可搜索，点选填入 URL，某个账号取不到时只在列表里给出该账号的错误行；目录已存在且非空或 URL 为空时 Clone 置灰；克隆完成后像 AS 一样问 Open Project：This Window / New Window / Cancel，欢迎页直接打开） |

## 6. Diff 与 Merge

| 功能 | 阶段 | 状态 |
|---|---|---|
| 双栏 Side-by-side / 统一 Unified 视图 | M2 | ✅（双栏按 AS 重做：两栏只显示各自的行，gutter 镜像贴着中间分隔条，分隔条画连接块，左 gutter `>>` 回滚、右 gutter 包含复选框，标题条锁图标 + 版本 + 路径，error stripe 可点可拖；单栏也可编辑、有语法高亮，删除行只读显示在新增行上方，两列行号，gutter 有 Revert × 和包含复选框；逐项对照见 [DIFF_MERGE.md](DIFF_MERGE.md)） |
| 忽略空白：不忽略 / 行首尾 / 全部 / 全部加空行 | M2 | ✅ |
| 高亮：按词 / 按行 / 按字符 / 不高亮 | M2 | ✅（不高亮时连接块、`>>` 和复选框也不显示） |
| 折叠未改动片段、同步滚动、上/下一处差异、Jump to Source (F4)、跳到下一个文件 | M2 | ✅（F7 / Shift+F7 从光标所在行找下一处 / 上一处并移动光标；F4 打开光标所在行（另一侧的行按 diff 换算），和分支 / 版本 / 剪贴板比较时也能用；Alt+← / Alt+→、F7 到末尾进入下一个文件） |
| 右侧可编辑（工作区文件）、单个 chunk 回滚 / 应用 | M3 | ✅（双栏右侧直接编辑：光标、选择、拖选、双击选词、Smart Home、Ctrl+D/Y、Tab/Shift+Tab、输入法、撤销重做、复制粘贴，改完实时重算并自动保存；`>>` 在缓冲区里回滚可撤销，按住 Ctrl 变 Append（点击时也读取鼠标事件的 Ctrl）；部分包含的变更块和「全部包含」复选框显示三态「−」；右键 Compare with Clipboard；暂存区模式 chunk Stage / Unstage；单栏编辑未做） |
| 语法高亮（tree-sitter，与编辑器一致） | M2 | ✅（双栏、单栏、Merge 都有） |
| 所有支持语言都有语法高亮，配色与 AS 一致 | M9 | ✅（C、C++、Objective-C、Rust、Go、Java、Kotlin、Swift、Dart、V（.v/.vsh）、JavaScript、TypeScript、TSX、Python，以及 XML（含 .iml、.plist、.svg）、HTML、CSS、JSON、YAML、TOML、Markdown、Gradle（Groovy / Kotlin DSL）、.properties、CMake、Makefile、Shell、proto、SQL、Lua、Ruby、PHP、C#、Scala、diff；配色取 AS 新 UI 的 Dark / Light 方案，int、i32 等内置类型按关键字着色；每种语言有单元测试） |
| 图片直接查看 | M9 | ✅（PNG、JPG、GIF、WebP、BMP、ICO、TIFF 在编辑器标签里显示，默认适应窗口，Zoom In / Zoom Out / Actual Size / Fit 按钮，标题显示“宽x高 格式 大小”；历史版本里的图片也能看） |
| 二进制 / 图片对比 | M4 | ✅（并排显示两侧图片（PNG/JPEG/GIF/BMP/WebP/ICO），下方显示尺寸、格式、文件大小；非图片显示大小；新增/删除提示） |
| 冲突对话框：文件列表，Accept Yours / Accept Theirs / Merge… | M3 | ✅（Merge / Rebase / Cherry-pick / Update 遇到冲突时自动弹出；Commit 面板预填 MERGE_MSG 或被变基提交的信息） |
| 三方合并工具：左（Yours）中（Result）右（Theirs）、魔棒应用非冲突改动、逐块接受、Resolve simple conflicts | M3 | ✅（按 AS 重做：三个独立编辑器，结果栏从 base 开始、可直接编辑并可撤销，两条分隔条连接块，`>>` `×` / `<<` `×` 紧贴分隔条，第二侧自动 Append，冲突红色，魔棒逐词合并简单冲突，工具栏 Apply Non-Conflicting（左/全部/右）、Resolve Simple Conflicts、同步滚动；有未解决变更时 Apply 先确认；Compare Contents 下拉可把 Left / Right / Result 与 Base 或彼此对比；栏标题写分支名（Changes from main / Changes from feature）；F7 / Shift+F7 从光标找未解决的变更并移动光标；改过内容后 Cancel 先确认放弃，然后回到冲突对话框） |
| Compare with Branch… / Compare with Revision… / Compare two commits | M3 | ✅（Compare with Revision… 列出该文件的历史版本（跟随重命名，可输入过滤，↑↓ 选择）；Compare with Branch… 是分支 / 标签 / 版本输入框加分支列表；重命名文件的 diff 标题两侧各显示自己的路径） |
| 分支比较视图（两个分支的提交差异 + 文件差异） | M3 | ✅（current..branch 提交列表 + Swap Branches + Show Files） |

## 7. 文件级功能

| 功能 | 阶段 | 状态 |
|---|---|---|
| 文件历史（Show History）：Log 标签页 + 该文件的 diff | M3 | ✅（按 IntelliJ File History 布局：Branch: HEAD 过滤、无分支图的 作者/日期/提交信息 表格、tag/分支图标、工具栏 Refresh / Show Diff / Show All Affected Files / 视图选项（Commit Timestamp、Show Columns、Show Details、Show Diff Preview、Diff Preview Location）/ Open on GitHub / Show in Git Log、右侧 diff 预览、AS 的右键菜单；--follow 跟踪重命名，History Up to Here） |
| 选中内容历史（Show History for Selection） | M4 | ✅（文件编辑器右键 Git → Show History for Selection，用 git log -L 打开 Log 标签页） |
| Annotate with Git Blame：在编辑器 gutter 里逐行显示日期/作者（View 子菜单可加提交哈希），按时间着色，悬浮详情，跟随未保存的编辑；右键 Annotate Revision / Annotate Previous Revision（新增该文件的提交上置灰）/ Show Diff / Select in Git Log | M3 | ✅ |
| Diff 里的 Annotate with Git Blame：右键行号 gutter 打开，左右两侧各自在行号旁显示 blame 列（左侧按旧版本、右侧按新版本或工作区当前文本，未提交行为 Not Committed Yet），悬停的提交在两侧同时高亮并显示提交详情，单击跳到 Git Log；右键 blame 列：Annotate Revision / Annotate Previous Revision / Show Diff / Select in Git Log / Copy Revision Number / View / Close Annotations；切换文件时保持开启，编辑后自动重新 blame；并排和统一视图都支持 | M3 | ✅ |
| Diff 行号 gutter 右键菜单（与 AS 一致）：Annotate with Git Blame、Show Diff in Separate Window（独立窗口打开同一 diff）、Show Whitespaces、Show Line Numbers、Show Indent Guides、Soft-Wrap、Highlighting Level（All Problems / Syntax / None）、Breadcrumbs（Top / Bottom / Don't Show，每侧显示光标处的声明链，XML 显示标签链，可点击跳转）、Align Changes In Side-by-Side Diff | M4 | ✅ |
| 文件查看器里的变更标记（gutter）：点击看 diff、回滚 hunk、stage hunk | M4 | ✅（行号旁的 gutter 竖条：新增绿、修改蓝、删除处灰色楔形；点击弹出 AS 式变更弹窗：上一处 / 下一处（循环）、Rollback（可撤销）、Show Diff、Copy、Stage（只把这块写入 index，其它已暂存内容保留），下方显示 HEAD 里的原内容；Esc 或点外面关闭，打字时自动关闭；Rollback Lines（Ctrl+Alt+Z）；未版本控制的文件像 AS 一样没有变更标记；右键行号 gutter 的菜单见下一行） |
| 编辑器行号 gutter 右键菜单（与 AS 一致）：Annotate with Git Blame / Close Annotations、Add / Remove Bookmark（F11）、Add Mnemonic Bookmark… / Edit Mnemonic…（Ctrl+F11）、Soft-Wrap、Configure Soft Wraps…、Appearance（Show Line Numbers / Gutter Icons / Indent Guides / Whitespaces）、Configure Gutter Icons…（Settings › Editor › Gutter Icons） | M4 | ✅ |
| 书签：F11 切换、Ctrl+F11 选助记符（1–9、0、A–Z，被占用的会移过来）、Shift+F11 书签列表（没有书签时也打开，像 IntelliJ 一样显示 “No bookmarks added.” 和添加提示）、Ctrl+数字跳到对应助记符书签；gutter 显示书签图标或助记符方框；编辑时书签跟着所在行移动；跨会话保存在 settings 目录 bookmarks.json；2026-12-08 起有 Bookmarks 工具窗口（左侧工具窗口条，Alt+2 / macOS ⌘2）：像 IntelliJ 一样树形列出以项目名命名的书签列表 › 文件（文件名 + 灰色目录，文件书签带书签图标或助记符）› 行书签（书签图标或助记符方框 + 灰色 “行号: ”，按文件分组，按添加顺序），加删书签时即时刷新；双击 / Enter 跳过去，Delete 删除选中的书签（文件节点删掉该文件的全部书签），←→ 折叠 / 展开；没有书签时显示 “No bookmarks added.” 和添加提示；Find Action、键位表里也有。没做：多个书签列表、书签描述、拖动排序、不分组的视图选项、预览面板。Linux 实测 | M4 | ✅ |
| Show Current Revision | M4 | ✅（编辑器右键 Git → Show Current Revision，在 Log 中选中最后修改该文件的提交） |

## 8. 交互式 Rebase 及其他操作

| 功能 | 阶段 | 状态 |
|---|---|---|
| 交互式 Rebase 对话框：pick / reword / edit / squash / fixup / drop，拖拽排序，右侧提交详情，Unite（合并多行） | M3 | ✅（与 AS 对齐：Pick、Stop to Edit、Reword、Squash、Fixup、Drop 作用于所有选中行；单击 / Ctrl·Cmd 单击 / Shift 单击多选；选中多行时 Squash、Fixup 变成 Unite，把选中的提交移到最旧那条上方合成一个，Squash 合并所有提交信息；可一次拖动多行，蓝线指示落点；左侧图形列显示操作（合并的提交用色线连到目标，丢弃的提交离开主线）；双击行即 Reword 并聚焦信息框；快捷键 Alt+P / E / R / S / F / D、Delete、Alt+↑ / ↓ 移动、↑ / ↓ 选择） |
| Rebase 对话框（git rebase 全部选项：--onto、--interactive、--rebase-merges、--keep-empty…） | M3 | ✅ |
| Merge 对话框（--no-ff、--ff-only、--squash、-m、--no-commit、--allow-unrelated-histories） | M3 | ✅ |
| Cherry-pick（多选）、冲突处理 | M3 | ✅ |
| Reset HEAD 对话框 | M2 | ✅ |
| Tag：新建（轻量/附注、指定提交）、删除、推送 | M2 | ✅（新建；分支弹窗 Tag 子菜单：Push to <remote>、Delete、Delete on <remote>） |
| 补丁：Create Patch / Apply Patch（含预览） | M4 | ✅（本地改动含未跟踪文件；Apply 先直接应用，失败时三方合并；像 AS 一样把补丁新建的文件加入 Git，改动放进 “Add to changelist” 选的变更列表（暂存区模式下无此项）；剪贴板） |
| Worktree：列表、新建、删除、打开 | M5 | ✅（Git 工具窗口 Worktrees 标签页：列表、New Worktree…、Open、Open in New Window、Delete；菜单入口） |
| Submodule：识别、更新 | M5 | ✅（Submodules 标签页：状态、Update / Update All / Sync、打开或新窗口打开；diff 显示 Subproject commit（含 -dirty）；子模块图标；Update Project 时跟随更新） |
| Git 控制台（Console 标签页）：执行过的 git 命令及输出 | M1 | ✅（每条 “时:分:秒.毫秒: [仓库] git …”，下面是输出，错误红色；像 AS 一样只列出做事的命令，刷新用的只读查询不列；格式串里的控制字符显示为 %x1e；左侧 Soft-Wrap、Scroll to the End、Clear All） |

## 9. 设置（Settings › Version Control › Git）

| 设置项 | 阶段 | 状态 |
|---|---|---|
| Settings 对话框结构 | M2 | ✅（左侧搜索框 + 设置树：Appearance & Behavior › Appearance、Keymap、Editor › General / Font、Version Control › Commit / Directory Mappings / Git / GitHub / GitLab、Languages & Frameworks；搜索按页名和选项文字过滤并高亮命中项；Cancel / Apply / OK。2026-12-07：Editor › General 和 IntelliJ 一样有下一级：Appearance（行号、空白、缩进线）、Auto Import、Code Folding、Console（控制台缓冲区）、Editor Tabs、Gutter Icons 都挂在 General 下面，General 自己只剩 Soft Wraps 和 Highlight on Caret Movement；搜到子页时 General 灰色显示在上面。Linux 实测） |
| Keymap 页 | M2 | ✅（2026-12-08 照 AS 的 Keymap 页重做：预设下拉列出 IntelliJ 自带的 keymap（`assets/keymaps` 是 IntelliJ 原始 XML，按 `parent` 继承，名字以 “Mac OS X” 开头的 keymap 对继承来的快捷键互换 Ctrl / Meta）；和 AS 一样只列本系统的：Windows 上 Windows、Eclipse、Emacs、NetBeans、Sublime Text、Visual Studio，macOS 另有 macOS、IntelliJ IDEA Classic、macOS System Shortcuts、Eclipse (macOS)、Sublime Text (macOS)，Linux 另有 XWin、GNOME、KDE；默认 keymap 同 AS（Windows：Windows，macOS：macOS，Linux 按 XDG_CURRENT_DESKTOP 选 GNOME / KDE / XWin），默认的排第一，其余按名字，副本排在原 keymap 之后。齿轮菜单 Duplicate… / Rename… / Restore Defaults / Delete…（改名、复制在下拉处原地输入）。动作树按 AS 的顶层目录（Editor Actions、Main Menu › File / Edit / View / Navigate / Code / Refactor / Build / Run / Git / Window / Help、Tool Windows、External Tools…），约 170 个动作对应到 IntelliJ 的动作 id；展开 / 收起全部、搜索动作名、Find Actions by Shortcut（按下快捷键过滤）；右键 Add Keyboard Shortcut（First / Second stroke，实时列出冲突，确定时问 Remove / Leave）、Remove 某个快捷键、Reset Shortcuts，双击或铅笔按钮也能加；和父 keymap 不同的动作显示为蓝色。改内置 keymap 时像 AS 一样先自动建 “<名字> copy”。Apply / OK 才生效：所有列出的动作按选中的 keymap 重新绑定，存 `keymaps.conf`（旧的 keymap.conf 首次启动时转成默认 keymap 的副本）。光标移动、选择、退格、撤销 / 重做、剪切 / 复制 / 粘贴等编辑器基础动作也跟着 keymap（作用于所有文本框，如 Emacs 下 Ctrl+B 左移）。空编辑区提示和 Find Action 里的快捷键跟着当前 keymap。没做：鼠标快捷键、缩写、Quick Lists、AS 自有动作（Logcat、Device Manager 等）在其他 keymap 里的键仍用 Junction 内置的。Linux（Xvfb）实测切换 Eclipse、加快捷键、改名；Windows / macOS 需真机验证） |
| Editor 页 | M2 | ✅（General：软换行、行号、空白、缩进线，作用于文件编辑器和 diff / merge 查看器，改动即时生效；Font：字号，作用于编辑器、diff、merge，行高 1.6 倍） |
| Git 可执行文件路径 + Test 按钮 | M2 | ✅（设置里填写路径，留空为 PATH 中的 git；Test 显示 git 版本或错误） |
| 启用暂存区 | M2 | ✅ |
| 提交前警告 CRLF、警告 detached HEAD、大文件 | M3 | ✅（CRLF 的 Fix and Commit 像 AS 一样写全局 core.autocrlf；detached HEAD 用 AS 的提示文字；大文件：Settings › Version Control › Commit 的 “Warn about files larger than N MB”，默认 50 MB，可关闭） |
| Cherry-pick 后缀、Commit and Push 时显示 Push 对话框、在所有根上执行分支操作 | M3 | ✅（“Add the 'cherry picked from <hash>' suffix…”：所选提交已在受保护分支的远程分支上时加 -x；“Show Push dialog for Commit and Push” 及 “Show only for commits to protected branches”，关闭时直接推送当前分支；“Execute branch operations on all roots”） |
| Update method（Merge / Rebase）、Clean working tree using（Stash / Shelve） | M2 | ✅ |
| 推送被拒时自动更新、Force push 受保护分支列表 | M3 | ✅ |
| GPG 签名配置 | M4 | ✅（Commit Options → Configure…：列出 secret key，写入仓库 commit.gpgSign / user.signingKey） |
| 使用 credential helper | M2 | ✅（“Use credential helper”，默认开；关闭后只用 Junction 的凭据提示（askpass）；主机有已登录的 GitHub / GitLab 账号时 askpass 直接回答账号名和 token，不弹窗） |
| 定期检查新的远程提交（incoming） | M4 | ✅（设置 › Update branch info：每 N 分钟（默认 10）后台静默 fetch；分支弹窗、Log 分支树、标题栏分支组件显示 ↓incoming ↑outgoing） |
| Directory mappings（多根） | M5 | ✅（Settings › Version Control › Directory Mappings，Git 菜单也可打开；自动检测嵌套仓库和已初始化子模块，嵌套仓库不再显示为未版本控制目录；Add Root / Remove / Restore；Update Project 更新所有根） |
| 多仓项目（AS 对齐，2026-10-11） | M5 | ✅ Directory Mappings 与 AS 一致（Directory/VCS 表、+/−、Enable automatic mapping detection：开启时嵌套仓库自动成为根，关闭时右下角提示 Unregistered VCS roots detected：Add Roots / Configure / Ignore）；映射的目录不是仓库时提示 VCS root configuration problems（Configure…）；Log Paths 筛选列出各根并带根颜色色块；Commit/Changes 多仓默认按仓库分组，仓库节点带同色色块和分支；打开非仓库文件夹即为多仓项目（并列仓库，首次打开自动注册）；嵌套根；Commit/Log 跨根；Push 对话框按根分组（各自目标分支、New 标记、跳过无提交的根）；Fetch/Update 所有根，单根失败不影响其他根；冲突在所在根打开合并工具和横幅；Merge/Rebase/Pull/Stash/Tag/Reset 对话框 Git Root 选择；Stash/Shelf 列出所有根；Create/Apply Patch 跨根（项目相对路径）；编辑器/项目窗口 Git 操作走文件所在根，当前仓库跟随所选文件；分支弹窗同步分支控制（Checkout&Rebase/Merge/Rebase/Pull/Update/Rename/Delete）。分支弹窗 Common Local/Remote Branches；同步 Checkout 部分失败可 Rollback；跨仓 Undo Commit；多仓 Apply Patch 也把改动放进所选 changelist；外层仓库忽略掉的嵌套根目录在 Project 窗口只显示该根自己的文件（2026-10-21）。详见 reports/多仓对比与测试-2026-10-11.md |
| Commit 设置：非模态提交、清理提交信息、右边距、首行长度 | M3 | ✅（“Use non-modal commit interface” 关闭后 Ctrl+K 打开模态 Commit Changes 对话框，像 AS 一样没有 Commit 工具窗口（stripe 按钮隐藏），Git 工具窗口多出 Local Changes / Shelf / Stash 标签，Alt+0 打开 Local Changes；Run Git hooks / Sign-off / Clean up；首行长度计数，超限变红） |
| Log 设置：日期格式、显示/隐藏列 | M2 | ✅（View Options 的列、日期格式、引用、高亮、排序都保存在设置文件中） |

## 10. 托管平台集成（Android Studio 自带的 GitHub/GitLab 插件）

| 功能 | 阶段 | 状态 |
|---|---|---|
| 账号登录（OAuth / Token） | M6 | 🟡（Token 登录，支持 github.com、GitHub Enterprise、gitlab.com 与自建 GitLab（账号对话框选 GitHub / GitLab）；账号存 accounts.json（权限 600）；OAuth 浏览器登录需注册 OAuth App，未做） |
| Pull Requests 工具窗口：列表、详情、diff 评论、审批、合并 | M6 | ✅（列表 + Open/Closed/All + 搜索；详情：描述、标签、文件，本地 diff（fetch refs/pull/N/head）；Timeline：评论、审查、行评论展示，发评论；Approve / Request Changes（正文为空时提示）；Merge… / Squash and Merge… 先编辑合并提交信息，Rebase and Merge… 先确认；Checkout；Create Pull Request（同一分支已有 PR 时提示并不重复创建）；列表另有 Author / Label / Assignee / Review 筛选，详情显示彩色标签、Reviewers、Assignees；PR diff 点新侧行号加行评论，已有评论以内联讨论串显示在行下方，可 Reply。GitLab 仓库显示为 Merge Requests 工具窗口：MR 列表、详情、文件 diff、Timeline（含系统消息）、评论与行评论（discussion）、Approve、Merge / Squash / Rebase、Checkout（merge-requests/N/head）、Create Merge Request（Draft 前缀），编号显示为 !N；MR 列表筛选 Author / Label / Assignee / Reviewer，Review 菜单按审批查询（Not approved / Approved / Approved by you / Review requested from you；GitLab API 无 Changes requested 查询）） |
| Share Project on GitHub、Create Gist | M6 | ✅（Git › GitHub / GitLab 菜单：Share Project、Create Pull Request、View Pull Requests、Open on GitHub、Create Gist、Manage Accounts；Share：建仓库、加 remote、无提交时先选初始提交的文件和提交信息、push -u；Gist：编辑器选区/整文件或 Commit 面板文件，Secret / 打开浏览器 / 复制 URL） |

## 11. 代码索引与跳转（M7）

内置索引（tree-sitter）始终可用，语言服务器（LSP）装了就叠加使用。跨语言桥接由自有索引解析。

| 功能 | 阶段 | 状态 |
|---|---|---|
| 符号索引：Kotlin、Java、C、C++、Objective-C、Rust、Swift、Dart、Go、V、JavaScript、TypeScript、Python | M7 | ✅（tree-sitter 解析；git ls-files 列表；按大小与修改时间增量更新，多线程；缓存在 .git/junction/index.json；保存文件立即重建该文件；状态栏显示进度与“N files, M symbols indexed”） |
| 跨语言桥接 | M7 | ✅（JNI：Java/Kotlin `native` ↔ C/C++ `Java_包_类_方法`（含 _1 等转义）与 RegisterNatives；Dart FFI `lookupFunction`/`@Native` ↔ C/Rust `extern "C"`/`#[no_mangle]`；Rust `extern "C"` 声明 ↔ C 实现；Swift `@_cdecl`/`@objc` ↔ ObjC/C；Go `//export` 与 cgo `C.name`、V `C.name` ↔ C；C 头文件原型 → 跨 ABI 的实现） |
| Go to Declaration（Ctrl+B / Ctrl+点击 / F12） | M7 | ✅（顺序：桥接 → LSP → 索引；多个目标弹出 Choose Declaration 列表（↑↓ 选择、Enter 跳转，右侧显示位置，库文件显示“库名 › 路径:行”）；光标在声明本身上时改为列出用法（只有一处直接跳过去）；找不到时给信息提示；目标不在视野内时滚到编辑器中部；Ctrl 悬停下划线） |
| Ctrl+点击弹窗位置 | M9 | ✅（同 AS Windows：Ctrl+点击有多个目标时 Choose Declaration 在鼠标处弹出；点在声明本身上时在鼠标处弹出 Usages 列表（只有一处直接跳）；Ctrl+B 的弹窗出现在光标下方；Ctrl 悬停声明名也有下划线） |
| Ctrl+点击覆盖所有标识符 | M9 | ✅（对齐 AS：命名参数（`key = key` 的左边）跳到被调函数的参数，即使作用域里有同名的参数或局部变量（2026-12-08，以前跳到外层同名参数）；函数参数、局部变量、lambda/for/catch 变量按作用域解析，跳到声明；在这些声明上 Ctrl+点击列出作用域内用法；Kotlin 主构造器 `val`/`var` 参数作为属性索引，`obj.x` 可跳；类名/类型注解/返回类型/父类型跳到类定义；成员调用按接收者类型优先；C 系原型只在没有定义时才算声明。覆盖 Kotlin/Java/C/C++/Rust/Swift/Dart/Go/TS/JS/Python 等。`this`/`self`/`Self`（含 `this@Label`、Kotlin 扩展函数的接收者）跳到所在类型，`super`（含 `super<T>`）跳到父类；`this.x`/`super.x`/不带限定的成员调用沿继承层级找最近的声明；Kotlin `it` 和 Swift `$0` 跳到 lambda 的 `{`，Kotlin 访问器里的 `field` 跳到属性；命名参数（Kotlin/Python `x = 1`、Swift/Dart `x: 1`）跳到函数或构造器的参数） |
| 实现标记弹窗与库源码导航 | M9 | ✅（对齐 AS：gutter 实现/覆盖标记的弹窗标题带签名和数量（Kotlin 为 "Choose Implementation of onCreate(Bundle?) (6 found)"），居中加粗；每行类图标 + 可见性图标 + 类名（包名），右侧模块名（如 My_TV.app.main，取 settings.gradle 的 rootProject.name + 模块 + source set）或库名（Gradle: …@aar (classes.jar)）；项目在前、库在后；标题栏右侧 Open in Find Tool Window 把列表放到 Find 工具窗口。库里的子类、实现也进入标记和列表；在库源码里 Ctrl 点击声明、Find Usages 会同时搜项目和该库） |
| Go to Implementation(s)（Ctrl+Alt+B，macOS ⌥⌘B） | M9 | ✅（2026-12-06：光标在接口、类或方法的声明或任意用处上（比如参数类型 `UserDataRepository`、调用 `repo.setTopicIdFollowed(…)`），只有一个实现时直接跳过去，多个时在光标下方弹出和左边栏实现标记一样的 “Choose Implementation of setTopicIdFollowed(String, Boolean) (3 found)” 列表（可 Open in Find Tool Window）；本身不是抽象的类 / 方法排在第一行，和它的子类 / 覆盖方法一起列出；没有实现时提示 “No implementations found”。也在编辑器右键菜单、Find Action 和 Help › Keyboard Shortcuts 里。Linux 实测，Windows / macOS 需真机验证） |
| Go to Type Declaration（Ctrl+Shift+B，macOS ⇧⌘B） | M9 | ✅（2026-12-10：照 IntelliJ 的 GotoTypeDeclarationAction：光标在变量、参数、属性、字段或函数上（声明或任意用处），跳到它的类型（函数是返回类型）的声明，泛型只看最外层（`Flow<List<News>>` 跳 `Flow`）；类型从声明的文字里读：Kotlin / TS / Swift / Rust / Python 写在名字后面的 `: Type`，Java 写在名字前面的类型，没写时看是不是构造调用（`val repo = Repo()`、`var repo = new Repo<>()`），再按那个文件的 import 找到类；光标在类上就是类自己，枚举常量是它的枚举类；找不到时什么都不做。也在编辑器右键菜单 Go To、Find Action、Keymap 和 Help › Keyboard Shortcuts 里。没做：只靠推断才知道的类型（`val x = repo.load()`）、没下载源码的库类型。Linux 实测，Windows / macOS 需真机验证） |
| Go to Test（Ctrl+Shift+T，macOS ⇧⌘T） | M9 | ✅（2026-12-10：照 IntelliJ 的 GotoTestOrCodeHandler / JavaTestFinder：从普通类（光标所在的最外层类，类外时取文件里第一个类，没有类时用文件名）找名字里含它的测试类（测试目录 src/test、androidTest、testDemo 等里的类，或名字像测试的），按 IntelliJ 的 calcTestNameProximity 排，弹出 “Choose Test for X (N found)”，最后一行是灯泡图标的 “Create New Test…”（打开 Generate › Test… 的 Create Test 对话框），没有测试时只有这一行；从测试类按 collectPossibleClassNamesWithWeights 把类名拆成词找被测类（`NiaAppStateTest` → `NiaAppState`、`AppState`、`State`…，长的优先），一个直接跳，多个弹 “Choose Test Subject for X (N found)”，没有时提示 “No test subjects found”；非 Java / Kotlin 文件没有 Create New Test…。也在编辑器右键菜单 Go To、Find Action、Keymap 和 Help › Keyboard Shortcuts 里。没做：不看测试框架注解，只看目录和名字。Linux 实测，Windows / macOS 需真机验证） |
| Go to Super Method（Ctrl+U，macOS ⌘U） | M9 | ✅（2026-12-10：照 IntelliJ 的 GotoSuperAction（Kotlin：KotlinGoToSuperDeclarationsHandler）：光标在函数 / 方法 / 属性里（包括函数体内任意位置），跳到它覆盖或实现的最近一层声明（和左边栏 I↑ / O↑ 一样）；在类里（不在成员里），跳到它继承或实现的类型，按声明里的顺序；只有一个直接跳，多个时在光标下方弹出选择列表，标题 Kotlin “Choose Super Function / Property / Class or Interface”、Java “Choose super method / class or interface”；没有上层声明时什么都不做。也在编辑器右键菜单 Go To、Find Action、Keymap 和 Help › Keyboard Shortcuts 里。没下载源码的库类型（比如 `CoroutineWorker`）不在索引里，不列出。Linux 实测，Windows / macOS 需真机验证） |
| Next / Previous Method（Alt+↓ / Alt+↑，macOS ⌃↓ / ⌃↑） | M9 | ✅（2026-12-10：照 IntelliJ 的 MethodDownHandler / MethodUpHandler：光标跳到下一个 / 上一个别的行上的停靠点，跳转进导航历史（Back 能回来）；Java 照 JavaMethodNavigationOffsetProvider 停在方法、构造函数、类名和类的右花括号，不停在字段；其他语言停在 Structure 里的每个元素（Kotlin 的属性和主构造函数里的 val / var 参数也停）；主菜单 Navigate › Navigate in File、Find Action、keymap 都有。Next Edit Location（IntelliJ 的 JumpToNextChange，默认无快捷键）：Last Edit Location 往回走以后再往前走。Linux 实测） |
| 括号配对高亮和 Move Caret to Matching Brace（Ctrl+Shift+M，macOS ⌃M） | M9 | 🟡（2026-12-10：照 IntelliJ 的 BraceHighlightingHandler / BraceMatchingUtil：光标挨着 `(` `)` `[` `]` `{` `}` 时，这个括号和配对的括号加新 UI 的 MATCHED_BRACE_ATTRIBUTES 背景（暗色 #43454A、亮色 #93D9D9），挑括号的顺序照 IntelliJ（光标前的右括号、光标后的左括号、光标前的左括号、光标后的右括号），光标和括号之间只隔空格 / Tab 时也高亮（先往回找，不在行尾时再往前找）；注释和字符串里的括号不算；在后台算，大于 2MB 的文件不算。Move Caret to Matching Brace 照 MatchBraceAction：在括号上就跳过配对（左括号跳到右括号后面，右括号跳到左括号前面），否则跳到包住光标的最近的左括号；在 Navigate › Navigate in File、Find Action、keymap 里。和 AS 不同：括号没有加粗（暗色主题 IntelliJ 会加粗），没配对的括号不标红，Java 泛型的 `<>` 和 XML 标签不算。Linux 实测） |
| 编辑器 gutter 实现/覆盖图标 | M9 | ✅（行号与折叠图标之间，IntelliJ 官方图标：接口/抽象成员有实现时绿色 I↓，类有子类、方法被覆盖时蓝色 O↓，实现接口成员绿色 I↑，覆盖父类成员蓝色 O↑；点击一个目标直接跳，多个在鼠标处弹出 Choose Implementation / Subclass / Super Method 列表；继承关系来自索引：Java/Kotlin/Swift/Dart/TS/JS/Python/C++/ObjC 的父类型列表、Rust `impl Trait for T`，可传递；Java/Kotlin 里有同名类型时按文件的 import、包、`.*` 导入和 `Job.Factory` 这种带外层类名的写法认出指的是哪个，其他语言按简单名匹配；编辑后自动刷新） |
| Quick Definition（Ctrl+Shift+I，macOS ⌘Y） | M7 | ✅（2026-12-06：不离开当前文件，在光标下方弹出光标处符号声明的源码：标题是文件名和目录，内容带语法高亮、只读，连同上面的注解和文档注释，最多 60 行；Enter 打开源码并关闭弹窗，Esc 关闭。Find Action 和 Help › Keyboard Shortcuts 里也有。多个声明（重载、同名声明）时照 IntelliJ 的 `DefinitionSwitcher` 翻页（2026-12-10）：标题换成位置下拉（“ThumbExt.kt:48”，展开列出各声明的文件、行和目录）和 ◀ “2/4” ▶，← / → 循环切换，Enter 打开当前这个；弹窗高度按最长的那个定，翻页不跳；光标靠窗口右边时弹窗不再伸出窗口。Linux 实测（Xvfb，nowinandroid 的 ForYouScreen.kt 第 240 行 `rememberDraggableScroller`：四个重载 1/4…4/4，下拉选第二个后 Enter 打开 ThumbExt.kt 第 48 行）。没做：库源码；IntelliJ 下拉右边的 ⋮（Edit Source、Show in Find Window）。Linux 实测，Windows / macOS 需真机验证） |
| Quick Documentation（悬停） | M7 | ✅（LSP hover，否则照 IntelliJ 显示完整声明（注解、多行参数、返回类型或父类型，到函数体 / Kotlin 的 `=` / Java 的 `;` 为止）、KDoc / Javadoc（`[链接]`、`{@code}`、`{@link}`、`<p>` 转成文字，`@param` / `@property` / `@return` / `@throws` / `@see` 等放在 Params: / Properties: / Returns: / Throws: / See Also: 下）和位置（2026-12-08，`index::quick_doc`；以前只有声明那一行，多行签名被截成 `fun f(`）；参数、局部变量和命名参数按 Ctrl+B 的解析显示：`name: Type`（Java 为 `Type name`，带 `val` / `var` / `vararg`，不带默认值）、函数 KDoc / Javadoc 里这个参数的 `@param` / `@property` 说明，位置写 parameter / local variable（2026-12-08；以前按名字在全工程找，显示成别处同名的属性）；Ctrl+Q（macOS F1）在光标处立刻打开，鼠标移动不关，Esc / 点别处 / 移动光标 / 打字关闭。Linux 实测） |
| Find Usages（Alt+F7） | M7 | ✅（Find 工具窗口，按类别 › 文件 › 行分组；索引 + git grep，注释和字符串字面量里的文本不算（Kotlin / Dart 的 `$x`、Swift 的 `\(x)` 插值算代码），LSP references 标记“verified”；桥接两侧都列出；结果行高亮命中词，同名文件显示目录，右侧 Preview Source 预览选中结果；编辑器里也可 Ctrl+Alt+↓ / ↑ 跳到下一处 / 上一处；2026-10-29 起 Java / Kotlin 没有语言服务器时也只列这个符号的：每处按 Go to Declaration 的解析判断，别的类的同名成员、同名参数 / 局部变量、它们的声明、看不到的模块里的同名类都不列（同 Rename 的语义匹配），父类 / 子类的同名成员照常列。Linux 实测：`Cart.total` 和 `Till.total` 同名，在 `Cart.total` 上 Alt+F7 只列出声明和 `cart.total(10.0, 3)` 两处，`till.total(…)`、`Till` 的声明和局部变量 `total` 不再出现。2026-12-08：Kotlin 参数的用处多一组 “Named argument”，列出全工程调用处的 `f(key = …)`（按 Go to Declaration 判断是不是这个函数的参数）；光标在命名参数上时找的是被调函数这个参数的用处，不再按名字全工程搜。nowinandroid 实测：NiaAppState.kt 的 `deepLinkKey` 参数列出声明、函数体里一处和 MainActivity.kt、NiaAppStateTest.kt 两处命名参数） |
| Find Usages 结果行的高亮（2026-12-09，照 IntelliJ 的 UsageView） | M7 | ✅（每行只标这条用处本身，不再把这一行里所有同名的词都标亮：`timeZoneMonitor = timeZoneMonitor` 在局部变量的结果里只亮右边，在 Named argument 组里只亮左边；`R.string.x` 这类引用标资源名，getter 标 `getName`；同一行有几条用处时合成一行，每条都标出来。位置在后台读文件算，文件已改过或位置不明时退回标所有同名词。同一行的每一处都单独算（2026-12-09，以前 git grep 每行只报第一处，第一处是局部变量声明时 `val navigationState = state.navigationState` 这种行整行丢掉）。Linux 实测（Xvfb，nowinandroid）：`timeZoneMonitor` 参数的 9 条结果高亮都对 |
| 一行里的每一处用处（2026-12-09，照 IntelliJ 每处引用算一条） | M7 | ✅（git grep 每行只报第一处，现在对命中的行再找一遍所有整词出现，逐处判断注释 / 字符串 / 软关键字和是否指向这个符号；同一行有几处时声明按符号所在列认（`fun foo(foo: Int)` 只有函数名算声明）。计数按处算，显示时同一行合成一行；Safe Delete 的用处列表同一行只列一次。Linux 实测（Xvfb，nowinandroid）：`NiaAppState.navigationState` 属性的用处多了测试里 `val navigationState = state.navigationState` 两行（82 → 86 条候选），只亮右边；性能：`Composable` 255 条 44.6 ms（master 46 ms）） |
| Show Usages（Ctrl+Alt+F7，macOS ⌥⌘F7，Linux Ctrl+Alt+7） | M7 | ✅（2026-12-05：光标在声明或任意用处上，在光标下方弹出 “Usages of X   N usages” 列表，和在声明上 Ctrl+B 的弹窗相同；只有一处时直接跳过去；Linux 用 IntelliJ “Default for XWin” keymap 的 Ctrl+Alt+7，因为 X 把 Ctrl+Alt+F7 当成切换终端；Find Action 和 Help › Keyboard Shortcuts 里也有。Linux 实测，Windows / macOS 需真机验证） |
| Kotlin 软关键字不算用处（2026-12-05） | M7 | ✅（注解的使用处目标 `@get:` / `@set:` / `@field:` / `@file:` 等，以及属性访问器 `get() = …`、`get(): T {`、`set(value) {`、`private set`，不再算作名为 `get` / `set` / `field`… 的符号的用处：Find Usages、Show Usages 不列，Rename 不改。nowinandroid 里 `lazyStats.get()` 的用处从 176 条降到 80 条。Linux 实测） |
| 光标处标识符的用处高亮（IntelliJ 的 Highlight usages of element at caret，2026-12-06） | M7 | 🟡（光标停在标识符上约 250ms 后，文件里它的每一处加底色：读用灰绿、写（声明、赋值、`+=`、`++`，Kotlin / Swift / Rust / TS / Python 的 `name: Type`）用暗红，浅色主题用淡紫 / 淡粉，颜色取自 IntelliJ 的配色方案；关键字、注释和字符串里的词不高亮；打字时清掉。2026-12-06 起 Java / Kotlin 按语义区分同名符号：参数、局部变量只高亮它作用域里的用处（命名参数 `f(key = key)` 的左边不算，光标在左边时只高亮它自己，2026-12-08），成员和类型按 Find Usages 同样的判断（索引 + Go to Declaration）去掉别的类的同名成员和同名局部变量（超过 1000 处时按名字）；查找在后台线程，Signal 7600 行的 MessageTable.kt 上约 10–15ms。Settings › Editor › General › Highlight on Caret Movement 里的 “Highlight usages of element at caret” 可关（默认开，和 IntelliJ 一样；Ctrl+Shift+F7 不受影响）。高亮的各处也在编辑器右侧的 error stripe 上标出（见下一行）。没做：其他语言仍按同名整词。Linux 实测） |
| Highlight Usages in File（Ctrl+Shift+F7，macOS ⇧⌘F7，2026-12-06） | M7 | ✅（光标处符号在文件里的各处用搜索结果颜色高亮（读绿、写红，浅色主题紫 / 粉）并保留，光标移开不消失；F3 / Shift+F3 选中下一处 / 上一处（绕回），Esc 或在某处再按一次时清掉；照 IntelliJ（`addRangeHighlight` 的 `hideByTextChange` 为 false）打字不清，高亮跟着文本移动，删掉的那处不再算（2026-12-09）；没有用处时提示。Find Action 和 Help › Keyboard Shortcuts 里也有。Java / Kotlin 按语义区分同名符号（同上一行）。IntelliJ 的 “N usages found” 写在状态栏的 info 文字里，新 UI 默认导航栏在状态栏时不显示，所以不做。Linux 实测（Xvfb，nowinandroid：NiaAppState.kt 里对 `navigationState` 按 Ctrl+Shift+F7 后在上面插一行，各处高亮跟着下移，Esc 清掉）） |
| 编辑器 error stripe（IntelliJ 滚动条旁的标记条，2026-12-06） | M7 | 🟡（编辑器右边一条 10px 宽的标记条：错误（红）、警告（黄）和光标处 / Ctrl+Shift+F7 高亮的用处（读灰绿、写粉，浅色主题紫 / 粉）按所在行在全文件中的位置画短横，颜色取 IntelliJ 各属性的 ERROR_STRIPE_COLOR；点击短横（4px 内吸附）或任意位置跳到那一行。Find 栏打开时每个命中所在行也画一道（暗色青、浅色橙，IntelliJ 的 TEXT_SEARCH_RESULT 颜色）；左边 2px 的细条按行范围标出相对上次提交的改动（新增绿、修改蓝、删除灰，和 gutter 一样，IntelliJ 默认也在 stripe 上显示）；行书签也画一道（暗色米白、浅色黑，IntelliJ 的 BOOKMARKS_ATTRIBUTES）。鼠标停在标记上弹出提示：那一行的行号和内容，下面每个标记一行（错误 / 警告的信息、Usage / Write usage、Added / Modified / Deleted lines、Bookmark、Search result，带颜色块），同一处最多列 4 行。标记条顶上（编辑器右上角）是 IntelliJ 的 inspection 小部件：有错误 / 警告时显示红、黄图标和数量，没有问题时显示绿勾，悬停提示 “1 error, 2 warnings. Click to open Problems”，点击打开 Problems 工具窗口；有错误或警告时计数后面一直显示 IntelliJ 的 Previous / Next Highlighted Error 两个按钮（新 UI 的 chevron 图标，提示 “Next Highlighted Error  F2”，和 F2 / Shift+F2 一样跳过去并显示描述，2026-12-09）；标记从小部件下面开始画。鼠标在标记条上指着编辑器没显示的行时，左边弹出那一段代码的预览（IntelliJ 的 code lens，`EditorFragmentRenderer`，2026-12-09）：上下各 5 行，带行号和语法高亮，和编辑器一样宽，指着的行对着鼠标，那几行的错误 / 警告描述画在行尾的黄框里；第一次停 300ms 后出现，之后跟着鼠标走，移开或打字就消失；指着的行在视口里时照旧显示标记的提示。Settings › Editor › General › Appearance › Code Assistance 的 “Show code lens on scrollbar hover” 可关（默认开）。鼠标停在小部件上弹出 IntelliJ 的 TrafficLightPopup（可以移进去，2026-12-09）：上面是 “1 error, 2 warnings” / “No problems found”，下面 “Highlight: All Problems ⌄”，点开选 None（No highlighting）/ Syntax（只显示语法错误）/ All Problems，按文件生效（编辑器波浪线、标记条、F2、Problems 窗口都跟着变），None 时小部件换成 IntelliJ 的 inspectionsTrafficOff 图标，弹窗写 “No analysis has been performed / Highlighting disabled”；级别只记到退出（IntelliJ 存在工作区里）。弹窗右上角的 ⋮ 菜单（IntelliJ 的 `TrafficLightPopup.MenuAction`，2026-12-09，在弹窗里展开，鼠标不用离开弹窗）：“'Next Error' Action (F2) Goes Through” 下选 Problems with Highest Priority（默认，有错误时 F2 只跳错误）/ All Problems（错误和警告都跳），Show Auto-Import Tooltip（按文件开关自动导入提示，只记到退出，和 IntelliJ 一样；非 Kotlin / Java 文件置灰），Compact View（小部件只剩一个最严重级别的图标，没有数量和上下箭头，点击和悬停照旧），前一项和 Compact View 保存在设置里。没做：⋮ 里的 Configure Inspections…（Junction 没有 Inspections 设置页）；lens 只按预览这几行重新着色，块注释从上面开始时颜色可能不对。Linux 实测（Xvfb，nowinandroid：NiaAppState.kt 里写一处语法错误后小部件是 “❗1 ⌃ ⌄”，点 ⌄ 跳到那一行并弹出 “Unexpected tokens”；Scrollbar.kt 在标记条下半部悬停弹出 263–273 行的预览，指着错误标记时预览行尾有 “Unexpected tokens: ->” 黄框；⋮ 菜单里选 All Problems、Compact View 后设置文件写入 `diff_next_error_errors_first=false`、`diff_show_inspection_widget=false`，小部件变成单个红色图标）） |
| Next / Previous Highlighted Error（F2 / Shift+F2）、Show Error Description（Ctrl+F1，macOS ⌘F1），2026-12-06 | M7 | ✅（Ctrl+F1 在光标处（或紧挨在光标前结束的）问题上弹出它的说明，和 F2 跳过去后的弹窗一样，光标一动就收起，光标处没有问题时不弹；F2 / Shift+F2：光标跳到下一个 / 上一个问题的开头，到文件尾 / 头绕回；和 IntelliJ 默认一样先只在错误间跳，没有错误时才跳警告；跳过去后在那里弹出问题说明（同鼠标悬停的提示），光标一动就收起；文件里没有问题时提示 “No errors found in this file”。Find Action 里也有。顺带修了跳到某行时的居中：以前按行号算滚动位置，文件有折叠（默认折起的 import、版权头）时滚过头、目标行在视口上方看不到，Ctrl+G、F2、导航都受影响，现在按显示行算。Linux 实测） |
| Go to File / Class / Symbol（Ctrl+Shift+N / Ctrl+N / Ctrl+Alt+Shift+N；macOS ⇧⌘O / ⌘O / ⌥⌘O） | M7 | ✅（打开 Search Everywhere 对应标签，见第 12 节。macOS 照 IntelliJ 的 macOS keymap 绑 ⌘O / ⇧⌘O / ⌥⌘O（2026-12-07，以前错绑成 ⌘N 等，⌘N 在编辑器里是 Generate，所以唤不出类搜索）；只在 Linux 编译测试，macOS 需真机验证） |
| Navigate Back / Forward（Ctrl+Alt+← / →） | M7 | ✅ |
| Project 工具窗口（Alt+1）、Select in Project View（Alt+F1） | M7 | ✅ |
| Project 窗口视图切换：Project（根节点带绝对路径）/ Project Files / Production / Tests / Open Files / Changed Files | M8 | ✅（Open Files 即当前打开的标签） |
| Project 窗口头部：New（File / Directory）、Select Opened File（准星）、Expand All、Collapse All | M8 | ✅ |
| Project 窗口选择与展开（与 AS 一致） | M9 | ✅（单击只选中，双击、点箭头、→ / ← 或 Enter 才展开/折叠；Ctrl·Cmd+单击增减、Shift+单击按范围选、Shift+↑↓/Home/End/PgUp/PgDn 扩展选区、Ctrl+A 全选；多选时右键菜单的 Cut / Copy / Copy Path / Delete / Git / Create Gist 作用于整个选区，Rename 置灰，选中两个文件时 Compare With…（Ctrl+D）直接比较这两个；把选中项拖到文件夹上弹出 Move（按住 Ctrl 为 Copy）。Commit、Changes、Log 的改动文件与分支树、Shelf、Stash、Find 结果、Repository at … 树同样改为单击选中、双击或点箭头展开） |
| Project 窗口右键里原来置灰的项（2026-10-21）：Find Usages（Alt+F7，Java / Kotlin 文件：查文件里同名类的用法）；Refactor › Move…（F6）/ Copy…（F5）对话框（To directory 相对工程，不存在就建；复制一项时可改 New name；不覆盖已有文件）；Reformat Code（Ctrl+Alt+L）/ Optimize Imports（Ctrl+Alt+O）对文件直接做，对目录先确认，处理其中所有 Java / Kotlin 文件，打开着的文件改在编辑器里（可撤销），其余写盘，右下角提示改了几个文件；Open Module Settings（F4，工程根目录和含 build.gradle 的模块目录）打开 Project Structure；Local History › Show History… / Put Label…；Mark Directory As › Excluded / Cancel Exclusion（排除的目录存在 .git/junction/roots.excluded，Project 窗口显示排除图标，索引、Go to File、Find in Files 都跳过；四种 Root 由 Gradle 决定，置灰）；Repair IDE on File（重新索引选中的文件并按磁盘重载）；Override File Type（文件右键和编辑器标签右键：弹出 “Override File Type for 'x'” 类型列表，选中即按该语言高亮，打开着的编辑器立即切换；按文件绝对路径存在配置目录 file-type-overrides，跨工程有效，文件移动或改名时跟着走；已覆盖的文件改显示 Revert File Type Override）；Analyze › Inspect Code…（先选范围：Whole project / 所在 Gradle 模块 / 当前文件、目录或选中的文件；后台跑语法错误和 Java / Kotlin 未用 import 两项检查，结果进 Problems 窗口新的 “Inspection of …” 标签，双击跳到源码；没问题时提示 “No suspicious code found”；范围里有 Android 模块时再按 Build Variants 选的变体跑 Gradle 的 `lint<Variant>`（多个模块一次 `--continue` 跑完），读 `build/reports/lint-results-<variant>.xml`，问题以 “消息 [IssueId]” 并进同一个标签，结束时提示找到几条；Lint 因错误让任务失败时照样读报告。Lint 部分只用模拟的 gradlew 验证过，需在有 Android SDK 的环境实测）、Code Cleanup…（同样选范围，删掉未用的 import）、Analyze Dependencies…（同样选范围，打开 “Dependencies of …” 依赖查看器：左边范围内的 Java / Kotlin 文件，右边选中文件用到的工程文件（按 import 和包解析，同包同目录的名字也算，点一下打开）和库的包；Signal 的 app 模块 4235 个文件约 0.4 秒） | M9 | ✅ |
| ⋮ › Behavior：Always Select Opened File、Open Files with Single Click（默认双击打开） | M8 | ✅（设置持久化） |
| ⋮ › Appearance：Show Excluded Files（Git 忽略的文件橄榄色显示，展开时按需读盘）、Compact Middle Packages | M8 | ✅ |
| ⋮ › Sort By：Name / Type / Modification Time、Folders Always on Top | M8 | ✅ |
| Speed Search（Ctrl+F 或直接输入）：高亮匹配、↑↓ 跳到上/下一个匹配、Esc 关闭 | M8 | ✅ |
| 文件按 VCS 状态着色（修改蓝、新增绿、未跟踪红），含已修改文件的目录也着色 | M8 | ✅ |
| 键盘导航：↑↓ / ← 收起或回到父目录 / → 展开或进入 / Enter、F4 打开 / Home / End / PgUp / PgDn | M8 | ✅ |
| ⋮ › Edit Scopes、Group Tabs、View Mode、Move to、Resize、Remove from Sidebar、Help；Packages 视图 | — | ❌ 不适用（IDE 窗口布局，Junction 没有） |
| Android 视图（2026-10-29）：Project 窗口标题的视图下拉里第一项 “Android”。每个 Gradle 模块一个节点（嵌套模块写成 `core:data`），下面 manifests（各源集的 AndroidManifest.xml，非 main 的注明 “(debug)”）、kotlin+java（纯 Java 时叫 java；按包列出，各源集合并，测试源集的包注明 “(test)” / “(androidTest)”）、res（按类型分组，同名资源的几个限定符版本合成一个 “strings.xml (3)” 节点，子项注明 “(fr)”、“(hdpi)”）、assets；最后 Gradle Scripts，每个文件注明用途：(Project: x)、(Module :app)、(Project Settings)、(Project Properties)、(Gradle Version)、(Version Catalog)、(SDK Location)、(ProGuard Rules for ":app")。只显示 Build Variants 当前所选变体的源集，换变体立刻更新；双击打开文件，Select Opened File 在这个视图里定位（不在视图里的文件，如 README，切回 Project 视图），Expand All / Collapse All 可用，模块节点有右键菜单。打开的工程有 `src/main/AndroidManifest.xml` 时默认用这个视图（和 AS 一样），在下拉里选过 Project 就记住（设置里的 `project_view`），以后都按 Project 打开。源文件里只有一个和文件同名的顶层类型时显示成类（`MainActivity`，类 / object / 接口图标），Kotlin 文件另有顶层函数或属性时仍显示文件名（`Main.kt`）。没做：生成的 res。Linux 实测：app 有 paid / free 和 debug / release，选 freeDebug 时 kotlin+java › com.example 下 Ads.kt、Config.kt 各一个，双击 Config.kt 打开 src/debug 的；在 Build Variants 换成 paidRelease，视图立刻刷新，双击打开的变成 src/release 的 Config.kt 和 src/paid 的 Ads.kt；va 打开时直接是 Android 视图，非 Android 的 pi2 是 Project 视图，在 va 里选 Project 后重启仍是 Project；res › values › strings.xml (2) 下是 strings.xml 和 strings.xml (fr)；Gradle Scripts 列出 (Project: va)、(Module :app) 等；`object Ads` 显示成带 object 图标的 Ads，`class Unused` 显示成 Unused，只有 `fun main` 的 Main.kt 保持文件名 | M9 | ✅ |
| External Libraries：依赖库与 SDK 源码进入索引（跳转、悬停、Go to Class / File / Symbol） | M9 | ✅（Cargo：`cargo metadata` 按本机平台解析，含 Rust std/core/alloc；Go：go.mod + GOMODCACHE、Go SDK；Dart/Flutter：package_config.json、Dart SDK；Gradle：build.gradle / libs.versions.toml 声明的依赖，沿 .module / POM 传递，解压 Gradle 缓存里的 -sources.jar；Android SDK `sources/android-<compileSdk>`；JDK src.zip（含 Android Studio 自带 JBR）；C/C++/ObjC：从项目 #include 出发沿 NDK sysroot、compile_commands.json、编译器搜索路径、Apple SDK framework 解析头文件；SwiftPM / Xcode DerivedData / CocoaPods / Carthage、SDK 的 .swiftinterface；node_modules（优先 .d.ts）；Python venv / 标准库；V vlib / ~/.vmodules。索引按库缓存在用户缓存目录 Junction/libraries，跨项目共享；生成的超大绑定库只保留类型和函数） |
| 库源码只读打开 | M9 | ✅（标题与状态栏面包屑显示“External Libraries › 库名 › 路径”；库文件里可继续跳转；Select Opened File 定位到 External Libraries 下） |
| 跳转排序 | M9 | ✅（项目符号优先；库符号按文件的 import / use / #include（含被包含头文件）匹配；`x.member` 按 x 的声明类型（局部声明、字段声明行、返回类型）只留该类型的成员；类型位置（`name: String`、`List<T>`、`Foo x`）和非调用处跳到类本身，不列构造函数；Java / Kotlin 的 `import a.b.Name` 只认包 a.b 里的 Name，默认导入的 java.lang / kotlin 不含子包） |
| Project 窗口 External Libraries 节点 | M9 | ✅（与 AS 一致：Project 视图底部，SDK 在前；库名“Gradle: group:artifact:version@aar”、“< Android API 34, extension level 7 Platform >”（灰字 SDK 路径）、“< jbr-21 >”；展开为“xxx.jar  library root”，包名用点号合并（androidx.collection），JVM 源码按类显示（类/接口/枚举/注解/object/抽象类图标，Kotlin 角标，嵌套类可展开，顶层函数显示为 XxxKt），库内区域浅黄底；库文件的状态栏面包屑为“xxx.jar › 包 › 类”） |
| Project 窗口图标与 AS 新 UI 一致 | M9 | ✅（模块文件夹带蓝/绿角标，排除目录橙色文件夹 + 浅黄底，被忽略文件棕色字；Gradle 大象（.kts 带 Kotlin 角标）、Kotlin、Java 类、Markdown “M↓”、properties 齿轮、.gitignore、脚本、文本、XML、JSON、图片各自的图标） |
| 全应用图标与按钮样式与 AS 新 UI 一致 | M9 | ✅（图标直接用 IntelliJ 官方新 UI SVG（Apache 2.0，assets/as-icons），按原色分层渲染、浅色/深色各一套：工具窗口栏、各工具栏、Git/Log/Commit/Diff/Merge、弹窗、搜索、状态栏；工具栏按钮 22px、图标 16px，工具窗口栏图标 20px；悬停/按下底色取 AS ActionButton 的颜色，悬停不改图标颜色） |
| 语言服务器 | M7 | ✅（clangd、rust-analyzer、gopls、jdtls、kotlin-lsp、sourcekit-lsp、dart、v-analyzer、typescript-language-server、pyright/pylsp；按最近的 Cargo.toml / go.mod / pubspec.yaml / settings.gradle 等子项目分别启动；打开文件即预热；服务器忙时 0.6 秒内退回索引结果） |
| 设置 › Languages & Frameworks | M7 | ✅（总开关；每种语言可填自定义命令或 off，显示 Installed / Not found / Index only） |

## 12. 搜索（M8）

对齐 Android Studio / IntelliJ 的 Find 系列。

| 功能 | 阶段 | 状态 |
|---|---|---|
| Find in Files（Ctrl+Shift+F） | M8 | ✅（浮动弹窗：Cc / W / .* 开关（Alt+C / W / X）；File mask 带常用掩码下拉，支持 `!` 排除；过滤器：Anywhere / In Comments / In String Literals / Except …；In Project / Module（含构建文件的目录）/ Directory（可递归、浏览）/ Scope（Project Files、Production、Test、Open Files、Current File、Recently Viewed、Recently Changed、Local Changes）；结果行高亮命中、右侧文件名和行号，下方只读预览；Enter 打开，Pin 后不关闭；选中文字或光标处单词自动填入；“N matches in M files”。2026-12-07：弹窗立即出现，Module 标签的模块列表（要 git ls-files 和找嵌套仓库）改到后台列，大项目不再卡一下才弹出） |
| Replace in Files（Ctrl+Shift+R） | M8 | ✅（替换框；Replace 替换当前行，Replace All 确认后全部替换；正则 `$1` 分组；替换后重建索引、刷新 Commit 列表、重载未修改的编辑器） |
| Open in Find Window（Ctrl+Enter） | M8 | ✅（Find 工具窗口多标签；Found Occurrences › 目录 › 文件 › 行；Group by Directory、全部展开/折叠、上一处/下一处（Ctrl+Alt+↑/↓）、Exclude（Delete）、Rerun；替换标签有 Replace Selected / Replace All；“Open results in new tab”） |
| Find 工具窗口结果多时的渲染（2026-12-09，性能） | M8 | ✅（每帧不再整份复制结果（Find Usages / Find in Files / 列表结果改成共享），分组、文件的条数一遍数完（以前每个新文件都把全部结果再数一遍），排除表不再逐条复制路径。Linux 实测（Xvfb，nowinandroid）：Find in Files 搜 `import` 3629 条，悬停、滚动时每帧准备数据 1.4–3.1 ms → 0.6–1.0 ms；排除一行后分组计数照常更新。没做：行列表每帧仍重建一次） |
| Search Everywhere（双击 Shift） | M8 | ✅（All / Classes / Files / Symbols / Actions / Text 六个标签，Tab 切换；All 每组最多 6 条带“… more”；类结果像 IntelliJ 一样名字后面是包名（嵌套类带外层类），右边是模块名（如 nowinandroid.core.model）或库名；`/` 列出标签命令；`File.kt:12:3` 跳到行列；Include non-project items（All / Classes / Files / Symbols；默认只列项目内的项，勾选或再按一次快捷键才加入库，项目里没有匹配时也列库；Files 还包含被 git 忽略的文件；每次打开重置）；预览（Alt+P）；按语言 / 分组过滤；Open in Find Tool Window。双击 Shift 已实现，走 gpui 的单独修饰键绑定；Linux 测试环境（Xvfb）收不到单独修饰键事件，所以只实测了 Ctrl+N 等入口） |
| 带包名查类 / 符号（2026-12-05） | M8 | ✅（Classes / Symbols / All 标签和 Ctrl+N 里输入 `ui.NiaApp`、`com.google.samples.apps.nowinandroid.ui.NiaAppState`（比如从堆栈复制的全名）、`c.g.s.a.n.ui.Nia` 或 `Outer.Inner` / `Class.member`：最后一段按名字模糊匹配，前面各段依次对上文件最后几级目录（按 JVM 约定就是包）和外层类的开头，大小写不敏感，不能跳级（`nowinandroid.ui` 不匹配 `nowinandroid/core/ui/` 里的类）。包名和目录不一致的 Kotlin 文件匹配不上。Linux 实测） |
| 连续匹配优先（2026-12-05） | M8 | ✅（Search Everywhere / Go to Class / Symbol / File 的打分：能继续连续匹配时却跳到后面的词首去匹配，不再加词首分，所以 `AppState`、`State` 先列 NiaAppState、后列 NiaAppStateTest，和 IntelliJ 一样；`NAS` 这类按词首缩写的查询排序不变。Linux 实测） |
| Find Action（Ctrl+Shift+A） | M8 | ✅（Git、Navigate、Code、Window 几组命令，显示快捷键；2026-12-07：主菜单 File / View / Navigate / Build / Run / Tools / Help 里的命令也能搜到（Settings…、Project Structure…、Get from Version Control…、SDK Manager、Analyze APK…、Edit Configurations… 等），分组列显示菜单路径；支持 IntelliJ 的同义词，搜 “clone” 找到 Get from Version Control…。没做：Git › GitHub / GitLab、Current File 等几项，主题 / Compact Mode 开关。Linux 实测） |
| 匹配规则 | M8 | ✅（IntelliJ 式：查询字符按顺序，每个字符要么紧接上一个命中，要么在词首（驼峰、`_`、`.`、`/`、`-` 之后）；子串也算命中但排在后面） |
| 编辑器内 Find / Replace（Ctrl+F / Ctrl+R），Find Next / Previous（F3 / Shift+F3） | M8 | ✅（编辑器上方查找栏：Cc / W / .* 开关（Alt+C / W / X）、命中数 “3/17”、无结果或正则错误时红色、所有命中高亮当前项加框；↑↓、Enter / Shift+Enter、F3 / Shift+F3；Replace 行：Replace、Replace All（正则支持 `$1`）、Exclude；Esc 关闭（焦点回到编辑器后在编辑器里按 Esc 也关闭）；F3 无查询时用光标处单词） |
| Recent Files（Ctrl+E） | M8 | ✅（IntelliJ Switcher 的样子（2026-12-06）：标题栏左边粗体 Recent Files、右边“Show edited only”（再按 Ctrl+E 也切换）；左栏条带上的工具窗口（按 Alt+数字助记排序），右栏最近文件，当前文件排第一、默认选中第二行，Enter 即切回，文件名按 VCS 状态着色，同名文件后面灰字区分目录；底部一行显示选中文件所在目录，放不下时才从左边截断成 “…”；没有输入框，直接打字 speed search 两栏一起过滤并高亮，Esc 先清搜索；←→ 换栏，Enter 打开文件或激活工具窗口，Delete / Backspace 关掉文件标签并移出列表或隐藏工具窗口；库文件显示库名与目录。Linux 实测） |
| File Structure（Ctrl+F12） | M8 | ✅（当前文件的声明，按容器缩进，可过滤，↑↓ 选择、Enter 跳转；像 IntelliJ 一样标题是文件名。2026-12-08：Kotlin / Java 成员像 IntelliJ 一样带类型：函数 `onCreate(Bundle?): Unit`（参数只写类型，vararg 写在类型前，扩展函数写 `String.trimmed(): String`，`= 表达式` 而没写返回类型的不写），属性 / 字段 `isOffline: Boolean`，Java `get(int, String...): String`，不再在名字后面显示灰色的种类；其他语言仍显示种类；Kotlin / Java 的声明图标后面带可见性小图标（2026-12-10，和 Structure 工具窗口一样）。标题右边的齿轮（照 IntelliJ 的 `FileStructurePopup.createSettingsButton`，2026-12-10）：By Visibility（Kotlin 按 public、internal、protected、private，Java 按 public、protected、包内、private，从声明那一行的修饰词看）、Alphabetically（不分大小写），两个都只在同一层里排、都开时先按可见性再按名字；分隔线下是 Narrow down on typing（默认开；关掉后输入不删行，只选中最匹配的一项），选择记在设置里；Linux 实测（Xvfb，nowinandroid 的 NiaAppState.kt：Alphabetically 后类成员按 currentTimeZone、isOffline… 排，By Visibility 把 private 的 NavigationTrackingSideEffect 排到最后，关掉 Narrow down 后输入 `cur` 列表不变、选中 currentTimeZone）。齿轮和标题之间是 IntelliJ 的工具条（2026-12-10）：左边 “Inherited members (Ctrl+F12)” 复选框（弹窗开着时再按 Ctrl+F12 也切换，macOS ⌘F12；选择记住），勾上后每个类下面多出超类型里声明、这个类没声明的成员（按名字比，最近的超类型优先，超类型的超类型也算，不含嵌套类型、构造函数和 private 成员），灰色，后面写 “→超类型名”，点击跳到超类型里的声明；超类型要在项目或已索引的库源码里才找得到（Kotlin 的 Any、Java 的 Object 不算）。Linux 实测（Xvfb，nowinandroid 的 MainActivityViewModel.kt：Loading 下面灰色列出 shouldKeepSplashScreen() →MainActivityUiState 等四项，Success 下面只多 shouldKeepSplashScreen()）。没做：靠推断的类型（没写出来的不显示），弹窗不能拉宽，长签名被截断） |
| Structure 工具窗口（Alt+7，macOS ⌘7，2026-12-08） | M8 | ✅（左侧工具窗口条上的 Structure 按钮，树形显示当前编辑器文件的声明：根是文件，类下面是成员，可折叠；像 IntelliJ 默认开着的 Navigate with Single Click 一样，单击或用方向键选中就在编辑器里跳到声明、焦点留在工具窗口，Enter / 双击跳过去并把焦点交给编辑器，←→ 折叠 / 展开或到父节点；标题栏 View Options（眼睛图标，照 IntelliJ 新 UI 的 `StructureViewComponent.getViewActions`，2026-12-10）、⋮、Hide；切换编辑器跟着换文件，索引更新后刷新；没有声明或没打开文件时显示 “No structure”。Find Action、Help › Keyboard Shortcuts 里也有。成员和 File Structure 一样带参数和返回类型（2026-12-08）。图标照 IntelliJ 元素自己的图标（2026-12-09，Kotlin 的 KotlinIconProvider PSI 版）：类型和 Project 窗口一样分 Kotlin / Java、抽象类、`object`、注解、接口、枚举；Kotlin 属性按 `val` / `var` 是 FIELD_VAL / FIELD_VAR，函数分扩展（Function）、抽象成员（抽象方法图标，先于 suspend）、`suspend` 成员 / 顶层函数；File Structure（Ctrl+F12）、Search Everywhere 的 Symbols / Classes 标签同样。Linux 实测（Xvfb，nowinandroid）：NiaAppState.kt 的类带 Kotlin 角标、属性是 FIELD_VAL；Symbols 搜 `setTopic`，`UserDataRepository` 里的是抽象方法图标、各实现类里的是 SUSPEND_METHOD。View Options 下拉分 Sort 和 Show 两节（2026-12-10）：Sort 是 Alphabetically、By Visibility（只在同一层里排，都开时先按可见性），Show 是 Kotlin 的 Inherited、Non-public、Properties，Java 的 Fields、Inherited、Non-public（照 IntelliJ 按名字排）；Non-public、Properties / Fields 默认勾上（IntelliJ 的反向过滤器），去掉后藏起非 public 的声明（连同里面的成员）、类里的属性 / 字段（Kotlin 的 `val` 构造参数也算，顶层属性不算）；Inherited 勾上后每个类下面多出超类型里的成员，灰色，后面写 “→超类型名”（和 File Structure 一样的规则）；其他语言只有 Alphabetically；选择记在设置里，和 File Structure 弹窗的分开。Linux 实测（Xvfb，nowinandroid：MainActivityViewModel.kt 勾 Inherited 后 Loading 下面灰色列出四项，去掉 Properties 后 uiState、userData 等属性都不见；NiaAppState.kt 去掉 Non-public 后 private 的 NavigationTrackingSideEffect 不见，By Visibility 把它排到最后）。⋮ 菜单照 IntelliJ 新 UI 的 `getDotsActions`（2026-12-10）：Expand All、Collapse All，分隔线，Navigate with Single Click（默认开；关掉后单击和方向键只选中，Enter / 双击才跳）、Always Select Opened Element（默认关；开着时编辑器光标换行、切换标签或打开工具窗口都会选中光标所在最里层的声明（按索引里声明的起止行），被折叠的会展开，被 View Options 过滤掉的就选它外层的，不在任何声明里时选文件那一行，只选中不跳转），选择记在设置里。Linux 实测（Xvfb，nowinandroid 的 MainActivityViewModel.kt：光标到 60 行选中 Success 下的 shouldUseDarkTheme，到 38 行选中 uiState，Collapse All 后光标到 54 行展开并选中 shouldUseAndroidTheme；关掉 Navigate with Single Click 后单击、↑ 不动编辑器光标）。Kotlin / Java 的声明图标后面带可见性小图标（2026-12-10，照 IntelliJ 结构树的 RowIcon 和 `KotlinIconProvider.getVisibilityIcon`）：public 绿色开锁、protected、包内（Kotlin 的 internal 也用它）、private 红锁；Java 接口成员、枚举常量没写修饰词时算 public（By Visibility、Non-public 过滤和继承成员也按这个），File Structure 弹窗同样。Linux 实测（Xvfb，nowinandroid 的 NiaAppState.kt：public 的成员绿锁，private 的 NavigationTrackingSideEffect 红锁）。`object`、companion object 里的函数照 IntelliJ 画成 Function / SUSPEND_FUNCTION（2026-12-10，外层命名声明是类、接口、枚举时才画成方法；Linux 实测 nowinandroid 的 DaosModule.kt）。没做：声明的起点按名字那一行算，光标在它上面的注解行时选的是外层。文件里有一处没写完的代码（如 `val broken = (1 + )`）时结构不再整片变成 “No structure”（2026-12-09）：tree-sitter 的错误恢复把后面的整段吞掉时，抽符号会把第一处出错的行换成空白再解析（最多 5 轮），所以结构视图、索引、Go to Symbol 和成员签名都还在；没有代码被吞掉时不多花时间。被 tree-sitter 语法误读成表达式的 Kotlin 顶层声明也回来了（2026-12-09）：`@Composable` 换行 `private fun RowScope.Line() {`、`private annotation class X` 后接函数、`internal data object X {` 原来不出错但从结构视图和索引里消失，现在顶层出现“修饰词 + 声明关键字”开头的表达式时去掉一个修饰词（等长空格）重读，这个声明在树里少了那个修饰词（优先去可见性，保留 `enum` / `annotation`）；compose-samples 的 3 处全部恢复，nowinandroid 没有这种情况。Linux 实测；2026-12-10：Kotlin 主构造函数里带修饰符的 `private val` / `override var` / 带注解的参数也算属性（以前只认 `val` / `var` 开头的），和 AS 一样出现在 Structure、File Structure 和 Go to Symbol 里） |
| Go to Line:Column（Ctrl+G） | M8 | ✅（预填当前“行:列”并全选，直接输入即替换；`行[:列]`，记入 Back 历史） |
| 文件编辑器：语法高亮、撤销重做、删除行 | M8 | ✅（tree-sitter 高亮 Kotlin、Java、C、C++、Rust、Go、Swift、Dart、Python、JS/TS、TOML、YAML 等；IntelliJ keymap：Ctrl+Z 撤销、Ctrl+Shift+Z 重做、Ctrl+Y 删除行（macOS：⌘Z / ⇧⌘Z / ⌘⌫）） |

## 13. 编辑器标签页（M8）

| 功能 | 阶段 | 状态 |
|---|---|---|
| 每个打开的文件一个标签；文件图标、VCS 状态着色、未保存标记 •；同名文件附带目录名 | M8 | ✅ |
| Diff、Merge、Pull Request 视图也作为标签显示，可切换、可关闭 | M8 | ✅ |
| 新标签开在当前标签右侧；关闭后激活左侧标签；关闭时自动保存 | M8 | ✅ |
| 自动保存（2026-12-06，IntelliJ 的 `FileDocumentManager.saveAllDocuments()`） | M8 | ✅（以前只有 Ctrl+S 和关标签才写盘。现在像 AS 默认那样：窗口失去焦点（切到别的应用，Settings › System Settings › Autosave 的 “Save files when switching to a different application” 默认开）、Make / Run / Debug / 生成签名包、跑测试（含 gutter 里的运行按钮）、打开提交（Ctrl+K）和点 Commit、退出或关窗口前，所有打开的编辑器先保存。没做：这个开关和 “Save files if the IDE is idle” 的设置项（按 AS 默认值固定）、切到内置 Terminal 时保存。Linux 实测：改 MainActivity.kt 不保存，Ctrl+K 后 `git status` 出现改动；再改一处，焦点切到另一个 X 窗口后文件已写盘） |
| 标签上限 10 个，超出时关闭最久未用的、未固定且未修改的标签 | M8 | ✅ |
| 右键（与 AS 一致）：Close（Ctrl+F4）/ Close Other Tabs / Close All Tabs / Close Unmodified Tabs / Close Tabs to the Left / Right / Close All Read-Only（有固定标签时多 Close All but Pinned）、Copy Path/Reference…、Split Right / Split and Move Right / Split Down / Split and Move Down、Pin Tab、Open Tab in New Window（Shift+F4，标签移到独立窗口）、Configure Editor Tabs…（Settings › Editor › Editor Tabs：关闭按钮、Mark modified (*)、预览标签、标签上限）、Bookmarks（文件书签）、Override File Type（未实现，置灰）、Open In、Local History（Show History… / Show Project History… / Recent Changes / Put Label…）、Git、Rename File…、Create Gist… | M8 | ✅ |
| 标签悬停显示文件完整路径；修改未保存的文件关闭按钮位置显示圆点，悬停变 × | M8 | ✅ |
| Copy Path/Reference… 弹窗（标签、Project 视图、编辑器 Copy / Paste Special）：Absolute Path（Ctrl+Shift+C）、File Name、Path from Content Root、Path from Source Root、Path From Repository Root、GitHub / GitLab Repository URL（跟踪的远程分支，否则当前提交；编辑器里带选中行），每行右侧预览要复制的内容，↑↓ Enter 或点击复制 | M8 | ✅（内容根/源码根按 AS 的模块规则推断：Gradle source set 为 app/src/main，源码根为其下的 java、kotlin、res 等；Cargo、Dart、Swift Package、Go 模块也有对应规则） |
| 固定标签排在最前并显示图钉；拖动标签调整顺序 | M8 | ✅ |
| 中键关闭；Ctrl+F4 关闭；Alt+← / Alt+→ 切换（macOS 为 Cmd+Shift+[ / ]） | M8 | ✅ |
| 当前标签总在可见范围（2026-12-08） | — | ✅（标签多到一行放不下时，切换标签和重新打开工程恢复的当前标签都会滚到可见处；以前重开工程后标签栏停在最左，排在后面的当前文件看不见。滚轮横向滚标签栏不受影响。Linux 实测） |
| 分屏：Split Right / Down、Split and Move Right / Down、Open in / Move to Opposite Group、Unsplit；标签可拖到另一组；某组标签关完后自动合并 | M8 | ✅（两组；同一文件在两组共用一份文本（2026-10-21）：一边的输入、撤销、保存立刻同步到另一边，另一边的光标留在原处，修改标记一起变；分屏时未保存的修改带过去。撤销历史各自一份） |
| 预览标签（Project 窗口 ⋮ › Behavior › Enable Preview Tab） | M8 | ✅（单击文件在一个斜体标签里预览，下一次预览替换它；编辑、双击文件或双击标签后变成普通标签） |
| 多行标签、双击最大化编辑器（2026-10-21） | — | ✅（Settings › Editor › Editor Tabs 的 Multiple rows：标签换行、标签栏变高，默认仍是一行可滚动；双击标签按 IntelliJ 的 `doProcessDoubleClick`：预览标签变成普通标签，否则切换 Hide All Tool Windows，再双击恢复） |
| 编辑器上方没有标题栏（2026-12-06，同 AS） | — | ✅（以前文本文件上方多一条 AS 没有的栏：路径、未保存圆点、read-only、“N changes”、保存按钮、Show Diff。现在去掉：文件名和修改标记看标签，路径和只读锁看状态栏，Ctrl+S 保存，Show Diff 在右键 Git 菜单和 Ctrl+D。图片仍保留 AS 图片编辑器的工具栏（尺寸信息、缩放按钮），vector drawable 只剩右上角 Code / Split / Design。Linux 实测） |
| 编辑器右键菜单按 AS 现在的排法（2026-12-06） | — | ✅（照 IntelliJ 的 EditorPopupMenu：Show Context Actions；Cut / Copy 只在右键点在选区里时出现（同 IntelliJ 的 isCopyVisible），只读文件没有 Cut / Paste；Copy / Paste Special；Find Usages、Go To（Declaration or Usages、Implementation(s)、Type Declaration、Super Method（文字跟着光标处变：Super Method / Kotlin 的 Super Property、Super Class / Java 的 Super Class or Interface）、Test）；Folding（Expand / Expand All / Collapse / Collapse All）；Rename…、Refactor、Generate…；Open In（Project View、Explorer / Finder / Files、Terminal、Associated Application）；Git、Local History；最后 Compare with Clipboard。旧版菜单里的 Select All、Type / Method / Call Hierarchy、Surround With、Unwrap/Remove、Reformat、Rearrange、Select in Project View 不再出现（AS 也没有），快捷键和 Find Action 照旧。在测试类或测试方法里时，Generate… 之后有 Run 组：“Run 'XxxTest.method'  Ctrl+Shift+F10” 和 “Debug '…'  Ctrl+Shift+F9”，名字按右键点到的那一行（2026-12-07，光标行随菜单一起从输入框传出来，`InputContextMenuCapabilities::caret_line`）。没做：Column Selection Mode、Run 组的 Run with Coverage 和 Modify Run Configuration。Linux 实测） |
| 对话框底部按钮按 IntelliJ 的样子（2026-12-07） | — | ✅（以前所有对话框的按钮平分整行宽度（Cancel、OK 各占一半）。现在按钮靠右、按内容宽度、最窄 72px；通用的 OK / Cancel 页脚（`dialogs::footer`）和 `dialogs::choose` 在 Windows / Linux 上是 OK 在前、Cancel 在后，macOS 上 Cancel 在前；Settings 是 OK、Cancel、Apply（macOS：Cancel、Apply、OK）。自己拼页脚的对话框（Push、Rename、Clone、Rebase、SDK Manager、Evaluate、截屏等）也按同样的平台顺序（`dialogs::ok_cancel` / `dialogs::in_platform_order`）。Linux 实测，macOS 没实测） |

## 14. 编辑器代码分析（2026-10-14）

不常驻 Kotlin 语言服务：补全来自自有索引，报错来自 tree-sitter 语法检查和保存后的真实编译。代码按 Clean 架构分层（`src/domain`、`src/usecase`、`src/infra`、`src/ui`）。

| 功能 | 状态 |
|---|---|
| 自动弹出补全：输入标识符或 `.` 后弹出；Ctrl+Space 手动补全 | ✅（候选：局部变量和参数、当前类成员、文件内声明、项目和外部库的类/函数/常量、关键字；IntelliJ 驼峰匹配（`gTV` → `getTextView`），同等匹配下按 局部 > 成员 > 本文件 > 项目 > 库 排序；Kotlin / Java 文件里不带限定的补全只列外层类（和它的 companion object）的成员、外层类里的嵌套类型和顶层声明，同文件里别的类的成员要写 `A.` 才列，和 AS 一样（2026-12-10，Linux 实测：nowinandroid 的 NiaAppState.kt 顶层函数里输入 `n` 不再列 NiaAppState 类的 navigationState，类里面照常列 currentTimeZone）） |
| `x.` 后列出接收者类型及其父类型的成员 | ✅（类型来自声明 `val x: T` / `T x` / `x = T(`、`this.`、`super.`；推断不出类型时，输入字母后按名字列出所有成员） |
| 自动 import（Kotlin / Java）：选中的类或 Kotlin 顶层函数未导入时，按字母顺序插入 import | ✅（已导入、同包、`java.lang` / `kotlin.*` 默认包、同名类已导入时不加） |
| 函数补全插入 `name()`，光标放在括号内；后面已有 `(` 时只补名字 | ✅（索引没有参数信息，无参函数光标也在括号内） |
| 补全项左边的种类图标（2026-12-08，照 Android Studio 的补全列表）：类、接口、枚举、函数、方法、字段、属性、变量、常量、包、类型别名用 AS 自己的图标，关键字不带图标但留出同样宽度，名字对齐；索引和语言服务器的候选都有。参数和命名实参用 AS 的参数图标（橙色 p，2026-12-09），局部变量用变量图标。类型照 IntelliJ 的 KotlinIconProvider 和 Project 窗口分得更细（2026-12-09）：Kotlin 的类、抽象类、接口、枚举、注解带 Kotlin 角标，`object` / `companion object` 用 object 图标，Java 的类型用 Java 图标。Kotlin 的属性和局部变量按 `val` / `var` 分（2026-12-09，照 KotlinIconProvider）：属性 `val` 是紫色圆圈 v（FIELD_VAL）、`var` 是紫色方块 v（FIELD_VAR），局部 `val`（含解构、`for` 循环变量）是橙色方块 v（VAL）、局部 `var` 是 Variable 图标；项目和外部库（kotlin-stdlib 等源码）的属性都有。函数也照 KotlinIconProvider 分（2026-12-09）：`suspend` 成员是 SUSPEND_METHOD、顶层 `suspend` 函数是 SUSPEND_FUNCTION，抽象成员（`abstract` 或接口里没函数体的）是抽象方法图标，扩展函数一律是 Function 图标（抽象的扩展函数是 ABSTRACT_EXTENSION_FUNCTION）。只管索引给的候选，语言服务器的候选还是按 LSP 种类画。Linux 实测（Xvfb，nowinandroid）：`navigationState.` 列出的成员都是 FIELD_VAL，`na` 里局部 `navigationState` 是 VAL、`kotlin.time` 的 `nanoseconds` 是 FIELD_VAL，`userNewsResourceRepository.obs` 是抽象方法图标、`UserDataRepository` 的 `set…` 是 SUSPEND_METHOD，`Nia` 列出的类是 C、Composable 函数是 f | ✅ |
| Kotlin 命名实参补全（2026-12-09，照 IntelliJ 的 NamedArgumentCompletion）：光标在 Kotlin 调用括号里一个实参的开头（`NiaTheme(`、`Foo(a, da`）时，补全列表最前面列出被调函数还没传的参数 `name =`，右边是参数类型，选中插入 `name = `；已按位置传的、已写成 `name =` 的参数不再列；重载的参数合在一起、同名只列一次；参数来自 Go to Declaration 找到的声明源码（项目和外部库）。`if (` / `when (` 等不算调用。代码：`domain::named_arguments`、`ui/completion.rs` 的 `named_argument_items`。图标是 AS 的参数图标（2026-12-09）。插入照 IntelliJ 的 NamedArgumentInsertHandler 看前后文（2026-12-09）：后面已有 `=`（改命名实参的名字）只插名字；后面紧跟一个命名实参、中间没逗号时插 `name = , `，光标停在逗号前；前面紧挨着 `,` 时先补空格；参数名是 Kotlin 关键字时加反引号。选中后 IntelliJ 也不会接着弹补全，Junction 一样。Linux 实测（Xvfb，nowinandroid）：`NiaTheme(|androidTheme = true)` 选 darkTheme 得到 `NiaTheme(darkTheme = |, androidTheme = true)`，`true,dis` 选中得到 `true, disableDynamicTheming = `；`NiaTheme(` 里 Ctrl+Space 先列出 darkTheme / androidTheme / disableDynamicTheming / content 四项，选 androidTheme 后输入 `true, d` 只剩 darkTheme、disableDynamicTheming | ✅ |
| 补全列表里成员的参数和类型（2026-12-09，照 IntelliJ 的 `CompletionShortNamesRenderer`）：`x.` 列出的成员，函数名后面灰色写参数 `(topicId: String, isChecked: Boolean)`（Kotlin 的 `vararg `、有默认值的 ` = ...`；Java 是 `(int index)`），右侧写返回类型（块体函数是 `Unit`）或属性 / 字段的类型，不再写所属类名 | 🟡（参数和类型从声明文件按写法读出（`index::presentation::completion_texts`，按文件和修改时间缓存 64 个），类型靠推断的属性和 `= expr` 函数右侧留空。局部变量和参数（2026-12-09）：右侧写声明里的类型（`x: NavKey?`、`() -> Unit`、Java 的 `List<String> names`，跨行的类型合成一行）；没写类型的按初始化值能直接看出的写：字面量（Kotlin 的 String / Int / Long / Double / Float / Boolean / Char，Java 的 `var` 写 int / long / …）、构造调用 `Foo<T>(…)` / `new Foo<>(…)`（大写开头的调用当构造）、`x as Foo`；要推断的（普通函数调用、`by` 委托、`for` 循环变量）留空。2026-12-09 补上：顶层函数 / 属性写参数再跟 ` (包名)`，顶层类写 ` (包名)`，扩展写 ` for 接收者 in 包名或类名`（照 `TailTextProvider`）；当前文件自己的声明从正在编辑的文本读；项目和库的候选排好序后只给列出的那最多 100 个读声明；参数太长时用省略号截断，名字和右侧类型保留。Linux 实测（Xvfb，nowinandroid 的 `viewModel.` 和顶层函数；NiaAppState.kt 里输入 `n`，参数 networkMonitor 右侧是 NetworkMonitor）） |
| 语法错误红色波浪线，悬停显示原因（`'}' expected` 等），输入停顿 0.3 秒后更新 | ✅（tree-sitter 的 ERROR / MISSING 节点；类型错误等语义错误由下一行的编译给出。2026-12-09：Kotlin 类型里的注解后面跟空格和 `(` 时（Compose 的 `content: @Composable () -> Unit`、`label: @Composable (() -> Unit)?`）不再误报 “Unexpected tokens: ->”：tree-sitter 语法把这个 `(` 当注解参数，解析前把这类注解换成等长空格（`index::symbols::blank_type_annotations`），所有用到解析树的功能（结构视图、导航、索引）都跟着好了；nowinandroid 全仓从 39 处误报降到 0，compose-samples 363 个 Kotlin 文件剩 1 处（`when` 分支以 `(` 开头时被接成上一分支的调用，已修，见下文）。结构视图里参数类型照 IntelliJ 不带注解：`Bar(() -> Unit, RowScope.() -> Unit): Unit`。Kotlin 的硬关键字写在值的位置（`val x = val`、`g(class)`、`return while`）时报 “Expecting an element”（2026-12-09；语法把它们当名字收下了，不报错），只查参数、初始值、return、赋值、括号里这几处，`A::class` 不算；扫 nowinandroid 和 compose-samples 没有新增误报。`when` 分支的条件写在括号里、单独起一行（`(width <= 300.dp) -> A` 换行 `(width <= 700.dp) -> B`）时不再报错（2026-12-09；语法把下一行的 `(` 接成了上一分支末尾的调用，Kotlin 从不跨行接调用：解析时在这种 `(` 前面的缩进处放一个 `;` 再读，只在 `when` 分支里、括号后面紧跟 `->` 或 `,` 时），compose-samples 剩下的那 1 处误报也没了，两个仓库都是 0。Linux 实测） |
| 保存 Kotlin / Java 文件后，后台编译所在 Gradle 模块，编译器的错误和警告标到编辑器（悬停看信息），修好再保存后消失 | ✅（Android 模块 `:m:compileDebugJavaWithJavac`，JVM 模块 `:m:classes`；用项目的 gradlew；状态栏显示 Compiling…；同一模块编译中再次保存会排队一次；和同一工程的其他 Gradle 调用排队（见第 16 节“Gradle 调用照 AS”一行）；Gradle 守护进程闲置超时照 AS 交给 Gradle（默认 3 小时，2026-12-07 前是 15 分钟）；编译失败但没有编译器信息时（构建脚本错、没有 JDK）弹通知显示 Gradle 输出末尾。没有 JAVA_HOME 且 PATH 里没有 java 时，使用 Android Studio 自带的 jbr） |
| Settings › Build, Execution, Deployment › Compiler › Compile on save | ✅（默认开） |
| 快速修复（Alt+Enter）、Reformat、参数提示 | ✅（见第 33–35 节；Problems 工具窗口见第 18 节） |

Linux 实测：mytv-android（补全、自动 import、语法错误），最小 Kotlin/JVM Gradle 项目（保存后编译：冷启动约 40 秒，热编译约 1.5 秒）。Windows / macOS 需真机验证。

## 15. Gradle Sync（2026-10-14）

Android Studio 的 Sync Project with Gradle Files，轻量版：只让 Gradle 解析各模块的编译 classpath（缺的依赖和源码包顺带下载），外部库按解析结果精确列出并只重新索引变了的库；不重建项目模型，打开项目不自动同步。代码：`src/domain/sync.rs`、`src/usecase/sync_project.rs`、`src/infra/gradle_sync.rs`、`src/ui/sync_service.rs`。

| 功能 | 状态 |
|---|---|
| Sync Project with Gradle Files：File 菜单、标题栏 Gradle 按钮（仅 Gradle 项目显示）、Ctrl+Shift+O（macOS 不绑：⇧⌘O 是 macOS keymap 的 Go to File） | ✅ |
| 打开项目时：build 文件和上次同步时一样则什么都不做；变了（或从未同步过）和 AS 一样在打开的编辑器顶部显示黄色横幅 “Gradle files have changed since last project sync. A project sync may be necessary for the IDE to work properly.”，带 Sync Now / Ignore these changes；开始同步或点 Ignore 后横幅消失（2026-12-07：以前是右下角通知，打开项目时还会弹两个一样的。Linux 实测） | ✅ |
| 项目打开期间 build 文件变了（切分支、pull、外部编辑后刷新）自动同步；同步失败后文件不再变化时不自动重试 | ✅（build 文件 = build.gradle(.kts)、settings.gradle(.kts)、gradle.properties、*.versions.toml、gradle-wrapper.properties） |
| 解析范围：每个模块的 debug 变体 Compile / UnitTest / AndroidTest classpath，JVM 模块 compileClasspath / testCompileClasspath；同时请求源码包 | ✅（init script 加 `junctionSync` 任务，关闭 configuration cache 运行；included build 跟主 build 一起） |
| 同步成功后 External Libraries 按解析结果精确列出（含传递依赖的确切版本），未同步过时仍用读 build 文件 + Gradle 缓存的推断 | ✅（记录在 `~/.cache/Junction/gradle-sync/`） |
| 解析不到的依赖弹警告通知 “Failed to resolve: g:a:v”；同步失败弹错误通知并显示 Gradle 输出，保留上次的库列表 | ✅ |
| 状态栏显示 Gradle sync running… | ✅ |
| Build 工具窗口的 Sync 标签页：Gradle 输出流式显示在右侧控制台，左侧树是「项目: finished at … 用时 — N errors, M warnings」，下面列每个没解析到的依赖（Failed to resolve）和失败原因；同步中显示 syncing… 并可 Stop；同步开始时自动切到 Sync 标签，失败时自动打开 Build 窗口 | ✅（2026-10-20；2026-12-07：标题栏和别的工具窗口一样，标签前有 “Build” 标题（以前只有 Sync / Build Output 两个标签）；选中的标签和 Terminal、Problems 一样是圆角高亮，不再是编辑器标签那样的下划线） |
| Build Variants 选变体 | ✅（见第 16 节） |
| 模块 / 源集模型（2026-10-29） | ✅ 读每个模块的 build 文件里的模块依赖（`project(":core:data")`、类型安全的 `projects.core.data`，按目录名匹配，依赖传递），和文件所在的源集（`src/<set>/`）：Go to Declaration、Rename 判断同名符号、代码补全和自动导入提示只在能看到的地方找——本模块、依赖模块的 main（和 testFixtures）；同模块里 main 看不到 test / androidTest，test 看得到 main，androidTest 和 test 互相看不到；KMP 的 `commonMain` / `commonTest` 同理。都看不到时退回原来的全项目结果。只认 Gradle 模块，`projectDir` 改过目录的模块按目录名猜；Project 窗口的 Android 视图见第 11 节。Linux 实测：三模块项目（app 依赖 core，core 和 other 各有一个 `Repo`），app 里 `Repo()` 按 Ctrl+B 直接跳到 core 的 `Repo`（以前两个都列出来）；自动导入提示从 “other.Repo?” 变成 “core.Repo?”，Alt+Enter 后加上 `import core.Repo` |
| 按 Build Variant 区分源集（2026-10-29） | ✅ Go to Declaration、Rename 判断同名符号、代码补全和自动导入提示只看当前变体的源集：选 freeDebug 时 `src/free`、`src/debug`、`src/freeDebug` 里的定义算数，`src/release`、`src/paid` 的不算；`src/release` 里的代码看得到 release 和当前的 flavor，看不到 debug。变体取 Build Variants 选的，没选时 debug 加每个维度按名字排第一个 flavor（和 Android Studio 默认一致）；在 Build Variants 换变体立刻生效。flavor 和 build type 从 build 文件的 `buildTypes { }` / `productFlavors { }` 读，`androidMain` 这类不是变体的源集不受影响；都看不到时照旧退回全项目结果。Linux 实测：app 有 paid / free 两个 flavor，`src/debug` 和 `src/release` 各有 `Config`、`src/free` 和 `src/paid` 各有 `Ads`；默认时 `Config` 按 Ctrl+B 直接到 debug、`Ads` 直接到 free（以前弹出两个让选）；设成 paidRelease 后分别到 release 和 paid；在 Build Variants 下拉（现在没 Sync 也列出 freeDebug / freeRelease / paidDebug / paidRelease）选回 freeDebug，立刻又到 debug 和 free |

Linux 实测：最小 Kotlin/JVM 项目（okhttp、gson、一个不存在的依赖）：打开时提示、Sync Now 后库从 8 个变 10 个、切到加了 retrofit 的分支后自动同步变 11 个、build 脚本写坏时报错且库不变。热守护进程下同步 1–3 秒。Windows / macOS 和真实 Android 项目需真机验证。

## 16. Build + Run（2026-10-15）

Android Studio 的 Make Project、Run 'app'、Stop，以及 Build、Run、Build Variants 三个工具窗口。代码：`src/domain/run.rs`、`src/usecase/run_app.rs`、`src/infra/gradle.rs`（流式跑任务、读 `output-metadata.json`）、`src/infra/adb_device.rs`、`src/ui/run_service.rs`、`src/ui/run_views.rs`。

| 功能 | 状态 |
|---|---|
| 标题栏（Gradle 项目才显示）：Make Project 锤子、设备下拉（在线设备 + 可启动的模拟器）、运行配置下拉（每个 application 模块一个，名字同 AS）、Run（运行中变 Rerun）、Stop（只在有东西可停时出现）、Sync | ✅（选的设备记住；选了没开的模拟器会先启动并等它上线；还没同步过 Gradle 时按构建文件猜模块类型，build-logic 这类 convention plugin 构建（`kotlin-dsl`、`java-gradle-plugin`、`gradlePlugin { }`）不再被当成 application 列进下拉（2026-12-06，nowinandroid 实测）） |
| Make Project（Ctrl+F9 / ⌘F9）：所有模块按当前变体 `:m:assemble<Variant>`，JVM 模块 `:m:assemble` | ✅ |
| Run 'app'（Shift+F10 / ⌃R）：`:app:assemble<Variant>` → 读 `build/outputs/apk/**/output-metadata.json` 得 applicationId 和 APK → `adb install -r -t`（多 APK 用 install-multiple）→ `am force-stop` → `cmd package resolve-activity` 找启动 Activity（TV 应用找 LEANBACK_LAUNCHER）→ `am start` → `pidof` | ✅ |
| Run 窗口（Alt+4）：AS 的输出 “Launching 'app' on …”、“Install successfully finished in …”、`$ adb shell am start …`、“Connected to process … on device …”；安装失败显示 `INSTALL_FAILED_…` 原因；Rerun / Stop | ✅ |
| Stop（Ctrl+F2 / ⌘F2）：取消构建（Windows 下杀整个进程树），停掉应用（`am force-stop`） | ✅ |
| Build 窗口：首行 “Executing tasks: […]”，状态（运行中 / 成功 / 失败 / 取消、时长、错误和警告数），左侧问题列表点击跳到源码行列，右侧 Gradle 输出（虚拟列表、错误行标红、自动滚到底） | ✅（解析 Kotlin K1/K2、javac、AAPT 报错；构建的错误同时标到编辑器） |
| Build Variants 窗口：每个 Android 模块的 Active Build Variant 下拉，选了后重新 Sync；Run、Make、保存后编译、Sync 都用所选变体 | ✅（变体来自 Sync 记录；没 Sync 过时按 build 文件猜模块，变体由 build 文件里的 build types 和 product flavors 拼出，如 freeDebug、paidRelease） |
| 主菜单 Build（Make Project、Sync、Select Build Variant…）和 Run（Run 'app'、Stop）；View › Tool Windows 加 Build、Run、Build Variants；Find Action 可搜到 | ✅ |
| Run/Debug Configurations 对话框（2026-10-16，`src/ui/run_config_dialog.rs`）：标题栏配置下拉顶部和 Run 菜单的 “Edit Configurations…”；左边 Android App 组的配置列表，+ 新建（“Unnamed”）、− 删除、复制（“app (1)”）；右边 Name、Module（项目的 application 模块）、Installation Options 的 Deploy（Default APK / Nothing）、Launch Options 的 Launch（Default Activity / Specified Activity + Activity / Nothing）和 Launch Flags；名称为空或重名、Specified Activity 没填时提示且不能确定。OK 后存到 `run-configurations.json`（按构建根目录），标题栏下拉列出它们；保存过就不再按模块自动生成。Run / Debug 照配置：Deploy Nothing 不安装，Specified Activity 用 `pkg/.SettingsActivity`（以 `.` 开头补包名，含 `/` 原样），Launch Nothing 只构建安装，Launch Flags 追加到 `am start` 命令行（控制台显示的命令同步） | ✅ |
| Before launch 任务列表（2026-10-22，Edit Configurations 右侧最下面）：默认 “Gradle-aware Make”（模块的 assemble 任务）；+ 可加 Run Gradle task（输入任务名，如 `clean :app:lint`）和 Run External tool（输入程序和参数，双引号包住含空格的参数，在构建根目录运行）；− 删除、✎ 或双击修改、↑ ↓ 调整顺序。Run / Debug 按顺序执行，输出进 Build 窗口，任一项失败就不再安装；去掉 Make 时直接部署已有的 APK | ✅ |
| 多设备同时运行（2026-10-22）：设备下拉最下面的 “Select Multiple Devices…” 对话框勾选几台（含没开的模拟器，运行时先启动），下拉显示 “Multiple Devices (2)”；Run 只构建一次，再逐台安装、启动，Run 窗口首行 “Launching 'app' on Multiple Devices.”，每行前面标出设备名；Stop 停掉所有设备上的应用；Debug 只调试其中第一台；在下拉里点单台设备即退出多设备模式 | ✅（用假 adb 的两台设备验证） |
| Gradle 运行配置（2026-10-22）：Edit Configurations 的 + › Gradle，填 Name、Gradle project（工程里的 Gradle 构建）和 Run（任务和参数，如 `test --tests com.example.CalcTest`、`clean :app:lint --info`），左边列表分 Android App / Gradle 两组，标题栏下拉带 Gradle 图标；Run 在 Run 窗口执行，首尾是 IntelliJ 的 “Executing '…'…” 和 “Execution finished '…'.”，Stop 可取消，编译错误同样标到编辑器；默认没有 Before launch 任务（可加）；Debug 不支持 | ✅ |
| JUnit 运行配置（2026-10-22）：Edit Configurations 的 + › JUnit，填 Name、Module（任一模块）、Test kind（All in package / Class / Method）和对应的 Package、Class、Method；类或方法没填时提示 IntelliJ 的 “No test class specified” / “Method name not specified”；左边列表多一个 JUnit 组，标题栏下拉带测试图标。Run、Debug、Run with Coverage 都走与 gutter 相同的 Gradle 单元测试流程（结果树、调试器连到测试 JVM、覆盖率），不进临时配置列表 | ✅ |
| 临时配置存为正式配置（2026-10-22）：选中从 gutter / Project 窗口跑出来的测试临时配置时，下拉里多一项 “Save 'CalcTest' Configuration”，存成 JUnit 配置（包、类或方法照原样）并选中，临时列表里去掉；构建原来用默认配置时默认的 app 配置一并保存；Rerun Failed Tests 那种多个过滤条件的不能存 | ✅ |
| Android Instrumented Tests 运行配置（2026-10-22）：Edit Configurations 的 + › Android Instrumented Tests，Module 只列 Android 模块（默认第一个有 `src/androidTest` 的），Test kind 为 All in Module / All in Package / Class / Method，包名没填时提示 “Package name not specified”；左边列表多一个 Android Instrumented Tests 组。Run 和 Run with Coverage 走与 gutter 相同的 `connected…AndroidTest` 流程（`class` / `package` 作为 instrumentation runner 参数，在所有连接的设备上跑），从 gutter 跑出的仪器测试临时配置也能 Save 成这种配置 | ✅（容器里没有 AGP 工程，只验证到 Gradle 收到 `:app:connectedDebugAndroidTest`） |
| Android Instrumented Tests 配置的 Instrumentation arguments：`-e key value`（值可加引号），运行时变成 Gradle 的 `-Pandroid.testInstrumentationRunnerArguments.key=value`，格式不对时 OK 会报错 | ✅（Linux 实测：保存进 run-configurations.json，运行时 Gradle 收到两个参数；未在真机验证）|
| Debug 仪器测试（2026-11-08，照 AS：AndroidJUnitRunner 的 `debug` 参数让被测进程等调试器，再经 adb 的 `jdwp:<pid>` 连上）：Android Instrumented Tests 配置按 Debug，或在 `src/androidTest` 的测试 gutter / Project 窗口选 Debug 时，只在标题栏选中的设备上跑（Gradle 的 `ANDROID_SERIAL`），加 `-Pandroid.testInstrumentationRunnerArguments.debug=true`；构建产物的 `output-metadata.json` 给出 applicationId，开始时已在跑的进程不算，等 `pidof` 出现新的进程后连上，Debug 窗口显示 “Connected to the target VM, pid …, device '…'”，断点照常停下；没有在线设备时提示 “No running target device found.” | ✅（Linux 上用模拟 adb（adb server 协议转发 jdwp 到本机 JVM）和假的 `connectedDebugAndroidTest` 任务实测：停在断点，变量显示正确，继续后 Gradle 收到 `ANDROID_SERIAL=emulator-5554` 和 `debug=true`；需要真机 / 模拟器验证） |
| Deployment Target Options（2026-11-08，Android App 和 Android Instrumented Tests 配置，照 AS）：Edit Configurations 里 Target 选 “Use the device/snapshot drop down”（默认，用标题栏选的设备）或 “Specific devices”（列出 Device Manager 里的设备勾选，存的设备不在时显示 “(not connected)”，一个都没勾时 OK 报 “No devices selected for the deployment target”）；Android App 的 Run / Debug 装到勾选的设备上（Debug 只调第一台），不管标题栏选的是哪台；仪器测试只勾了一台在线设备时 Gradle 只在它上面跑（`ANDROID_SERIAL`），勾了多台时在所有连接的设备上跑；Debug 仪器测试用勾选的第一台 | ✅（Linux 上用假的 Android 工程（buildSrc 里注册 `com.android.application` 的假插件）和模拟 adb 的两台设备实测：标题栏选 Pixel 7、配置勾 Galaxy A54 时 Run 装到 Galaxy A54，仪器测试的 Gradle 收到 `ANDROID_SERIAL=R58M123`；需要真机验证） |
| Gradle 调用照 AS（2026-12-07，大项目构建提速，`infra::gradle::BuildTurn`、`domain::run::device_properties`）：① 同一工程同一时间只跑一个 Gradle 调用（Make、Run、保存后编译、Sync、测试、Lint），后来的等前一个结束，Build 窗口显示 “Waiting for the Gradle build already running in this project to finish...”，等的时候也能 Stop。原来 Run 前的 Save All 会触发保存后编译，和 Run 的构建同时跑，守护进程忙时 Gradle 会另起一个守护进程，冷启动重新配置整个工程、内存翻倍，大项目上最明显；② 不再用 `-Dorg.gradle.daemon.idletimeout` 把守护进程闲置超时压到 15 分钟，交给 Gradle / `gradle.properties`（默认 3 小时，同 AS），闲一会儿后的构建不再冷启动；③ 每次调用都带 `-Pandroid.injected.invoked.from.ide=true`（AS 的 `GradleTasksExecutorImpl` 和 Sync 都带）；④ Run 的 Gradle-aware Make 照 AS 的 `MakeBeforeRunTaskProvider.getDeviceSpecificArguments` 带目标设备的 `android.injected.build.api`（所有目标设备 API 相同时，AGP 对 debug 构建按设备 API dex，免 legacy multidex 和多余脱糖）和 `android.injected.build.abi`（只有一台设备时，按 `ro.product.cpu.abilist` 的顺序，只编译和打包这台设备的 native 代码），预览版系统带 `android.injected.build.codename`。没做：AS 用 Tooling API 常驻连接，Junction 每次仍起一个 gradlew 客户端 JVM（约 1 秒）；AS 的 `enableStableIds`（只为 Apply Changes，Junction 不用部署代理）；不替用户打开 configuration cache / 并行 / 构建缓存（AS 也不替用户开，按 `gradle.properties`） | 🟡（单元测试覆盖排队和设备参数；Linux 容器里没有 Android SDK，没在真实大项目上计时，需维护者在 macOS 上对比） |

Linux 实测（容器无法下载 Android SDK，用假 adb 和一个模拟 assembleDebug 的 Gradle 项目）：Run 走完构建、安装、启动、找到进程；Stop 发出 force-stop；Make Project 把 Kotlin 类型错误列在 Build 窗口，点击跳到 Util.kt 2:18 并在编辑器标红。真实 AGP 项目和真机需要在 Windows / macOS 上验证。

## 17. Logcat（2026-10-15）

Android Studio 的 Logcat 工具窗口（Alt+6 / ⌘6，底部）。代码：`src/domain/logcat.rs`（解析 `threadtime`、过滤语法、堆栈帧）、`src/usecase/logcat.rs`（按进程表给每行配包名，插入 PROCESS STARTED / ENDED）、`src/infra/adb_logcat.rs`、`src/ui/logcat_view/`；过滤输入的补全和历史规则在 `src/domain/logcat_filter.rs`，持久化 `src/infra/logcat_filter_store.rs`，界面 `src/ui/logcat_view/filter.rs`。

| 功能 | 状态 |
|---|---|
| 设备下拉：在线设备，显示 “型号 Android 16, API 36”；默认跟随运行目标设备；设备断开保留日志并标 [OFFLINE]；没有设备时显示 No connected devices | ✅ |
| 读取：`adb logcat -v threadtime -v year`（Android 7 以下自动去掉 `-v year`）；首次打开窗口才开始读，窗口隐藏时继续读；缓冲区同 AS 默认 1024 KB，超出丢最旧的 | ✅ |
| 包名：`ps -A -o PID,NAME`（老设备用 `ps`）对应 pid，遇到新 pid 或 ActivityManager 报进程死亡时刷新；未知进程显示 `pid-N` | ✅ |
| AS 的 `---- PROCESS STARTED (pid) for package x ----` / `PROCESS ENDED` 分隔行 | ✅ |
| 过滤（默认 `package:mine`）：`tag:` `package:` `process:` `message:` `line:` `level:` `age:`（s/m/h/d）`is:crash` `is:stacktrace`，`-key:` 取反，`key=:` 精确、`key~:` 正则，引号值；同键 OR、不同键 AND；不带键的词匹配整行；`package:mine` = 项目 applicationId + 最近一次 Run 的 applicationId | ✅（没检测到项目包名时显示 AS 的提示条） |
| 显示：Standard（日期时间、pid-tid、标签 23 列、包名 35 列、级别、消息）和 Compact（时间、级别、消息）；AS Default / Darcula 配色的级别徽标和消息颜色，标签按名字着色 | ✅ |
| 堆栈帧 `at a.b.C.m(File.kt:42)` 的 `File.kt:42` 是链接，点击按包路径找到源码（项目优先，其次外部库）并跳到该行 | ✅ |
| 左侧工具栏：Clear Logcat（同时 `logcat -c`）、Scroll to the End（滚到底自动跟随，往上滚停止跟随）、Soft-Wrap、Standard / Compact、Pause / Resume（显示 “Logcat is paused”）、Restart | ✅ |
| 选中行（Shift 扩选）Ctrl+C 复制 | ✅ |
| 过滤输入的补全：输入时弹出（Ctrl+Space 也可），键按 AS 的变体列出（`tag:` `-tag:` `tag~:` `-tag~:` `tag=:` `-tag=:`，`level:` `age:` `is:` 等），输入 `tag:` / `package:`（含 `mine`）/ `process:` 后列出日志里出现过的值，`level:` 列级别、`is:` 列 crash / stacktrace；前缀匹配优先，其次包含匹配，已输入部分加粗；弹窗在当前词下方，↑↓ 选、Enter / Tab 填入（填入键后接着弹值）、Esc 关闭、点击填入 | ✅ |
| 过滤历史和收藏：输入框左侧的历史按钮弹出 Favorites 和 History 两段，每条带匹配条数，点一条应用、× 删除；回车或离开输入框时记入历史（最近 20 条，同 AS）；右侧星标把当前过滤加入 / 移出收藏；跨会话保存在设置目录 `logcat-filters.json` | ✅ |
| 多个标签页（2026-10-16，`src/ui/logcat_view/tabs.rs`）：标题旁的标签条，+ 新建标签（命名照 AS 的 `UniqueNameGenerator`：“Logcat”、“Logcat (2)”…取第一个没用过的），每个标签各自的设备、过滤、暂停和日志，工具窗口隐藏时全部继续读；× 或中键关闭（只剩一个时不能关），关闭后停止读取；右键菜单 Rename Tab…（不能为空或与其他标签重名）、Close Tab、Close Other Tabs。实测（Xvfb，模拟 adb）：新建 “Logcat (2)” 设 `level:error` 只剩三条 E，切回 “Logcat” 仍是 `package:mine`；重命名为 “Errors”；关闭后 adb logcat 进程少一个 | ✅ |
| Screen Capture / Screen Record（2026-10-16）：左侧工具栏末尾 AS 的截屏和录屏按钮，对当前跟随的设备；截屏用 Running Devices 的截图对话框（Recapture、Copy to Clipboard、Save），录屏第二次点击停止并选择保存位置（`screenrecord`，同 Running Devices）。实测（假 adb 返回 PNG）：点击后弹出截图，Recapture 重新截取 | ✅ |
| 分屏（AS 的 `SplittingPanel` / Split Panels）：左侧工具栏最下面的 Split Panels 按钮，Split Right、Split Down 在旁边加一个面板，各自有设备、过滤和日志，可以继续分、拖动分隔线调大小；Close 关掉当前面板，旁边的顶上，标签页只剩一个面板时关整个标签页；面板矮时左侧工具栏可滚动 | ✅（2026-10-20） |
| 导出 / 导入日志文件（2026-10-21，`src/domain/logcat_file.rs`）：左侧工具栏 Export Logcat to File… 按 AS 的 `.logcat` 格式（JSON：metadata 里设备、过滤、项目 applicationId，logcatMessages 里每条的 header 和 message）写出，默认文件名 “设备名_日期.logcat”；Import Logcat from File… 读 `.logcat`、`adb logcat -v threadtime` 文本或 bugreport 的 logcat 段，在新标签页（以文件名命名）显示，恢复保存时的过滤（`package:mine` 换成文件里的 applicationId），标题显示 “文件名 (设备名)”；Go to File 打开 `.logcat` 也走这里。实测（Xvfb，假 adb）：`level:warn` 下导出，JSON 设备为 Google Pixel 9a；再导入，新标签页 4 条、过滤 `level:warn` | ✅ |
| Proguard / R8 反混淆（2026-10-21，`src/domain/retrace.rs`、`src/infra/r8_mapping.rs`）：左侧工具栏 Load Proguard Mappings… 给当前面板选 mapping 文件（没有文件对话框时用项目里最新的 `build/outputs/mapping/<variant>/mapping.txt`）；堆栈帧的 `r8-map-id-<id>` 自动找项目里 `# pg_map_id` 相同的 mapping（同 AS 的 `AutoProguardMessageRewriter`）。还原帧的类、方法、文件（mapping 的 sourceFile，否则按类名猜）和行号（行号区间换算），内联帧展开成多行接在下面，分不清的重载按 R8 写成 `<OR> at …`；`Caused by:` 等行的异常类名也还原。mapping 只建类索引，成员按需从磁盘读。实测（Xvfb，假 adb）：自动和手动两种方式都把 `at a.a.a(…:5)` 还原成 Util.check / MainActivity.crash / MainActivity.onClick 三行，链接可点 | ✅ |
| 过滤的 `name:` 键（2026-10-21，同 AS 的 `NameFilter`）：`name:"Slow calls"` 给过滤起名，不影响匹配；补全列表里有 `name:`；历史里显示粗体名字，悬停显示去掉名字的过滤，有同名的过滤时显示 “名字: 过滤”。实测（Xvfb）：三条带名字的过滤显示为 Mine、Errors: tag:OkHttp、Errors: level:error | ✅ |
| 标签页和分屏在重启后恢复（2026-10-21，`src/domain/logcat_layout.rs`）：按项目存进编辑器会话（`editor-sessions.json`），每个标签页的名字、分屏方向，每个面板的过滤、选中的设备、Standard / Compact、Soft-Wrap、Load Proguard Mappings 的文件、导入的日志文件（文件不在了就回到设备）；新建、关闭、重命名、分屏后两秒内保存，退出时也保存。实测（Xvfb）：两个标签页、第二个上下分屏，重启后标签名、分屏和三个过滤都恢复 | ✅ |

过滤补全实测（假 adb）：清空后输入 `ta` 弹出 `tag:` `tag~:` `tag=:`，回车后弹出 ActivityManager / MainActivity / OkHttp / SystemUi，接着输入 `ma` 剩 MainActivity（前缀）和 ActivityManager（包含），Tab 填入；输入 ` level:` 列出级别，点 info 后过滤为三条 ActivityManager 的 I 级日志；点星标收藏，再输入 `is:crash` 回车；历史按钮弹出 Favorites “tag:ActivityManager level:info (3)” 和 History “is:crash (0)”，点收藏项恢复该过滤。空输入框 Ctrl+Space 列出全部键，↓ 超出可见范围时列表跟着滚动。

Linux 实测（假 adb 模拟日志流和进程表）：打开窗口即显示 package:mine 的日志、启动和结束分隔行、崩溃堆栈；点 MainActivity.kt:7 打开文件并定位到第 7 行；level:warn 过滤、Compact、暂停提示条、Clear 发出 `logcat -c` 都正常。真机需在 Windows / macOS 上验证。截图：reports/Logcat-2026-10-15/。

## 18. Problems、TODO、Local History（2026-10-15）

代码：`src/ui/item_tree.rs`（按文件分组的树，Problems 和 TODO 共用）、`src/ui/problems_view.rs`、`src/domain/todo.rs`、`src/ui/todo_view.rs`、`src/domain/local_history.rs`、`src/infra/local_history_store.rs`、`src/usecase/local_history.rs`、`src/ui/local_history_window.rs`。

| 功能 | 状态 |
|---|---|
| Problems 工具窗口（底部）：File 标签页列出当前编辑器文件的问题（语法错误 + 保存后编译的错误和警告），Project Errors 标签页列出最近构建 / 编译报告的所有文件；文件节点显示目录和问题数，问题行显示图标、消息、行号 | ✅ |
| Problems 工具栏：上一个 / 下一个问题（打开并定位）、全部展开 / 折叠、Autoscroll to Source、选项（Show Warnings、Sort by Severity）；双击或 Enter 跳到源码，方向键移动 | ✅ |
| TODO 工具窗口（底部）：Project 和 Current File 标签页，找注释里的 `TODO` / `FIXME`（IntelliJ 默认模式，不区分大小写，只认注释），按文件分组，显示 “(行, 列) 文本” 并高亮 TODO 部分，顶部显示 “Found N TODO items in M files”；文件保存或变化后自动刷新 | ✅（模式不能自定义；没有按模块 / 包分组） |
| Local History：每次保存记录一个版本，文件第一次打开时记录原始内容；内容去重存放在 `~/.cache/Junction/local-history/<项目>/`；保留最近 5 个有改动的日子（IntelliJ 默认），超出的在打开项目后第一次保存时清理 | ✅ |
| Local History › Show History（File 菜单、编辑器右键、Find Action）：独立窗口，左边版本列表（时间到秒、标签），右边所选版本和当前文件的对比（当前文件可编辑）；Revert 把文件恢复到所选版本，打开的编辑器同步刷新 | ✅ |
| Local History 的目录和项目历史（2026-10-21）：Project 窗口右键目录 › Local History › Show History…、Show Project History…（也在 File › Local History）：左边是目录下各文件的版本（带文件名）和标签，中间列出所选时刻之后改过的文件，右边是所选文件当时与现在的对比；Revert 把这些文件一起恢复。Recent Changes（Alt+Shift+C）：最近 40 条记录（时间、文件、所在目录），点一条打开该文件的历史并选中那个版本，标签打开项目历史 | ✅ |
| Local History › Put Label…：给整个项目在此刻打标签，出现在每个文件的历史里 | ✅ |
| 外部修改自动记版本（2026-10-22）：Git 操作或其他程序改了有历史的文件，仓库刷新时记一个 “External change” 版本（只比较 mtime 变了的文件，后台单线程排队，和保存记录不会抢先后） | ✅ |
| Show History for Selection…（2026-10-22，编辑器右键 › Local History）：窗口标题 “Local History for Selection of X (lines a–b)”，只列出这几行有变化的版本，按 diff 把选区跟到旧版本里的对应行，右边是那几行当时与现在的对比；Revert Selection 只把这几行改回去 | ✅ |
| 历史窗口顶部搜索框（2026-10-22）：文件和选区历史 “Search by content”（按版本内容过滤），目录和项目历史 “Search by file name” | ✅ |

Linux 实测：TODO 窗口找到 3 条（含未跟踪文件），双击跳到对应行；Make Project 后 Problems 的 File 和 Project Errors 都列出 Util.kt 的类型错误，双击跳到 2:18；保存三次加一个标签后 Show History 列出全部版本，Revert 到最早版本后磁盘内容恢复。截图：reports/Problems-TODO-LocalHistory-2026-10-15/。

## 19. Android 资源（2026-10-15）

代码：`src/domain/android_resources.rs`（资源引用、values 解析、颜色解析）、`src/infra/resource_scanner.rs`（扫描各模块 `src/<sourceSet>/res`）、`src/usecase/android_resources.rs`（资源表、值解析、gutter 预览），接入 `src/index/service.rs` 和 `src/ui/file_editor/previews.rs`。

| 功能 | 状态 |
|---|---|
| 资源表：扫描所有模块所有 source set 的 `res/`，包括 values（string、color、dimen、bool、integer、style、array 等）、文件资源（drawable、mipmap、layout、menu、xml…）和布局里的 `@+id`；res 下文件保存或变化时增量更新 | ✅ |
| Ctrl+B / Ctrl+点击：Kotlin / Java 里的 `R.string.app_name`、XML 里的 `@string/app_name`、`@color/x`、`@drawable/x`、`@id/x` 跳到声明；多个限定符目录（values、values-zh…）都有时弹 Choose Declaration，按 AS 的目录顺序排列 | ✅ |
| 悬停：显示资源的值（跟随 `@color/a` → `@color/b` 引用链）和所在目录、文件 | ✅ |
| Find Usages（Alt+F7）：分 Declarations、代码里的引用、XML 里的引用三组 | ✅ |
| gutter 预览：代码和 XML 里引用颜色的行显示色块，引用 png / webp / jpg 图片的行显示缩略图（取最高密度目录的那张）；colors.xml 里每个颜色定义也显示色块 | ✅ |
| 点击 gutter 图标（2026-10-22）：XML 里颜色字面量（`#FF6200EE`、`"#0f0"`）的色块弹出取色器（调色板、HSLA 滑块、十六进制输入），选中后写回原处，保持原来的位数和大小写（不透明且原来没写 alpha 时写 `#RRGGBB`，否则 `#AARRGGBB`），可 Ctrl+Z 撤销；资源引用（`@color/x`、`R.color.x`、`@drawable/x` 等）的色块和缩略图跳到资源声明 | ✅ |
| Compose 颜色字面量（2026-10-22）：Kotlin 里 `Color(0xFF6200EE)`（也认 `Color(color = 0x…L)`）的行显示色块，按 Compose 的 ARGB 读（`0x6200EE` 没写 alpha 即透明）；点色块弹出同一个取色器，写回 `0xAARRGGBB`，保持原来的大小写 | ✅ |
| 框架资源（2026-10-22）：读 compileSdk 对应平台（没有就取最新装的）的 `platforms/android-N/data/res`，只读默认 `values` 和文件资源；Kotlin / Java 的 `android.R.string.ok`、XML 的 `@android:color/white`、`?android:attr/x`、`?android:x` 可 Ctrl+B 跳到 SDK 里的声明（只读打开）、悬停显示值，`android.R.color.x` / `@android:color/x` 的行显示色块 | ✅（用假 SDK 平台目录验证；真 SDK 的大小和内存未实测） |
| Compose 颜色分量写法（2026-10-28，照 AS 的 `ComposeColorLineMarkerProviderDescriptor`）：Kotlin 里 `Color(255, 0, 0)`、`Color(0x00, 0x80, 0x80, 0xFF)`（Int 0–255，十进制或 `0x`）、`Color(1f, 0.5f, 0f, 0.5f)`（Float 0–1）、具名的 `Color(red = …, green = …, blue = …, alpha = …)`（具名和位置参数可混用）的行显示色块；点色块弹出取色器，选中后按 AS 的写法改写整个参数表：总是带 alpha，原来有具名参数就全部具名，有 `0x` 就写大写十六进制，Float 保留 3 位小数（`0.502f`、`1.0f`）；超出范围、参数不是字面量时不显示。Linux 实测：三种写法都出色块，点色块选色后分别改成 `Color(red = 59, green = 130, blue = 246, alpha = 255)`、`Color(0.792f, 0.541f, 0.016f, 1.0f)`、`Color(0xDC, 0x26, 0x26, 0xFF)` | ✅ |
| 取色器的 Resources 页（2026-11-08，照 AOSP 的 `AndroidAnnotatorUtil.ColorRenderer` 和 `createAndShowColorPickerPopup` / `CompactResourcePicker`）：点颜色色块弹出的取色器有 Resources 和 Custom 两个页签。Resources 页上面是搜索框和 Project / Android 来源切换（没有框架资源时 Android 灰掉），下面列出颜色资源（色块、名字、颜色值），当前引用的那个高亮，点一个就把它写回原处并关掉弹窗：XML 里写 `@color/x` / `@android:color/x`，代码里写 `R.color.x` / `android.R.color.x`。Custom 页是原来的调色板 / HSLA 取色器，选色后写成颜色字面量（盖掉 `@color/x` 时写 `#RRGGBB`，不透明度不是 100% 时写 `#AARRGGBB`）。XML 里的 `@color/x` 现在也弹取色器，默认打开 Resources 页（以前是跳到声明）；字面量默认打开 Custom 页；代码里的 `R.color.x` 只有 Resources 页（不能写字面量）；Compose 的 `Color(…)` 只有 Custom 页。Escape 或点弹窗外面关闭。没做：Libraries 和 Theme Attributes 来源、颜色状态列表（selector）。Linux 实测：layout 里 `@color/brand` 的色块弹出 Resources 页，`brand` 高亮，搜 `acc` 只剩 `accent`，点它后变成 `@color/accent`；`#FF0000` 的色块打开 Custom 页，点调色板的蓝色后变成 `#2563EB`、弹窗关闭；Escape 关闭 | ✅ |
| 字符串引用折叠显示成值（AS 的 Android String References 折叠） | ✅（照 AOSP `ResourceFoldingBuilder` / `InlinedResource`：Kotlin / Java 里的 `R.string.x`、`R.dimen.x`、`R.integer.x` 默认折叠成值；`getString(R.string.x, …)`、`getText`、`getInteger`、`getDimension*`、`getQuantityString` 调用连同接收者（`context.getString(…)`、`requireContext().getString(…)`）整段折叠，格式串里的 `%1$s` / `%d` 换成 `{参数}`；XML 属性值 `"@string/x"`、`@dimen`、`@integer`、`@bool` 折叠；字符串加引号、超过 60 字符截成 “…”，整数和一个字符的值显示成 `名字: 值`；值取默认文件夹的，跟随 `@string/a` 引用；`android.R` / `@android:` 不折叠。光标或选区所在的行展开显示代码，离开再折上；点折叠块把光标放进去并展开；编辑时折叠块跟着移动，停手后重新计算。Settings › Editor › Code Folding › Android › String References 可关。编辑器的行内折叠复用 vendor 编辑器的 inline token 渲染（`set_display_folds`，只显示不进文档和撤销历史）。不做：plurals（扫描器不存 plurals 的值）、Ctrl+- / Ctrl+= 单独展开某个字符串折叠。Linux Xvfb 实测，Windows 需真机验证） |
| 框架资源的 Find Usages（2026-11-08）：`android.R.color.white`、`@android:color/white`、`?android:attr/x` 上 Alt+F7 列出声明（SDK 里）和项目里的用处（代码里的 `android.R.type.name`，XML 里的 `@android:type/name`；attr 还有 `?android:x` 和 `<item name="android:x">`，style 还有 `parent="android:X"`），按 Declarations / code / XML 分组；在 SDK 的只读 values 文件里声明名字上 Alt+F7 或 Ctrl+B 也一样。翻译：AS 的 Translations Editor 只列模块自己的资源，不列框架资源，所以不做 | ✅（假 SDK 平台目录 Linux 实测：Kotlin 和 layout 里的 `android.R.color.black` / `@android:color/black` 都列出，SDK colors.xml 上 Ctrl+B 弹出这 2 处；Translations Editor 见第 31 节，vector drawable 见第 32 节，shape / selector 预览见第 39 节，Merged Manifest 见第 41 节） |

Linux 实测：MainActivity.kt 里 Ctrl+B `R.string.app_name` 弹出 values 和 values-zh 两个声明，悬停显示值；Ctrl+B `R.color.purple_500` 打开 colors.xml 第 2 行；Alt+F7 分组正确；MainActivity.kt 和 activity_main.xml 的 gutter 显示紫色、青色色块（`@color/accent` 跟随到 teal_200）和 ic_logo 缩略图。截图：reports/Android资源-2026-10-15/。

## 20. Gradle 文件辅助（2026-10-15）

代码：`src/domain/version_catalog.rs`（解析 `*.versions.toml`、访问器和目录内引用）、`src/domain/dependency_versions.rs`（找版本位置、Gradle 版本排序、选新版本）、`src/infra/catalog_files.rs`（找项目的 catalog，含 settings 里 `from(files(...))` 创建的）、`src/infra/maven_versions.rs`（Google Maven、Maven Central、Gradle Plugin Portal 查版本，磁盘缓存一天）、`src/usecase/dependency_updates.rs`，接入 `src/index/service.rs`、`src/ui/completion.rs` 和 `src/ui/file_editor/fixes.rs`。

| 功能 | 状态 |
|---|---|
| Ctrl+B / Ctrl+点击：build 脚本里的 `libs.androidx.core.ktx`、`libs.plugins.x`、`libs.versions.x`、`libs.bundles.x` 跳到 `libs.versions.toml` 的对应条目；toml 里 `version.ref = "x"` 跳到 `[versions]`，bundle 成员跳到 `[libraries]` | ✅ |
| 悬停：显示访问器、解析后的坐标（`androidx.core:core-ktx:1.13.1`，bundle 列出全部成员）和 catalog 文件 | ✅ |
| Find Usages（Alt+F7，在 toml 的键上）：分 Declarations、catalog 内引用、build 脚本引用三组；`libs.androidx.core` 不会误算成 `libs.androidx.core.ktx` 的用法 | ✅ |
| `libs.` 补全：在 build 脚本里逐段补全 catalog 访问器，条目显示坐标或版本 | ✅ |
| 新版本警告（AS 的 GradleDependency 检查）：build 脚本的 `"g:a:v"` 和 `id("x") version "v"`、catalog 的版本（`[versions]` 和内联版本）有更新时黄色波浪线，提示 “A newer version of g:a than v is available: w”；稳定版只推荐稳定版，预览版可推荐更新的预览版；动态版本不提示 | ✅ |
| Alt+Enter（Show Context Actions）：弹出所在行的快速修复，“Change to w” 直接改版本 | ✅ |
| 版本来源：androidx、com.android、com.google.android、Firebase 等查 Google Maven，其他查 Maven Central，插件查 Gradle Plugin Portal；结果缓存在 `~/.cache/Junction/maven-versions/`，一天后重查，失败一小时后重试 | ✅ |
| Project Structure 对话框（见第 61 节） | ✅ |
| Alt+Enter “Replace with new library catalog declaration for x”（AS 的 UseTomlInstead）：build 脚本里写死的 `"g:a:v"` 依赖和 `id("x") version "v"` 插件改成 `libs.x` / `alias(libs.plugins.x)`，同时在 `libs.versions.toml` 加 `[versions]` 和 `[libraries]`/`[plugins]` 条目（缺的段按 Gradle 顺序新建）；catalog 已有同坐标条目时改为 “Replace with existing version catalog reference 'x'” | ✅ |
| Groovy 脚本（`build.gradle`）里的 `libs.` 补全和跳转：与 Kotlin 脚本相同 | ✅ |
| `buildSrc` 常量（2026-10-22）：Kotlin 脚本里本来按索引解析；Groovy 脚本不建索引，另按名字解析：`Deps.coreKtx`、`Deps.Android.minSdk` 这样以类名开头的限定名 Ctrl+B 跳到 buildSrc（或工程里任一 Kotlin / Java 类）的成员，类名本身跳到类；`Deps.` 后补全该类的成员 | ✅ |
| buildSrc 常量的 Find Usages（2026-10-22）：在 `Deps.kt` 里 Alt+F7，结果多一组 “Groovy build scripts”，列出 `build.gradle` 里解析到该声明的 `Deps.coreKtx`（同名的 `libs.coreKtx` 等不算） | ✅ |
| buildSrc 补充（2026-10-22）：Rename（Shift+F6）buildSrc 常量时，Groovy `build.gradle` 里解析到它的 `Deps.coreKtx` 一并列出并改名；buildSrc 下 Kotlin / Java 文件里的 `"g:a:v"` 依赖字符串也有新版本警告和 “Change to …” | ✅ |
| buildSrc 里用字符串模板拼出的版本（2026-10-28，`dependency_versions::constant_sites`）：buildSrc 的任一 Kotlin / Java 文件里有 `"g:a:${Versions.core}"` 或 `"g:a:$coreVersion"`，被引用的版本常量（`const val core = "1.10.1"`、Java 的 `String core = "1.10.1"`，同文件或别的 buildSrc 文件）就按 `g:a` 查新版本，黄色波浪线标在常量的值上，Alt+Enter “Change to …” 改常量；一个常量被多个依赖用时按第一个。Linux 实测（本机连不上 Google Maven，预先写了版本缓存）：`Deps.kt` 里 `"androidx.core:core-ktx:${Versions.core}"`，打开 `Versions.kt` 后 `const val core = "1.10.1"` 的值上出现 “A newer version of androidx.core:core-ktx than 1.10.1 is available: 1.13.1”，没被引用的 `unused` 不标；Alt+Enter 选 Change to 1.13.1 后文件里改成 `"1.13.1"` | ✅ |

Linux 实测（容器访问不了 dl.google.com，androidx 和 AGP 用预先写入的缓存，其他是实际联网结果）：build.gradle.kts 里 Ctrl+B `libs.androidx.core.ktx` 跳到 toml 第 9 行；toml 里所有旧版本都有警告，Alt+Enter 选 “Change to 1.13.1” 后版本被替换；`version.ref` 跳到 `[versions]`；Alt+F7 列出 build 脚本里的用法；`libs.andr` → `androidx` → `core.` → `ktx` 逐段补全。截图：reports/Gradle文件辅助-2026-10-15/。

## 21. 测试（2026-10-15）

代码：`src/domain/testing.rs`（找测试类和方法、选 Gradle 任务、结果树、状态行和时长格式）、`src/usecase/run_tests.rs`、`src/infra/gradle_tests.rs`（init script 逐条报告测试事件，跑完读 JUnit XML 报告）、`src/infra/gradle.rs` 的 `module_from_files`（没同步过时按 build 文件找模块），界面 `src/ui/test_service.rs`、`src/ui/test_view.rs`、`src/ui/file_editor/test_marks.rs`，Run 工具窗口的标签页在 `src/ui/run_views.rs`。

| 功能 | 状态 |
|---|---|
| gutter 运行图标：`src/test*`、`src/androidTest*` 里的 Kotlin / Java 文件，测试类显示 ▶▶、`@Test`（及 JUnit 5 的 `@ParameterizedTest` 等）方法显示 ▶；抽象类、companion object 不显示；嵌套类按 `Outer$Inner` | ✅ |
| 图标跟随上次结果：通过绿色对勾、断言失败黄色、异常红色（AS 的 `runSuccess` / `runFailed` / `runError`） | ✅ |
| 点击图标弹出 “Run 'ExampleUnitTest.addition_isCorrect'  Ctrl+Shift+F10”；Ctrl+Shift+F10（macOS ⌃⇧R）运行光标所在的方法，不在方法里时运行所在类 | ✅（弹窗有 Run、Debug、Run with Coverage；Modify Run Configuration 未做） |
| Gradle 任务：单元测试 `:app:testDebugUnitTest --tests a.ATest.method`（纯 JVM 模块 `:core:test`），仪器测试 `:app:connectedDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=…`；变体跟随 Build Variants；没同步过时按最近的 build 脚本和 settings 脚本找模块 | ✅（仪器测试未在真机验证） |
| Run 工具窗口标签页：应用的 “app” 和测试运行（运行中图标为 Rerun，结束后为 JUnit），开始测试自动打开 Run 窗口并切到测试标签 | ✅（2026-12-07：标签栏前面是 “Run” 标题，选中的标签是圆角高亮，和 Build、Problems 一样；只有一个 Hide。Linux 实测） |
| 测试运行视图工具栏：Rerun、Rerun Failed Tests、Stop、Show Passed、Show Ignored、Sort Alphabetically、Sort by Duration、Expand All、Collapse All | ✅ |
| 状态行（IntelliJ 文案和配色）：“1 test failed, 2 passed, 1 ignored” + 灰色 “4 tests total, 25 ms”；运行中显示进度；停止时 “Stopped. … 1 / 3 tests”；编译失败 “Test events were not received” | ✅ |
| 结果树：Test Results › 测试类 › 测试，结果图标和时长（IntelliJ 的窄格式 “1 sec 234 ms”）；类可折叠；双击跳到源码 | ✅ |
| 右侧控制台：根节点显示 Gradle 输出，类节点显示类的输出和各测试的输出 / 失败，测试节点显示它的 stdout / stderr、断言两侧（“Expected :4 / Actual :5”）和堆栈 | ✅ |
| 断言两侧下方的 `<Click to see difference>` 链接（2026-10-20，照 IntelliJ）：点击在对比窗口打开 Expected / Actual 两段文本（标签页名 “CalcTest.adds (Expected vs Actual)”，只读）。Linux 实测 `assertEquals(3, first)` 打开 3 对 13 的对比 | ✅ |
| JUnit XML 报告：跑完读本次写入的 XML，补上事件里没有的测试（仪器测试只有 XML） | ✅ |
| 编译失败：错误交给编辑器标红（同 Make Project），弹 “Error running '…'” 通知 | ✅ |
| Project 窗口右键运行测试（2026-10-20，照 IntelliJ 的 AllInPackage / AllInDirectory 生产者）：测试源集里的包目录 “Run / Debug 'Tests in 'com.example''”（单元测试 `--tests 'com.example.*'`，仪器测试用 runner 的 `package` 参数）；源集、源根、`src` 和模块目录 “Run / Debug 'Tests in 'app''”（整个模块，`src` 和模块目录只跑单元测试，且只在有单元测试时出现）；测试文件 “Run / Debug 'CalcTest'”。Linux 实测：右键 `test/java/demo` 运行得到 CalcTest 的结果树，Debug 在断点停下 | ✅ |
| 临时运行配置（2026-10-20，照 IntelliJ 的 temporary configurations）：从 gutter、Ctrl+Shift+F10 或 Project 窗口跑测试，会生成同名的临时配置（如 “CalcTest.adds”、“Tests in 'app'”），标题栏下拉自动选中它，排在应用配置之后、最新的在上，最多 5 个；选中时标题栏的 Run / Debug / Stop 和 Run 菜单作用于这个测试。Linux 实测：gutter 运行 CalcTest.adds 后下拉选中它，点 Run 重跑，点 Debug 在断点停下，Stop 结束 | ✅（不能保存成永久配置，重启后不保留） |
| Run with Coverage（2026-10-21，照 IntelliJ 的 Coverage 和 AS 的 JaCoCo 运行器）：gutter 弹窗、Project 窗口右键、Run 菜单 “Run '…' with Coverage”、标题栏运行控件的 ⋮（More Actions）都能用。init script 给模块加 `jacoco` 插件，测试任务结束后（失败也算）由 `junctionCoverage` 任务写 XML 报告到 `build/junction-coverage/<任务>.xml`；Android 模块取当前变体的 javac / Kotlin 输出，去掉 R、BuildConfig、Manifest。仪器测试（2026-10-21）：init script 给构建类型打开 `enableAndroidTestCoverage`（AGP 7.3 以前是 `testCoverageEnabled`），跑 `connected<变体>AndroidTest` 后用 `--continue` 接着跑 `junctionCoverage`，读设备拉回的 `build/outputs/code_coverage/<变体>AndroidTest/connected/**/*.ec` | ✅（未在 Android 项目和真机上实测；报告任务在容器里用模拟的 `.ec` 验证过） |
| Coverage 工具窗口（右侧，第一次跑覆盖率时出现）：列 Element、Class, %、Method, %、Line, %、Branch, %，格式 “50% (1/2)”（向下取整）；包可折叠，只有一个包时自动展开；双击类打开源码；Hide Coverage 清掉报告和编辑器标记 | ✅（没有按包分层、Flatten Packages、排序、Generate Coverage Report） |
| 编辑器覆盖标记：被测代码的行左侧绿条（执行过）、黄条（有分支没走到）、红条（没执行），改动标记画在上面 | ✅（改了代码后不标过期） |
| 测试历史（2026-10-22，照 IntelliJ 的 SMTestRunnerResultsForm / TestResultsXmlFormatter / ImportTestsGroup）：每次跑完把结果按 IntelliJ 的格式（`<testrun>`、`<count>`、`<suite>`、`<test>`、`<output>`、`<diff>`）存为 `<缓存目录>/test-history/<项目>-<哈希>/<配置名> - yyyy.MM.dd at HHh MMm SSs.xml`，只留最近 10 个。测试工具栏 Test History（时钟图标）列出 “CalcTest (2026/10/22 06:43)”，最新的在上，点击在测试标签里打开（结果树、输出、失败、断言对比都还原；同名临时配置还在时 Rerun 可用）。Import Tests from File…（工具栏按钮和 Find Action）可打开 IntelliJ 导出的结果文件或 JUnit XML 报告，失败时弹 “Import Failed”。Linux 实测：真实 Gradle 跑 CalcTest 一次失败一次通过，历史里两条，打开较早那条显示 subtracts 失败、Expected 4 / Actual 5 和堆栈 | ✅（没有 IntelliJ 的 Export Test Results 为 HTML；Linux 容器里没有文件选择对话框，导入只用单元测试验证） |

Linux 实测（Xvfb）：JDK 21 + Gradle 8.14 的纯 Java 多模块项目（`:core`，JUnit 4，通过 / 断言失败 / 异常 / `@Ignore` 各一个），未同步直接运行：
- 打开 CalcTest.java，类上 ▶▶、三个 `@Test` 方法上 ▶；点类图标弹出 “Run 'CalcTest'  Ctrl+Shift+F10”，运行 `:core:test --tests com.example.calc.CalcTest`；
- Run 窗口打开测试标签，结果树 adds ✓ 28 ms、later 忽略、throwsError 红色、addsWrong 黄色，状态行 “2 tests failed, 1 passed, 1 ignored  4 tests total, 32 ms”；gutter 图标随之变为对应结果；
- 光标在 addsWrong 里按 Ctrl+Shift+F10 只跑这个方法，标签名 “CalcTest.addsWrong”；选中它，控制台从 “Expected :5 / Actual :4” 开始，堆栈截到 `CalcTest.addsWrong(CalcTest.java:17)`；
- Rerun Failed Tests 只重跑两个失败的测试，adds 的 gutter 仍为绿色；结束后 Stop、（无失败时）Rerun Failed Tests 置灰；
- 主代码有编译错误时：根节点错误图标、状态行 “Test events were not received”、控制台是 javac 报错，弹出 “Error running 'CalcTest.adds'” 通知。

Android 单元测试（`testDebugUnitTest`）和仪器测试未实测（容器里没有 Android SDK 和设备）。

## 22. Debugger（2026-10-15）

代码：`src/domain/debugger.rs`（类、方法行号表、线程、栈帧、值；断点行到代码位置、包和源文件匹配；IntelliJ 的值 / 栈帧 / 线程显示格式）、`src/infra/jdwp_client.rs`（JDWP 客户端：后台读线程分发回复和事件）、`src/usecase/debug_session.rs`（调试会话）、`src/infra/breakpoint_store.rs`（断点持久化），界面 `src/ui/debug_service.rs`、`src/ui/debug_view.rs`、`src/ui/file_editor/breakpoints.rs`。图标取自 intellij-community 的 expui（breakpoints、run、debugger、toolwindows）。

| 功能 | 状态 |
|---|---|
| 行断点：点行号或 Ctrl+F8（macOS ⌘F8）切换；红点画在行号位置（新 UI 样式），所在行淡红底；生效后变为带勾的 `breakpointValid`；跨会话保存在设置目录 `breakpoints.json`；编辑时随行移动；行号被弹出菜单、下拉挡住时点菜单不再穿过去开关断点（2026-12-10，Linux 实测） | ✅ |
| 断点属性弹窗：右键断点弹出 “CalcTest.java:34”，Enabled 勾选、Condition 输入框（回车或 Done 应用，点外面也应用）、Remove；禁用的断点为空心 `breakpointDisabled` 且行不着色，有条件的断点点上显示 “?” | ✅（More / Breakpoints 对话框、Suspend 的 All / Thread 选择未做） |
| 日志断点：属性弹窗照 IntelliJ 加 “Suspend execution” 和 Log 区（“"Breakpoint hit" message”、“Stack trace”、“Evaluate and log:” 加表达式框）；Shift+点行号直接加一个不挂起、记录命中消息的断点；不挂起的断点画成黄点（expui 的 `breakpointUnsuspendent` 系列）。命中时（条件成立后）往 Debug 的 Console 打印 IntelliJ 的原文：“Breakpoint reached at com.example.calc.CalcTest.totals(CalcTest.java:34)”、“Breakpoint reached” 加每帧 `\tat …`、表达式的值（字符串原文、对象 `toString()`；出错为 “Unable to evaluate the expression "…" : …”），不挂起就接着跑；跨会话保存 | ✅ |
| 条件断点：命中时在该帧求值条件，为 false 就继续运行；条件出错时照 IntelliJ 停下，并提示 “Failed to evaluate breakpoint condition '…'. Reason: …” | ✅ |
| 断点设到类上：已加载的类直接设；没加载的类用 ClassPrepare（`包名.*`）等它加载再设，并按 SourceFile 过滤；一行在多个方法里有代码（lambda、构造器）时每处都设 | ✅ |
| Debug 测试：测试 gutter 弹窗 “Debug 'CalcTest.adds'  Ctrl+Shift+F9”（macOS ⌃⇧D），Ctrl+Shift+F9 调试光标处的测试；Gradle 的测试 JVM 带 JDWP 挂起等待，Junction 连上、设断点后放行；测试结果照常进 Run 窗口 | ✅ |
| 执行点：暂停时打开源码并定位，所在行蓝底（IntelliJ 的 EXECUTIONPOINT 样式，无 gutter 箭头）；切换栈帧跟着跳 | ✅ |
| Debug 工具窗口（Alt+5）：会话名和状态；工具栏 Resume（F9）、Pause、Stop（Ctrl+F2）、Step Over（F8）、Step Into（F7）、Step Out（Shift+F8）、Run to Cursor（Alt+F9）；“Threads & Variables” 和 “Console” 标签 | ✅（F7 在调试暂停时是 Step Into，否则仍是 Diff 的 Next Difference） |
| Frames：线程下拉（`"Test worker"@1: SUSPENDED`，可切换线程）、栈帧 `adds:12, CalcTest (com.example.calc)`，JDK / JUnit / Gradle 帧灰显 | ✅ |
| Variables：`this` 和可见局部变量（按槽位顺序），IntelliJ 的值格式（`4`、`'a' 97`、`"hello"`、`null`、`{CalcTest@444}`、`{int[3]@56}`）和图标；对象展开为实例字段（含父类，隐藏静态和合成字段），数组展开前 100 个元素 | ✅ |
| 值的描述：类覆盖了 `toString()` 的对象显示 `{Point@12} "Point(3)"`，java.util 集合显示 `size = 3` 并展开为元素（Map 展开为条目），包装类型显示值 `{Integer@447} 1` | ✅ |
| 求值（新 UI 的 Variables 顶部输入框）：Enter 求值，结果作为第一行；Ctrl+Shift+Enter（macOS ⇧⌘↩）或 + 按钮加为 Watch；Watches 每次暂停 / 切帧重算，跨会话保存在 `watches.json`，行尾 × 删除 | ✅（Alt+F8 的独立 Evaluate 对话框、代码片段模式未做） |
| 表达式：局部变量、`this` 的字段、当前类的静态字段、类名（`Math`、同包类、`java.util.Collections`）；字段和 Kotlin 属性（无字段时走 `getX()` / `isX()`）、数组下标和 `length`、实例 / 静态方法调用（按参数个数沿继承链找，参数自动拓宽和装箱）、`+ - * / %`、比较、`&& || !`、字符串拼接（对象调 `toString()`）、自动拆箱；错误信息照 IntelliJ（“Cannot find local variable 'y'”、“Method threw 'java.lang.NumberFormatException' exception.”） | ✅（new、类型转换、instanceof、赋值、数组创建见下两行；lambda 未做：IntelliJ 要先把 lambda 编译成类再定义到被调试的 VM 里，Junction 没有编译器；Kotlin 扩展函数未做） |
| 求值的 new、类型转换、instanceof、赋值（2026-10-20）：`new Point(1, 2)`、`new java.util.ArrayList(list)`（ClassType.NewInstance，按实参选最合适的构造器；Kotlin 写法 `Point(1, 2)` 找不到同名方法时当作构造）；嵌套类按 `Outer.Inner` 或当前类里的简名找到；`(int) 3.9`、`(byte) 300`、`(double) a / 2` 照 Java 的截断和溢出；`(String) x`、Kotlin `x as String` 检查类型，不符时报 “java.lang.ClassCastException: class … cannot be cast to class …”；`instanceof` / Kotlin `is` / `!is` 沿父类和接口判断；赋值 `a = 5`、`p.x = 10`、`COUNT = 8`、`numbers[0] = 'a'`（局部变量、字段、静态字段、数组元素，按声明类型转换和装箱，类型不符报 “Incompatible types”）；含赋值的求值后 Variables 自动刷新；方法重载也改为按实参类型挑（`Math.max(a, 100)` 用 int 版、`list.remove(0)` 用 remove(int)） | ✅ |
| 求值的数组创建（2026-10-20）：`new int[3]`、`new String[n][]`、`new long[2][3][1]`、带初始化的 `new int[] {1, 'b', a}`、`new String[][] {{s}, {}, null}`，Kotlin 的 `intArrayOf(…)` 等和 `arrayOf(…)`（元素类型 Object）；照 IntelliJ 数组类未加载时的做法，用 `java.lang.reflect.Array.newInstance` 创建再逐个写入元素（按元素类型转换，类型不符报 “Incompatible types”，负长度报 NegativeArraySizeException）；方法重载按数组类型挑（`Arrays.toString(int[])` 不会选到 `long[]` 版） | ✅ |
| Debug 'app'：标题栏 Run 右边的 Debug 按钮、Shift+F9（macOS ⌃D）；构建、安装后以 `am start … -D` 启动（应用等调试器），通过 adb 的 `jdwp:<pid>` 连上进程，设断点后放行；Run 控制台显示 “Waiting for application to come online: …” | 🟡（只在模拟 adb 下验证：adb 服务端协议 + 真实 JVM，未在真机 / 模拟器验证） |
| Attach debugger：Device Explorer 进程页右键 “Attach debugger”，附加到已在运行的可调试进程 | 🟡（同上） |
| Disconnect：Debug 工具栏 Stop 右边的按钮（expui `exit` 图标），JDWP `VirtualMachine.Dispose` 后断开，程序去掉断点继续运行（测试照常跑完出结果）；Console 显示 “Disconnected from the target VM, address: '127.0.0.1:…', transport: 'socket'” | ✅ |
| Attach Debugger to Android Process 对话框（2026-10-21，`src/ui/attach_debugger_dialog.rs`，照 AS 的 `AndroidProcessChooserDialog`）：Run 菜单和 Find Action 打开 “Choose Process”；在线设备下列出可调试进程（`track-jdwp` 加 DDM `HELO`），默认只列项目的进程（进程名以项目 applicationId 开头），勾 “Show all processes” 列全部；非 0 用户显示 “(user N)”；对话框开着时每两秒刷新；记住上次选的设备和进程（重新打开时选中）；OK 或双击附加调试器。“Use Android Debugger Settings from” 和 “Debug Type” 只有 “[Use default settings]” 和 “Java Only”（没有原生调试）。实测（Xvfb，模拟 adb 服务端）：默认只列 com.example.psd.debug 的三个进程，勾选后多出 systemui；双击后 Debug 窗口开始附加 pid 12400 | 🟡（未在真机验证） |
| Run / Debug 时的 Logcat 联动（2026-10-22，照 AS 运行配置 Miscellaneous 页的 Logcat 选项和 `LogcatToolWindowFactory.showLogcat`）：Edit Configurations 新增 Logcat 区，两个选项默认都关（同 AS）。勾 “Show logcat automatically” 后，Run 或 Debug 启动应用后打开 Logcat 窗口，选中名为 “应用ID (设备序列号)” 的标签，没有就新建一个，读那台设备、过滤 `package:应用ID`。勾 “Clear log before launch” 后，在 `am start` 之前执行 `adb logcat -c`，正在读那台设备的 Logcat 面板一起清空（AS 的 `ClearLogcatListener`）。实测（Xvfb，假 adb）：Run 后出现标签 “com.example.run (emulator-5554)”，过滤 `package:com.example.run`；`logcat -c` 在 `am start` 前 0.3 秒；切到别的标签再 Run，会回到同一个标签而不新建，面板被清空 | ✅（未在真机验证） |

求值扩展的实测：JDWP 集成测试（真实 JVM）覆盖上面每个例子；界面上（Xvfb，JUnit 4 示例停在 `CalcTest.java:10`）在求值框输入 `first = (int) 2.9 + new java.util.ArrayList().size()`，结果 `= 2`，下面的 Variables 随即显示 `first = 2`。

求值实测（同一项目的 `totals` 测试，循环 `sum += items.get(i)`）：右键第 34 行断点输入条件 `i == 2` 回车，断点显示 “?”；Debug 后只在第三次循环停下（`sum = 3`、`i = 2`），`items = {ArrayList@437} size = 3`，展开为 `[0] = {Integer@447} 1` 等；输入 `items.get(i) * 10` 回车得 `30`；Ctrl+Shift+Enter 加 Watch `sum + i = 5`、`items.contains(7) = false`，重启后 Watch 仍在。另有对真实 JVM 的求值集成测试（算术、字符串、字段、getter、集合、Map、静态方法、异常、拆箱、条件）。

日志断点和 Disconnect 实测（同一 `totals` 测试）：第 34 行设不挂起的日志断点，勾 “"Breakpoint hit" message”、Evaluate and log `"sum = " + sum`，第 36 行普通断点；Debug 后 Console 依次打印三遍 “Breakpoint reached at com.example.calc.CalcTest.totals(CalcTest.java:34)” 和 `sum = 0` / `sum = 1` / `sum = 3`，然后停在第 36 行（`sum = 6`）；点 Disconnect，Console 显示 “Disconnected from the target VM, address: '127.0.0.1:37657', transport: 'socket'”，测试跑完并通过。Shift+点第 32 行出现黄点，`breakpoints.json` 记下 `suspend: false`、`log_message: true`。

Linux 实测（Xvfb，JDK 21 + Gradle 8.14 的 calc 项目，未同步）：点第 12 行行号设断点 → `adds` 的 gutter 弹窗选 “Debug 'CalcTest.adds'” → 约 20 秒（含 Gradle 守护进程启动）后在第 12 行暂停，断点变为已验证，Debug 窗口自动打开，线程 `"Test worker"@1: SUSPENDED`，`this = {CalcTest@444}`；F8 到第 13 行；F9 结束，Console 显示 “Connected to the target VM, address: '127.0.0.1:…', transport: 'socket'” 和 “Disconnected from the target VM”，Run 窗口 “1 test passed”。再用 Ctrl+Shift+F9 调试、F7 步入 `Calc.add`：自动打开 Calc.java 第 4 行，变量 `a = 2`、`b = 2`，栈帧 `add:4, Calc` / `adds:12, CalcTest`。JDWP 客户端另有对真实 JVM 的集成测试（断点、局部变量、数组和对象展开、Step Into / Over / Out）。

## 23. Gradle JDK（2026-10-15）

代码：`src/domain/jdk.rs`（JDK、设置值、按 AS 规则选择、`release` 和 `.gradle/config.properties` 解析、识别“找不到 Java”的输出）、`src/infra/jdk_discovery.rs`（查找本机 JDK）、`src/infra/gradle.rs`（每次调用 Gradle 时设置 `JAVA_HOME`），设置页在 `src/ui/settings_dialog.rs`。

| 功能 | 状态 |
|---|---|
| Settings › Build, Execution, Deployment › Gradle：每个 Gradle 构建一个 “Gradle JDK” 下拉，选项照 AS：Detect automatically、`GRADLE_LOCAL_JAVA_HOME`、`JAVA_HOME`、找到的每个 JDK（`jbr-21  JetBrains Runtime version 21.0.3  /path`）、Add JDK…（选目录并校验）；按构建保存在 `settings.conf` 的 `gradle_jdk_<构建>`，值与 AS 的 `gradleJvm` 相同（`#GRADLE_LOCAL_JAVA_HOME` / `#JAVA_HOME` / 路径） | ✅ |
| 自动选择：项目 `.gradle/config.properties` 的 `java.home`（AS 打开过的项目会写） → `JAVA_HOME` → AS 自带 JBR → 最新的 JDK 17+ → 最新的任何 JDK | ✅ |
| 查找位置：Windows 的 `Program Files\Android\Android Studio*\jbr`、`%LOCALAPPDATA%\Programs\Android Studio*`、JetBrains Toolbox（`%LOCALAPPDATA%\JetBrains\Toolbox\apps\AndroidStudio\ch-*\*`）、`Program Files` 下 Java / Eclipse Adoptium / Microsoft / Zulu / Amazon Corretto / BellSoft / Semeru；macOS 的 `/Applications/Android Studio*.app`、Toolbox、`/Library/Java/JavaVirtualMachines`、Homebrew；Linux 的 `/opt/android-studio*`、`~/android-studio*`、snap、Toolbox、`/usr/lib/jvm`；各平台的 `~/.jdks`、sdkman 和 PATH 上的 `java`；同一 JDK 的多个符号链接只列一次 | ✅（Windows / macOS 未实测） |
| Sync、Build、Run、测试、调试、保存后编译都用所选 JDK | ✅ |
| Gradle 报找不到 Java（`JAVA_HOME is not set…`、`Android Gradle plugin requires Java 17` 等）时弹 AS 的 “Invalid Gradle JDK configuration found”，带 “Open Gradle Settings” 直达设置页 | ✅ |
| Download JDK…（2026-10-16，照 IntelliJ 的 `JdkList.kt` / `JdkInstaller`；`src/domain/jdk_feed.rs`、`src/infra/jdk_download.rs`、`src/ui/jdk_download_panel.rs`）：Gradle JDK 下拉里的 “Download JDK…” 在该构建下展开面板：从 JetBrains 的 JDK 列表（`download.jetbrains.com/jdk/feed/v1/jdks.json.xz`，xz 解压）取本机系统和架构可用的版本（不含 Early-Access），Version 下拉（新到旧）、Vendor 下拉（该版本的厂商，Oracle OpenJDK 在前）、Location（默认 `~/.jdks/<名字>`，同 IntelliJ）；Download 显示 “Downloading… 135 of 215 MB (62%)”，下载后校验 SHA-256，tar.gz 保留文件权限、zip 在 Unix 上按条目设权限，去掉压缩包的根目录，检查 `bin/java`，失败时清理；装好后自动选为该构建的 Gradle JDK（OK 后保存）。HTTPS 改用系统证书库（ureq 的 native-certs），公司代理的自签证书也能用。实测（Xvfb）：下载 Oracle OpenJDK 27（215 MB）到 `~/.jdks/openjdk-27`，`java -version` 正常，Gradle JDK 变成 “openjdk-27 (27)” | ✅ |
| General Settings（2026-10-20）：Gradle user home（设置后作为 `GRADLE_USER_HOME` 传给每次 Gradle 调用，空着时占位显示当前生效的目录）；Offline work（每次 Gradle 调用加 `--offline`，Sync 控制台第一行显示 “· offline”） | ✅ |
| 每个构建的 Distribution（IntelliJ 的 “Gradle from”，2026-10-20）：Wrapper（显示 `gradle-wrapper.properties` 里 `distributionUrl` 的版本，如 “Wrapper (Gradle 8.14.3)”；没有 wrapper 时用 PATH 上的 gradle）或 Specified location（填 Gradle 安装目录，跑它的 `bin/gradle`，目录里没有时提示）；空着等于 Wrapper；Sync 控制台第一行显示 “· Gradle: /opt/gradle” | ✅ |
| 修复（2026-10-20）：设置页改的 Gradle JDK 点 Apply / OK 后没有保存（应用设置时漏拷了这一项） | ✅ |
| 修改 wrapper 的 Gradle 版本、Project Structure 对话框（SDK Location、AGP 版本等） | ✅（第 61 节） |

Linux 实测：去掉 `JAVA_HOME`、PATH 中不含 `java` 启动（即用户截图里的情况），Sync Now 成功，自动用了 `/usr/lib/jvm` 里的 JDK 21；设置页显示 “Detect automatically: java-1.21.0-openjdk-amd64 (21.0.12.1)”，下拉里三个指向同一 JDK 的符号链接只列一次；把 Gradle JDK 设成 `JAVA_HOME`（未设置）后同步，弹出 “Invalid Gradle JDK configuration found / JAVA_HOME is not set and no 'java' command could be found in your PATH. / Open Gradle Settings”，点链接直达 Gradle 设置页。

2026-10-20 Linux 实测：设置页搜 “offline” 直达 Gradle 页；勾 Offline work，Distribution 选 Specified location 填 `/opt/gradle`，Gradle JDK 选 `JAVA_HOME`，OK 后 `settings.conf` 里三项都在；Sync 的控制台第一行 “Gradle JDK: JAVA_HOME … · Gradle: /opt/gradle · offline”，同步成功。

## 24. Rename（2026-10-15）

| 功能 | 状态 |
|---|---|
| 编辑器里 Shift+F6，或右键 Refactor › Rename…：AS 的 Rename 对话框，标题 “Rename Class / Method / Variable…”，“Rename class 'Calc' and its usages to:” 加新名字输入框 | ✅ |
| 参数和局部变量：只改所在作用域里的声明和使用 | ✅（2026-12-08：参数（对话框标题 Rename Parameter）还会改全工程调用处的命名参数 `f(key = …)`，同 IntelliJ；光标在命名参数上时重命名的是被调函数的参数。nowinandroid 实测：把 NiaAppState.kt 的 `deepLinkKey` 参数改成 `deepLink`，改了声明、函数里的一处用处和 MainActivity.kt、NiaAppStateTest.kt 两处命名参数，`deepLinkKey = deepLinkKey` 只改右边） |
| 类、方法、属性等：先找到声明（本文件的声明或 Go to Declaration 的结果，库里的声明拒绝），再在项目所有已索引文件里找整词出现；注释和字符串里的出现默认不改，勾选 “Search in comments and strings” 后列出并一起改；Kotlin `"$name"` 模板里的算代码 | ✅ |
| 对话框列出每一处出现（文件:行 + 该行文本），可逐条取消勾选；底部 “N occurrences in M files” | ✅ |
| 新名字校验：Java / Kotlin 关键字、非法标识符时显示 AS 的 “'class' is not a valid identifier”，Refactor 不生效 | ✅ |
| 类名与文件名相同（`Foo.kt` / `Foo.java`）时 “Rename file 'Foo.java'”，默认勾选，用 `git mv` 改名，打开的标签页跟着改 | ✅ |
| 开始前保存所有编辑器，改完刷新索引、Git 状态，未修改的标签页从磁盘重载并保持光标 | ✅ |
| 光标不在名字上时提示 AS 的 “Cannot perform refactoring. Caret should be positioned at the name of element to be refactored.” | ✅ |
| Undo | ✅ 重命名后右下角通知「Renamed 'a' to 'b'」带 Undo 按钮：文件名改回、每个文件恢复原文；之后文件又被改过就拒绝并提示（AS 用 Ctrl+Z，这里放在通知里） |
| 语义级精确匹配（同名的不同符号，例如别的类的 `add`）（2026-10-29） | ✅ 有语言服务器时用它的 references；没有时（Java / Kotlin）每处出现按 Go to Declaration 的解析判断：解析到别的类的同名成员、同名参数或局部变量（`this.speed = speed` 右边的 `speed`）、别的类里的同名声明时，列表里仍列出但默认不勾，后面标注 “(another symbol: Dog.start)” / “(another symbol: a parameter or local variable)”；父类 / 子类里的同名成员（override）、类的构造函数调用照常勾选；解析不出的保持勾选。Linux 实测：`Car.start` 改成 `launch`，`car.start(10)` 跟着改，`Dog` 里的 `start()` 声明和 `dog.start()` 默认不勾、没被改；字段 `speed` 改成 `velocity`，`this.speed = speed` 变成 `this.velocity = speed`，参数没被改 |
| Rename 的 Preview 窗口（2026-10-29）：对话框左下角 Preview，关掉对话框，在 Find 窗口开 “Refactoring Preview” 标签：标题 “Rename method 'add' to 'plus' — 2 occurrences in 2 files”，按 Code usages / Usages in comments and strings 分组、再按文件列出每处（名字高亮，右侧预览源码）；选中一行或文件按 Exclude（Delete）去掉；Do Refactor 先保存编辑器再改剩下的（期间改过的位置对不上名字就跳过），Cancel 关掉标签。Linux 实测：Calc.add 改名 plus 时 Preview，排除 CalcTest.java 那一处后 Do Refactor，只有 Calc.java 的声明变成 `plus` | ✅ |

Linux 实测（Xvfb，示例 Gradle 项目）：类 `Calc` 改为 `Calculator`，`Calc.java` 改名为 `Calculator.java`（Git 显示为重命名），测试里的 `Calc.add` 跟着改，勾选注释后 Javadoc 里的 `Calc` 也改了，标签页跟到新文件；局部变量 `sum` 改为 `total`，三处全改；方法 `add` 列出声明和两处调用；输入 `class` 时显示错误且不能提交。

## 25. Optimize Imports（2026-10-15）

| 功能 | 状态 |
|---|---|
| Java / Kotlin 文件里 Ctrl+Alt+O（Find Action 里也能找到 “Optimize Imports”），可 Ctrl+Z 一步撤销，光标留在原来的代码上 | ✅ |
| 删掉文件里没用到的 import、重复的 import、本包的 import、Java 的 `java.lang.*` 单类 import；`*` 导入保留；Kotlin 运算符和委托函数（`getValue`、`setValue`、`plus`、`invoke`、`contains` 等）不写名字也会用到，保留；`import a.B as C` 按别名判断 | ✅ |
| 按 IntelliJ 默认代码风格排序：Kotlin 为其他、`java.*`、`javax.*`、`kotlin.*`、别名导入，组间不空行；Java 为其他，空行，`javax.*` 与 `java.*`，空行，`import static` | ✅ |
| 结果用提示显示：“Removed 3 unused imports”、“Rearranged imports”、“Unused imports not found” | ✅ |
| Project 窗口对目录批量优化（2026-10-21，见第 11 节 Project 窗口右键） | ✅ |
| Settings › Editor › Auto Import 页（2026-10-22）：Java、Kotlin 各一个 “Optimize imports on the fly”（默认关，同 IntelliJ）；勾上后 Ctrl+S 保存时静默删未用的 import 并排序，光标在 import 块里（正在写 import）时不动；IntelliJ 是编辑过程中随高亮完成就做，这里改在保存时做，切标签等自动保存不触发 | ✅ |
| import 块里的注释（2026-10-22，照 IntelliJ 的 `ImportHelper`）：写在 import 行尾的注释跟着这行 import 一起排序（import 被删时注释一起删）；夹在 import 之间的整行注释（含多行 `/* */`）移到排好的 import 后面 | ✅ |

“是否用到”按文件里出现的整词判断（注释里出现也算用到），不做类型解析：只在注释里提到的类，其 import 会被保留。

Linux 实测（Xvfb）：`Shapes.kt` 里 7 条 import（含重复的 `java.io.File`、本包的 `Calc`、未用的 `File`）优化后剩 `java.util.UUID`、`kotlin.math.PI`、`kotlin.math.max` 三条，光标仍在原行，Ctrl+Z 一步恢复。

## 26. Introduce Variable（2026-10-15）

| 功能 | 状态 |
|---|---|
| Kotlin / Java 文件里 Ctrl+Alt+V，或右键 Refactor › Introduce Variable…、Find Action | ✅ |
| 有选区时用选中的表达式（不是表达式时提示 “Selected block should represent an expression”）；没有选区时弹 AS 的 “Expressions” 列表，列出光标处由内到外的表达式，上下键移动时在代码里高亮对应表达式 | ✅ |
| 名字建议照 IntelliJ 的 KotlinNameSuggester：调用名 / 属性名去掉 `get` / `is` / `set` 前缀再取驼峰后缀（`user.getName()` → `name`），字面量按类型（字符串 `string` / `str` / `s` / `text`，整数 `i` / `n`，布尔 `bool` / `b`），最后是 `value`；与函数里已声明的名字冲突时加数字；关键字转义（`class` → `klass`） | ✅ |
| Introduce Variable 对话框：名字、建议名（点击即填入）、“Replace all occurrences (N occurrences)”（同一代码块里出现多次时，默认全部替换）、Kotlin 的 “Declare with var”、Java 的 “Declare final”；名字非法时提示并不能提交 | ✅ |
| 声明插在第一个被替换处所在语句之前，沿用该语句的缩进；表达式本身就是一条语句（如单独一行的 `foo()`）时整条语句变成声明；一次 Ctrl+Z 撤销 | ✅ |
| Java 的类型从表达式可见的信息推出：字面量、`new Foo<T>(…)`、强转、比较和逻辑运算（`boolean`）、含字符串的 `+`（`String`）；推不出时提示 “Cannot perform refactoring without a type” | ✅ |
| 不在代码块里（类属性初始化）时提示 “Cannot refactor in this place” | ✅ |
| 表达式体函数 `fun f(a: Int) = a * 2 + a * 2` 先转成代码块（IntelliJ 的 ConvertToBlockBody）：`{ val value = a * 2; return value + value }`，没写返回类型时按表达式补上 `: Int`；推不出类型时提示 “Cannot convert to a block body without the function's return type” | ✅ |
| Kotlin 的 “Specify type explicitly”（`val x: Int = …`）：类型从表达式推出时才出现，默认不勾：字面量、`Foo<T>(…)` 构造调用（Compose 文件里不算，大写函数多是 composable）、`as` / `as?`、比较和逻辑运算、字符串拼接、函数参数，以及数字四则运算取最宽的类型 | ✅ |
| Java / Kotlin 方法调用、字段 / 属性读取的类型按声明推断（`user.getAddress()` → `Address address = …` 并补 import；Kotlin 的 “Specify type explicitly” 同样出现）：沿接收者链逐层解析（局部变量、参数、字段、类名、`this` / `super`），在本文件、项目和外部库源码里找声明，找不到时沿父类找；按接收者的类型实参替换类的类型参数（`Box<User>.get()` → `User`），方法自己的类型参数推不出时不写；Kotlin 里 Java 的 getter 当属性读、Java 类型换成 Kotlin 的（`int` → `Int`），没写类型的属性按初始化式推断 | ✅（Linux 实测：Java Introduce Variable 得到 `Address address = user.getAddress();` 并补 import，一次撤销全部还原；Kotlin 勾 Specify type 得到 `val toy: Toy = owner.toy` 并补 import） |
| AS 的就地模式（IntelliJ 默认）：Settings › Editor › Code Editing › Refactorings 的 “Specify refactoring options” 选 In the editor（默认）时，Ctrl+Alt+V 不弹对话框：多处出现时先弹 “Multiple occurrences found”（Replace this occurrence only / Replace all N occurrences），然后用第一个建议名直接声明，名字选中，输入时声明和各处用到的地方同步修改，Enter / Esc 结束；选 In modal dialogs 时仍用上面的对话框 | ✅（Linux 实测：Kotlin `owner.toy` 两处，选 Replace all 2 occurrences 后输入 `plaything`，三处同步变成 `val plaything = owner.toy`、`println(plaything)`、`print(plaything)`） |
| 就地模式的浮层（声明的名字下方）：建议名列表（当前名字加底色，上下键或点击换名字）和选项，Kotlin 的 Declare with var（Alt+V）、Specify type explicitly（Alt+T，类型推得出时才有，勾上时补 import），Java 的 Declare final（Alt+F）；切换时按当前名字重写声明，同步编辑继续 | ✅（Linux 实测：Kotlin 选 Replace all 后下键换成 `value`、Alt+T、Alt+V、输入 `gift` 回车，得到 `var gift: Toy = owner.toy` 并补 `import com.example.model.Toy`，两处使用同步；Java Alt+F 得到 `final Address address = user.getAddress();`） |

Linux 实测（Xvfb）：Kotlin 里光标在 `user.getName()` 上按 Ctrl+Alt+V，弹出 Expressions 列表（`user`、`user.getName()`、`"Hello " + user.getName()`、`println(…)`），选第二项时代码里对应高亮；对话框建议 `name`、`value`，3 处出现默认全部替换；Refactor 后在第一处语句前插入 `val name = user.getName()`，三处都换成 `name`。

## 27. Introduce Constant（2026-10-15）

| 功能 | 状态 |
|---|---|
| Kotlin / Java 文件里 Ctrl+Alt+C，或右键 Refactor › Introduce Constant…、Find Action；选表达式的方式与 Introduce Variable 相同（选区或 “Expressions” 列表） | ✅ |
| Kotlin：只接受编译期常量（字面量、不含模板的字符串、它们的运算、`toInt()` / `shl` 等转换和位运算、本文件的 `const val`），否则提示 IntelliJ 的 “Can't introduce constant for non constant expression”；生成 `private const val NAME = …`，放在包含该表达式的顶层声明之前（KDoc 仍跟着原声明），后面空一行 | ✅ |
| Java：表达式不能用到局部变量、参数、`this` 或实例字段，否则提示 “Selected expression cannot be a constant initializer”；生成 `public static final 类型 NAME = …;`，放在最近的可含静态成员的类的第一个成员之前（IntelliJ 默认可见性 public） | ✅ |
| 名字照 IntelliJ：字符串常量先用其内容（`"Hello, world"` → `HELLO_WORLD`，NameUtil.capitalizeAndUnderscore），再是变量名建议的大写形式（`STRING`、`STR`、`I`…）；与文件中已有名字冲突时加数字 | ✅ |
| 同一文件里相同的表达式全部列为可替换处；“Replace all occurrences” 默认值照 AS：Kotlin 勾选，Java 不勾选（INTRODUCE_CONSTANT_REPLACE_ALL） | ✅ |
| Java 的 Visibility 单选（Public / Protected / Package private / Private），默认 Public，记住本次会话里上次的选择（AS 记在 INTRODUCE_CONSTANT_VISIBILITY 里，跨重启）；放进接口时不显示，生成 `类型 NAME = …;`（接口字段本来就是 public static final） | ✅ |
| Java 表达式用到本类的字段（如 `MAX`）时，常量放在最后一个被用到的字段之后，避免前向引用 | ✅ |
| Kotlin 只引用 `const val` 的字符串模板（`"v$VERSION ${K + 1}"`）也算常量；名字建议不取模板内容 | ✅ |
| Kotlin 放进 `companion object` | ➖ AS 的 K2 实现也只放在文件顶层（KotlinIntroduceConstantHandler 只保留 KtFile 作为目标） |
| Java 的 “Move to another class”：勾选后填 “To class:”（简单名或全限定名，本次会话记住上次的），常量放进项目里那个 Java 类（嵌套类也行）的第一个成员之前，enum 放在常量列表的 `;` 之后，空类体里单独一行；本文件的用处改成 `Nums.PI`，类在别的包且没导入时加 import；表达式用到原类的字段时写成 `Circle.MAX`；放进接口时省略修饰符；找不到类提示 “Class X does not exist”，没填时提示 “Target class name is not specified” | ✅ |
| Java 的 “Extract as enum constant”：常量要去的类（本类，或 Move to another class 填的类）是 enum，且有一个单参数构造函数能接收表达式的类型（相同、装箱、拓宽、Object / Number / CharSequence，照 EnumConstantsUtil.isSuitableForEnumConstant）时出现，默认勾选，勾选时不显示 Visibility；生成 `BLUE("#00f")` 加在最后一个常量之后（常量各占一行时另起一行），没有常量时放在 `;` 前；用处改成 `BLUE`（enum 里）或 `Color.BLUE` 并补 import | ✅ |

Linux 实测（Xvfb，enum 常量）：Circle 里 `return "#00f";` 对 `"#00f"` 按 Ctrl+Alt+C，名字 BLUE，勾 Move to another class 填 Color（`enum Color { RED("#f00"), GREEN("#0f0"); … Color(String hex) }`）后出现已勾选的 “Extract as enum constant”、Visibility 隐藏；Refactor 后 Color 变成 `GREEN("#0f0"),` 换行 `BLUE("#00f");`，Circle 变成 `return Color.BLUE;` 并导入 com.example.util.Color；当前类不是 enum、没勾 Move 时不出现该选项。

Linux 实测（Xvfb，Move to another class）：com.example.app.Circle 里 `return r * r * 3.14159;` 选 `3.14159` 按 Ctrl+Alt+C，名字 PI，勾 Move to another class，To class 填 Nums，Refactor 后 com.example.util.Nums 第一个成员前多了 `public static final double PI = 3.14159;`（后面空一行），Circle 里变成 `Nums.PI` 并加了 `import com.example.util.Nums;`。

Linux 实测（Xvfb）：Kotlin 文件里光标在 `"Hello, world"` 上按 Ctrl+Alt+C，建议 `HELLO_WORLD`，两处出现全部替换，`private const val HELLO_WORLD = "Hello, world"` 插在带 KDoc 的函数之前；选 `"Hello, world" + name` 时提示 “Can't introduce constant for non constant expression”；Ctrl+Z 一步恢复。

## 28. Surround With（2026-10-15）

| 功能 | 状态 |
|---|---|
| Kotlin / Java 文件里 Ctrl+Alt+T，或 Code 菜单、Find Action：AS 的 “Surround With” 弹窗，按 IntelliJ 的顺序和名字编号列出（1–9、0、A…），按编号直接套用，上下键 + 回车也可以 | ✅ |
| Kotlin 语句：if、if / else、run { }、try / finally、try / catch / finally、try / catch、while、do / while、for；Java 语句：if、if / else、while、do / while、for、try / catch、try / finally、try / catch / finally、synchronized、Runnable、{ } | ✅ |
| 包住选中的整行（没有选区时是光标所在行），里面缩进一级（按文件的缩进单位）；catch 照 IntelliJ 的默认：Kotlin `catch (e: Exception) { throw e }`，Java `catch (Exception e) { throw new RuntimeException(e); }` | ✅ |
| 选中一行中的一部分时，前面多出表达式项：Kotlin `!(expr)`、`"${expr}"`、`(expr)`，Java `(expr)`、`!(expr)`（其余见下面） | ✅ |
| 套用后光标停在模板要填的地方（`if (|)`、`for (|; ; )`）或选中占位内容（`true`、`Exception`、`item in items`）；一次 Ctrl+Z 撤销 | ✅ |
| 有多处要填的 for（Kotlin `for (item in items)` 的 item、items；Java `for (; ; )` 的三处）照 Live Template 逐个停留：Tab 到下一处，最后停在头部行末 | ✅ |
| Code › Surround with Live Template（Ctrl+Alt+J，Find Action 里也有）：列出含 `$SELECTION$` 的模板，编号选择；Surround With 弹窗里也排在 surrounder 之后。内置的是 IntelliJ Java.xml 的 C（Callable）、RL / WL（ReadWriteLock 读写锁）、I（for-each）；自定义模板含 `$SELECTION$` 的也列出来。选中内容按模板层级重新缩进，之后照 Live Template 逐个填变量；模板里的全限定类名照 toShortenFQNames 缩短并补 import（`Callable` → `import java.util.concurrent.Callable;`）。这类模板不按缩写展开、也不进补全列表 | ✅ |
| 把块内声明移到外面（MoveDeclarationsOutHelper）：块后还用到的局部变量把声明留在块前，块里改成赋值；Java 的 if / while / for / try-catch 和 Kotlin 的 if / run / try 按 IntelliJ 给默认值，Kotlin 最后一句的声明变成 `val x = try { … }` | ✅ |
| 其余表达式模板，照 IntelliJ 的顺序和名字：Kotlin `when (expr) {}`（Boolean 时列出 true / false 分支）、`if (expr) { ... }` / `... else { ... }`（Boolean）、`try { expr } catch {}` / `catch {} finally {}` / `finally {}` 和 `if () expr else` / `if () { expr } else {}`（值被用到时，不是单独一句）、放在运算数位置时整体加括号；Java `((Type)expr)`（光标停在类型处，二元 / 三元 / 赋值表达式加括号）、`!(expr instanceof Type)`、`if (expr) {...}` / `... else {...}`（整句是该表达式时）、`if (expr != null) {...}`（包住所在语句，光标停在语句末）。只有类型能确定时（字面量、比较、局部变量 / 参数声明的类型）才按类型过滤（`!(expr)` 和 if 只给 Boolean，instanceof / 判空不给基本类型），不确定时都列出；Kotlin 选中整行且是一个表达式时也列出表达式模板 | ✅ |
| try / catch 按调用推断 catch 的异常类型（照 JavaWithTryCatchSurrounder / TryCatchExceptionUtil）：Java 取所包代码调用的方法、构造函数的 `throws` 和 `throw new X(…)` 里的受检异常（没有受检的就取非受检的，都没有才是 `Exception`），已被内层 try 捕获的、lambda / 匿名类里的不算；Kotlin 取被调 Java 方法的 `throws` 和 Kotlin 函数的 `@Throws(X::class)`。每个异常一个 catch，子类排在父类前，选中第一个的类型，需要时补 import；被调方法按接收者找：无接收者 / `this`（本类及父类）、`super`、类名（`Thread.sleep`）、局部变量 / 参数 / 字段的声明类型，在项目和外部库（JDK 源码）里找；没有 JDK 源码时认得常见的 JDK 受检异常（IOException、InterruptedException 等）的包名和继承关系 | ✅ |
| Kotlin `when (expr) {}` 照 computeMissingCases 列出分支：enum（本文件、项目或外部库里的 Kotlin / Java enum）的每个常量 `Mode.ON -> TODO()`，sealed 类的子类 `is Shape.Circle -> TODO()` / object `Shape.Empty -> TODO()`（嵌套的带外层类名，子类在别的文件里也找），可空类型再加 `null -> TODO()`，光标停在第一个 TODO 前；类型来自参数 / 变量的声明或 `val a = Mode.ON` 这样的初始值 | ✅ |
| Java `((Type)expr)` 照 GuessManager.guessTypeToCast 的控制流部分猜类型并选中：包住它的 `if` / `while` / `?:` 条件、`&&` 左边里 `expr instanceof T`（`!`、`||` 的否定也算），else 分支里取否定条件，同一块里前面的 `if (!(expr instanceof T)) return;` 这类守卫；猜不出时类型处留空 | ✅ |
| catch 推断和 when 分支的接收者 / 表达式是方法调用结果时，按上面 Introduce Variable 的类型推断解析（`repo.load().read()` 的 throws、`when (shape())`） | ✅ |
| 强转按容器元素 / 子类猜类型（照 guessTypeToCast 的其余两步）：`list.get(i)` / `elementAt` / `firstElement` / `lastElement` 取容器声明的唯一类型参数（`List<Dog>` → `Dog`），没有时取文件里往同名变量放的东西的类型（`add(x)`、`add(i, x)`、`set(i, x)`、`contains(x)`、`addElement` 等，基本类型不算）；再加上表达式类型的所有子类（任意层，项目和外部库，超过 5 个就不加）。猜出多个时类型处弹出候选列表（模板字段的 lookup），上下键或点击换，回车确定，光标停在强转之后 | ✅（Linux 实测：`Animal a` 套 ((Type)expr) 列出 `Pet` / `Dog`，下键换成 `Dog` 回车；原始 `List pets` 放过 `new Car()` 和 `user.getAddress()`，`pets.get(0)` 列出 `Car` / `Address`） |

Linux 实测（Xvfb，强转）：`if (o instanceof String) {` 里 `System.out.println(o.length());` 选中 `o` 套 ((Type)expr)，变成 `((String) o).length()`，String 处于选中状态。

Linux 实测（Xvfb，when 分支）：`fun foo(s: Shape, m: Mode)` 里单独一行的 `s` 选中后套 when (expr) {}，得到 `is Shape.Circle -> TODO()` 和 `Shape.Empty -> TODO()`，光标在第一个 TODO 前；`m` 得到 `Mode.ON -> TODO()`、`Mode.OFF -> TODO()`。

Linux 实测（Xvfb，catch 推断；本机 JDK 的 src.zip 是断开的符号链接，用 JAVA_HOME 指向一个含 Thread / FileReader 源码的 src.zip）：`Thread.sleep(10);` 和 `java.io.FileReader r = new java.io.FileReader(name);` 两行套 try / catch，生成 `catch (InterruptedException e)` 和 `catch (FileNotFoundException e)` 两个 catch，文件头加了 `import java.io.FileNotFoundException;`，一次 Ctrl+Z 全部恢复。

Linux 实测（Xvfb，表达式模板）：Java `greet(name).trim();` 选中 `greet(name)`，弹窗依次是 (expr)、((Type)expr)、!(expr)、!(expr instanceof Type)、if (expr != null) {...} 和语句模板，选判空后变成 `if (greet(name) != null) {` 换行 `greet(name).trim();`，光标在分号后；Kotlin 选中整行 `x || y && x` 时列出 when / if (expr) 等再接语句模板，if / else 后光标在空的 then 块里；`val a = "aaa"` 选中 `"aaa"` 套 try { expr } catch {} 变成 `val a = try {` … `} catch (e: Exception) {` `throw e` `}`。

## 29. Live Templates（2026-10-15）

| 功能 | 状态 |
|---|---|
| Kotlin / Java 文件里输入缩写按 Tab 展开（补全弹窗开着时，缩写完整输入的也直接展开，照 IntelliJ 的 Tab）；模板照 IntelliJ 的 Kotlin.xml / Java.xml：Kotlin 的 main、maina、maino、sout、serr、soutv、iter、ifn、inn、void、fun0–2、interface、singleton、closure、anonymous / object、exfun、exval、exvar、psvm 系列；Java 的 sout、serr、souf、soutv、psvm、fori、itar、iter、ifn、inn、St、psf、prsf、psfi、psfs、thr、else-if | ✅ |
| 适用位置照 IntelliJ 的上下文：语句、表达式、类成员、Kotlin 顶层和 `object` 体、Java 的 if 块之后（else-if）；注释和字符串里不展开 | ✅ |
| 展开后按 IntelliJ 的变量顺序逐个停留：当前变量加框，Tab / Enter 到下一个、Shift+Tab 回上一个，最后停在 `$END$`；Escape 提前结束 | ✅ |
| 同一变量的多处（`fori` 的 `i`、`soutv` 里的 `escapeString(EXPR)`、`closure` 的参数）随输入同步修改 | ✅ |
| 展开时按当前行缩进和括号层级重新缩进（IntelliJ 的 toReformat） | ✅ |
| Settings › Editor › Live Templates：按 Kotlin / Java 列出全部缩写和说明（可搜索） | ✅ |
| 模板出现在代码补全列表里（2026-10-20，照 IntelliJ 的 `LiveTemplateCompletionContributor`）：缩写以已输入的词开头、当前位置适用的模板列出来，右侧是描述；和缩写完全一致的排第一，其余排在名字同样以这个词开头的符号之后；选中后直接展开并进入模板变量编辑。Linux 实测：`so` 列出 sout / soutv，`sout` 回车得到 `println()`，`soutv` 回车后变量同步编辑 | ✅ |
| 自定义模板（2026-10-20，照 IntelliJ 的 User 组）：Settings › Editor › Live Templates 里 User 组 + / − 新建、删除；选中后编辑 Abbreviation、Description、Template text（`$NAME$` 变量按出现顺序停留，同名的多处同步，`$END$` 是结束位置），每个变量的默认值，以及适用位置（Kotlin：Statement、Expression、Class、Top-level、Object declaration；Java：Statement、Expression、Declaration）；每个模板（含内置模板）前的勾选框可关闭它；Apply / OK 后存到设置目录的 `live-templates.json`，下次启动读回。自定义模板与内置模板同名时优先 | ✅ |
| 根据代码计算的变量（照 IntelliJ 的 template expression）：`className()` / `methodName()`（Kotlin 的 kotlinClassName / kotlinFunctionName）、`parameterInfo()`（Java soutp 的 `"a = " + a + ", b = " + b`）、Kotlin soutp 的 `a = [${a}], b = [${b}]`、`suggestIndexName()`（i、j、k…跳过已用的名字）、`variableOfType(…)` / `arrayVariable()` / `kotlinVariable()`（取最近的局部变量、参数、字段，按数组 / 集合 / List / Map / 数字分类）、`componentTypeOf` / `iterableComponentType` / `guessElementType`、`typeParameterOf`；类型来自声明，Kotlin 没写类型时按初始化表达式推（`listOf(…)` → List、`Foo()` → Foo）；找不到时用原来的默认值 | ✅ |
| 新增依赖这些变量的模板：Kotlin soutf、soutp；Java soutm、soutp、ritar、itli、itm、lst、mn、mx、geti；已有的 fori、itar、iter、ifn、inn 也改用计算值。全限定名照 toShortenFQNames 缩短并补 import（itm 的 `Map.Entry`） | ✅ |
| 需要类型推断的变量：变量的类型也从它初始化用的方法调用 / 字段的声明推出（Java `var names = user.getNames();`、Kotlin `val names = repo.names()`，Java 集合在 Kotlin 里写成 `List`）；`subtypes(typeOfVariable(V))` 取 V 的类型（IntelliJ 的第一个候选）、`componentTypeOf(expectedType())` 取所在声明的数组元素类型、`suggestVariableName()` 按类型起名（String → `s`、数组 → 复数、其余小写驼峰，重名加数字）、`rightSideType()` 取 `Iterator<E>`；新增 Java 的 inst、lazy、toar、itco | ✅（Linux 实测：`var names = user.getNames();` 后 `itco` 展开成 `for(Iterator<String> iterator = names.iterator(); …)`、`String s = iterator.next();` 并补 `import java.util.Iterator`；`String[] all = toar` 展开成 `names.toArray(new String[0])`） |
| `subtypes()` 的子类候选列表（照 SubtypesMacro）：inst / lazy 的 TYPE 停留时在下方列出类型本身和它的所有子类（任意层，项目和外部库，最多 50 个），上下键或点击换，几处副本跟着变，回车 / Tab 到下一个变量 | ✅（Linux 实测：`run(Animal a)` 里展开 inst，TYPE 处列出 `Animal` / `Pet` / `Dog`，按两次下键三处都变成 `Dog`。换类型后不会重算后面依赖它的变量名，IntelliJ 会重算） |
| 自定义模板的变量表达式（照 Edit Template Variables 的 Expression 列）：每个变量一行 Name / Expression / Default value，支持 `className()` / `kotlinClassName()`、`methodName()` / `kotlinFunctionName()`、`methodParameters()`、`functionParameters()`、`suggestIndexName()`、`variableOfType("Type")`（按 Object / Collection / Iterable / List / Map / 数字 / 数组分类）、`arrayVariable()`、`kotlinVariable()`、`componentTypeOf(V)` 等、`componentTypeOf(expectedType())`、`typeParameterOf(V, n)`、`typeOfVariable(V)` / `subtypes(typeOfVariable(V))`（带子类列表）、`suggestVariableName(T)`、`"文字"`，以及另一个变量名或 `escapeString(V)`（跟着它变，不单独停留）；表达式没算出值时用默认值，不认识的表达式在行尾标 Not supported；存进 `live-templates.json` 的 `expressions` | ✅（Linux 实测：自定义 `lgv` 文本 `System.out.println("$M$: $V$ = " + $VC$);$END$`，M = `methodName()`、V = `variableOfType("int")`、VC = `V`，在 `run` 里有 `int count` 时展开成 `System.out.println("run: count = " + count);`；设置页改表达式后 OK 写回 JSON） |
| 自定义模板的 Skip if defined（表达式算出值的变量不停留，存为 `skip`）和其余表达式函数：`date()` / `date("yyyy-MM-dd")`、`time()` / `time("HH:mm")`（Java 日期格式）、`user()`、`fileName()`、`fileNameWithoutExtension()`、`currentPackage()`、`lineNumber()`、`clipboard()`、`enum("a", "b")`（第一个是默认值，停留时弹出列表，上下键换）、`camelCase` / `capitalize` / `decapitalize` / `snakeCase` / `lowercaseAndDash` / `capitalizeAndUnderscore` / `spaceSeparated` / `lowercase` / `uppercase`（按展开时另一个变量的值换写法） | ✅（Linux 实测：`MainView.java` 里展开 `String $N$ = "$F$ $D$ $LV$";`，N = `snakeCase(F)`、F = `fileNameWithoutExtension()`、D = `date("yyyy-MM-dd")` 都勾 Skip if defined，LV = `enum("debug", "info", "warn")`，得到 `String main_view = "MainView 2026-10-28 debug";` 并直接停在 LV，列表下键换成 info。大小写转换只在展开时算一次，之后改原变量不跟着变，IntelliJ 会跟着变） |
| 模板分组和导入导出（2026-10-28，`domain::template_xml`）：自己的模板按组列出（默认组 `user` 在前），+ 菜单有 “1. Live Template”（加到选中的组）和 “2. Template Group…”（页面里输入组名，回车或 OK 建组，不会关掉设置窗口）；编辑区的 Group 下拉把模板移到别的组；选中组标题按 − 删除整组；Export… 把选中的组写成 IntelliJ / Android Studio 的模板文件（`<templateSet group>`，变量的表达式、默认值（加引号）、Skip if defined 对应 `alwaysStopAt="false"`、`KOTLIN_STATEMENT` / `JAVA_DECLARATION` 等上下文、`deactivated`），Import… 读这种文件（可多选，`templates/*.xml`），按文件里的组加入，`KOTLIN` / `JAVA_CODE` 勾上该语言全部位置，其他语言的上下文忽略。Linux 实测：建 `AndroidLog` 组、在里面加 `logd`，Export 写出的 XML 正确，`live-templates.json` 存了组名；Group 下拉移回 `user` 后两组的列表跟着变；Import 的文件选择框要桌面的 xdg-desktop-portal，Xvfb 环境里没有，页面上显示 “Cannot open the file chooser: …”，读文件的部分由单元测试覆盖（Android Studio AndroidLog 组样例） | ✅ |
| 其余文字函数和嵌套调用（2026-10-28，照 IntelliJ 的 ConcatMacro、SubstringBeforeMacro、RegExMacro 等）：`concat(…)`（拼接各部分）、`substringBefore(S, ".")`（第一个分隔符之前，S 以它开头或没有它时为空）、`regularExpression(S, "pattern", "replacement")`（全部替换，`$1` 引用分组）、`firstWord(S)`、`spacesToUnderscores` / `underscoresToSpaces` / `underscoresToCamelCase`、`qualifiedClassName()`、`expectedType()`、`lineCommentStart()` / `commentStart()` / `commentEnd()` / `blockCommentStart()` / `blockCommentEnd()`；参数可以是文字、变量名或另一个函数（`capitalize(fileNameWithoutExtension())`、`snakeCase(concat(T, "Name"))`），字符串按 Java 转义（`"\\."`）；设置页的变量表里这些不再标 Not supported。Linux 实测：`OrderView.java` 里自定义模板 `String $N$ = "$Q$ $T$";`，Q = `regularExpression(qualifiedClassName(), "\\.", "/")`、T = `concat(capitalize(fileNameWithoutExtension()), "Test")`、N = `snakeCase(concat(T, "Name"))`，展开成 `String order_view_test_name = "com/example/util/OrderView OrderViewTest";` | ✅ |
| 代码相关的表达式函数（2026-11-08，照 IntelliJ 的 CompleteMacro、MethodReturnTypeMacro、DescendantClassesEnumMacro 等）：`complete()` / `completeSmart()` / `classNameComplete()`（变量没有值，停到它时自动打开代码补全，选中后 Tab 到下一个变量）、`methodReturnType()`（所在方法的返回类型，Kotlin 取声明的类型，没写时没有值）、`descendantClassesEnum("Base")`（Base 的所有子类，任意层，来自项目索引，第一个是默认值，停留时弹出列表换；第三个参数为 `"false"` 时不列抽象类和接口（Kotlin sealed 也算抽象），2026-11-08 Linux 实测 Base 下 abstract Pet 不出现、其子类 Dog 出现；第二个参数在 IntelliJ 里只选全名 / 短名，这里插入时都缩短成短名）、`filePath()`（绝对路径）、`fileRelativePath()`（相对项目根目录）；设置页的变量表里这些不再标 Not supported。Linux 实测：自定义 Java 模板 `$D$ b = $V$; // $R$ $Q$$END$`，D = `descendantClassesEnum("Base")`、V = `complete()`、R = `methodReturnType()`、Q = `fileRelativePath()`，在 `String make(int count)` 里展开成 `Child b = ; // String app/src/main/java/t/Shop.java`，D 处列出 Child / Kid，下键换成 Kid，Tab 到 V 时补全弹窗打开，选 `count` 后 Tab 到结尾 | ✅ |
| 少用的表达式函数（2026-11-08，照 IntelliJ 对应的 *Macro）：`methodParameterTypes()`（所在方法的参数类型，写成 `[int, List<String>]`）、`suggestFirstVariableName("T")`（同 variableOfType，取第一个）、`iterableVariable()`（最近的数组 / 集合变量，Map 给 `m.keySet()`）、`annotated("a.B")`（项目里第一个带这个注解的声明，类是全限定名，方法 / 字段是名字，最多扫 50 个）、`anonymousSuper()`（期望类型，Kotlin `anonymous` 模板用它）；`castToLeftSideType()` 没有类型推断，总是空（itco 的 CAST 也改用它）。Linux 实测：Kotlin `val r: Runnable = anonymous` 按 Tab 展开成 `object : Runnable { }`，停在 Runnable。`groovyScript(…)`（没有 Groovy 运行时）不做 | 🟡 |

Linux 实测（Xvfb，自定义模板）：新建 `pv`，文本 `System.out.println("$NAME$ = " + $NAME$);$END$`，NAME 默认值 `value`；Java 方法体里输入 `pv` 按 Tab（补全弹窗开着）展开，输入 `sum` 两处同步，得到 `System.out.println("sum = " + sum);`；关掉 Java 的 `sout` 后按 Tab 不再展开；`live-templates.json` 内容正确。

Linux 实测（Xvfb）：Kotlin 函数体里输入 `iter` 按 Tab 得到 `for (i in iterable) {}`，`iterable` 加框；输入 `items`、Tab、输入 `n`、Tab 后光标进入循环体；`soutv` 展开后把 `expr` 改成 `n`，字符串里的副本同步变成 `n`。

## 30. Generate（2026-10-15）

| 功能 | 状态 |
|---|---|
| Kotlin / Java 类里 Alt+Insert（macOS ⌘N），或右键 Generate…、Find Action：AS 的 “Generate” 弹窗；Kotlin 列 equals() and hashCode()、toString()（`object` 只有 toString()；interface / enum / annotation 不可用），Java 列 Constructor、Getter、Setter、Getter and Setter、equals() and hashCode()、toString() | ✅ |
| 选字段对话框（IntelliJ 的标题，默认全选，Select All / Select None）；Java 的 equals / toString / 构造函数不含 static 字段，Getter / Setter 只列还没有的（final 字段无 setter），没有可选时提示 IntelliJ 的 “No fields without getter were found” 等 | ✅ |
| 生成代码照 IntelliJ 默认模板：Kotlin 的 singleExpr.vm（`"Person(name='$name', age=$age)"`，数组 `contentToString()`）、defaultEquals.vm / defaultHashcode.vm（`javaClass` 比较、`other as Person`、基本类型属性排前、数组 `contentEquals` / `contentHashCode`）；Java 的 DefaultConcatMember.vm、java.util.Objects 版 equals / hashCode（`Double.compare`、`Objects.deepEquals`、`Objects.hash`）、defaultGetter / defaultSetter（boolean 用 `is`）、构造函数 | ✅ |
| 插在光标所在成员之后（否则类体开头），空行隔开；没有类体的 Kotlin 类补上 `{ }`；Java 需要的 `java.util.Objects` / `Arrays` import 自动加上 | ✅ |
| 已有 toString() / equals() 时先问 IntelliJ 的 “… are already defined for class … Do you want to delete them and proceed?”，确认后替换 | ✅ |
| Kotlin 的 Secondary Constructor（类没有主构造函数时才列出）：选属性对话框 “Choose Properties to Initialize by Constructor”，候选是 `var` 和必须初始化的 `val`（没有初始值、getter、委托），生成 `constructor(name: String) { this.name = name }`，没有候选时直接生成 `constructor()`；对话框只预选 `val`（IntelliJ 的预选），Java 的 Constructor 只预选 final 字段 | ✅ |
| 父类（项目或外部库源码里，不算 `Any` / `Object`）覆盖了 equals / hashCode 时，生成的代码先调用父类的：Kotlin `if (!super.equals(other)) return false`、`var result = super.hashCode()`；Java `if (!super.equals(o)) return false;`、`Objects.hash(super.hashCode(), …)` | ✅ |
| 调用父类构造函数（Kotlin Secondary Constructor、Java Constructor）：父类（项目或外部库源码里的类，不是接口）有带参数的构造函数时，生成的构造函数先接父类构造函数的参数再接字段，Kotlin 写 `: super(name, *tags)`、Java 在赋值前写 `super(name);`（Java 字段参数插在末尾的 vararg 之前）；字段名和父类参数重名时参数改叫 `name1`；父类有多个构造函数时先弹 “Choose Super Class Constructor”（预选第一个），选几个就生成几个构造函数 | ✅ |
| toString 模板切换：Generate toString 对话框顶部有 Template 下拉框。Java 有 9 个模板（String concat、带 super.toString()、StringBuffer、StringBuilder、Apache commons-lang / lang3 ToStringBuilder、Guava Objects / MoreObjects.toStringHelper、StringJoiner），用到第三方库的模板只在索引里有对应类时列出；Kotlin 有 4 个（单模板 / 拼接，各带或不带 super 调用）。每种语言记住上次选的模板；带 super 的模板只在类有父类时调用 super.toString()。需要的 import 自动加上（Xvfb 验证：Circle.java 选 StringJoiner 生成 `new StringJoiner(", ", Circle.class.getSimpleName() + "[", "]")` 并导入 java.util.StringJoiner） | ✅ |
| Generate › Test…（测试源码里不列）：IntelliJ 的 Create Test 对话框。Testing library 可选 JUnit4 / JUnit5，默认用模块构建文件或 libs.versions.toml 里声明的（都没有时 JUnit4，之后记住上次选的），没声明时提示 “JUnit5 library not found in the module”；Class name（`CalcTest`）、Superclass、Destination package（类的包）；setUp/@Before、tearDown/@After；“Generate test methods for:” 列出非 private 的方法和签名。照 IntelliJ 的 JUnit 模板写到模块的 `src/test/kotlin`（Kotlin 且该目录存在时）或 `src/test/java`，注解 import 好，`import static org.junit.Assert.*` / `org.junit.jupiter.api.Assertions.*`；JUnit4 Java 的类和方法是 public、setUp / tearDown 带 `throws Exception`；同名测试类已存在时不让确定。建好后打开文件，光标在类声明上 | ✅ |
| Override / Implement Methods | 见第 36 节 |

Linux 实测（Xvfb，Test…）：Kotlin `class Calc`（`add`、`private hidden`、`div`，build.gradle.kts 声明 junit:junit）里 Alt+Insert 最后一项 Test…，对话框默认 JUnit4、CalcTest、com.example，方法列表只有 add 和 div；切到 JUnit5 时出现 “JUnit5 library not found in the module”；勾 setUp 和 add 后确定，生成 `src/test/kotlin/com/example/CalcTest.kt`（`@Before fun setUp()`、`@Test fun add()`、`import org.junit.Assert.*`）并打开，行号栏出现运行图标。

Linux 实测（Xvfb，Secondary Constructor / super）：`class Dog : Animal { val name: String; var age: Int = 0 }`（Animal 覆盖了 equals / hashCode）里 Alt+Insert 第一项是 Secondary Constructor，对话框列 name、age 全选，生成 `constructor(name: String, age: Int)`，前后空行正确；再生成 equals / hashCode 得到 `if (!super.equals(other)) return false` 和 `var result = super.hashCode()`；Java `class Cat extends Base`（Base 覆盖了两者）生成 `if (!super.equals(o)) return false;` 和 `Objects.hash(super.hashCode(), name, lives)`。

Linux 实测（Xvfb，2026-10-27）：`open class Pet(val name: String)` 另有 `constructor(name: String, age: Int)`，`class Dog : Pet { val breed: String; var good = true }` 里 Alt+Insert → Secondary Constructor，先弹 “Choose Super Class Constructor” 两项，都选后在属性对话框（预选 breed）确定，生成 `constructor(name: String, breed: String) : super(name)` 和 `constructor(name: String, age: Int, breed: String) : super(name, age)` 两个，各自 `this.breed = breed`。

Linux 实测（Xvfb）：Java 类 Alt+Insert → equals() and hashCode()，生成 Objects 版 equals / hashCode 并加上两个 import；toString() 生成后再生成一次，弹出 “Method 'String toString()' is already defined…”，确认后替换；Kotlin 类 `Point(val x: Int, val y: Int)` 生成与 IntelliJ 一致的 equals / hashCode。

## 阶段

- **M1 骨架**：玻璃窗口、标题栏、工具窗口布局、Log（分支树 + 提交图 + 详情）、Commit 面板基础提交、分支弹窗基础、Console。
- **M2 日常操作**：Diff 查看器、暂存区、Stash、Fetch/Pull/Push 对话框、分支全部动作、Reset/Tag、通知与快捷键、设置页。
- **M3 历史改写与冲突**：交互式 Rebase、Merge/Rebase/Cherry-pick 对话框、三方合并工具、Blame、文件历史、分支比较。
- **M4 进阶**：部分提交、多 changelist、Shelf、补丁、Clone、GPG。
- **M5 多仓库**：多根、Worktree、Submodule。
- **M6 托管平台**：GitHub/GitLab Pull Requests。
- **M7 代码索引**：多语言符号索引、跨语言桥接、LSP、Go to Declaration / Find Usages / Go to Symbol。
- **M8 搜索**：Find / Replace in Files、Search Everywhere、Find Action、Recent Files、File Structure、Go to Line。

## 31. Translations Editor（2026-10-16）

Android Studio 的 Translations Editor。代码：`src/domain/translations.rs`（解析 `<string>`、Android 转义、`values-fr` / `values-zh-rCN` / `values-b+sr+Latn` 对应的语言区域和 AS 的列名、改 / 加 / 删字符串和 `translatable`）、`src/usecase/translations.rs`（汇总成表、各项编辑）、`src/infra/res_files.rs`（res 目录读写）、`src/ui/translations_editor.rs`。

| 功能 | 状态 |
|---|---|
| 打开：values 目录下含 `<string>` 的 XML 顶部显示 AS 的横幅 “Edit translations for all locales in the translations editor.”，“Open editor” 打开、“Hide notification” 隐藏；Find Action “Open Translations Editor”（当前文件不在 values 目录时打开项目第一个模块的 `src/main/res`）；作为编辑区标签页 “Translations Editor”，打开前先保存所有编辑器 | ✅ |
| 表格：Key、Resource Folder（`app/src/main/res`）、Untranslatable 勾选框、Default Value，每个语言一列（列名 “Chinese (zh) in China (CN)”、“French (fr)”，按名称排序）；值按 Android 规则反转义显示（`\'` → `'`、`&amp;` → `&`），带标签的值原样显示；缺翻译的单元格淡红底，缺翻译的键红字，不可翻译的键不算缺；`values-night` 等非语言目录不计；表格可横向滚动 | ✅ |
| 编辑：点单元格选中，下方 Key / Default Value / Translation 显示内容，Translation 右侧注明语言；双击单元格直接编辑下方对应字段，回车或离开字段时写回 XML（转义 `'` `"` `&` `<`、开头的 `@` `?`，首尾空格加引号），清空某语言的翻译即删除该条；没有该语言目录时新建 `values-xx/strings.xml`；写入后打开的编辑器重新加载、重新索引；编辑器里保存 values 文件时表格跟着刷新 | ✅ |
| 工具栏：+ Add Key（Key、Default Value、Resource Folder 对话框，照 AS 校验 “Key cannot be empty”、“Key 'x' already exists”、非法字符）、− Remove Keys（选中的键，Ctrl / Shift 点击多选，确认后从所有语言删除）、Add Locale（语言下拉，新建 `values-xx/strings.xml` 并放入 `app_name`，不可翻译时放第一个可翻译的键，同 AS 不留空目录）、Show All Keys / Show Translatable Keys / Show Keys Needing Translations 过滤、Reload | ✅ |
| 多个 res 目录合并显示：项目里每个模块、每个源集（flavor 等）的 `res` 目录都进表，每个键和目录一行，Resource Folder 列注明 `lib/src/main/res`、`app/src/free/res`；语言列取所有目录的并集；编辑、Untranslatable、Remove Keys 都写到该行所在目录；Add Key 对话框的 Resource Folder 是下拉框（默认当前行的目录），Add Locale 写到打开编辑器时所在的目录 | ✅ |
| 前四列（Key、Resource Folder、Untranslatable、Default Value）固定，语言列用滚轮（Shift+滚轮或横向滚轮）左右滚动；“Show All Locales” 下拉按语言只显示一列（“Show French (fr)”）；键过滤加上 AS 的 “Show Keys Needing a Translation for French (fr)” 和 “Filter by Text”（键、默认值、译文里含该文本，不分大小写）；Delete 在语言列删除选中行的该语言译文，在前几列等同 Remove Keys | ✅ |
| `plurals` / `string-array`、Order a translation | ➖ AS 的 StringResourceRepository 只读 `ResourceType.STRING`，工具栏也没有 Order a translation |
| 右键菜单（2026-10-28）：右键单元格先选中它，菜单有 Go to Declaration（打开该语言目录里声明这条 `<string>` 的文件并跳到那一行；Key 列跳默认值，没有默认值时跳第一个有译文的语言；缺译文的单元格置灰）和 Copy（复制单元格的文字：键、默认值或译文）；表格有焦点时 `Ctrl+B` 同 Go to Declaration，`Ctrl+C` 同 Copy。Linux 实测：右键 French 列的 “Au revoir” 选 Go to Declaration 打开 `values-fr/strings.xml` 停在第 5 行；Key 列 `hello` 上按 Ctrl+B 跳到 `values/strings.xml` 第 4 行；缺译文的单元格菜单里 Go to Declaration 置灰；菜单 Copy 和 Ctrl+C 复制的 “Goodbye”、“Animaux” 能粘贴到提交信息框 | ✅ |
| 单元格内直接编辑（2026-10-28）：双击 Default Value 或语言列的单元格、或选中后按 Enter / F2，格子里出现输入框（光标在末尾）；Enter 或点别的单元格写回 XML（同下方字段的写法，清空译文即删除），Esc 放弃；Key 列双击仍跳到下方 Default Value 字段。Linux 实测：French 列空着的 `hello` 双击输入 “Bonjour” 回车，`values-fr/strings.xml` 加上这条、键不再标红；`bye` 的默认值 F2 改后按 Esc，文件不变；`app_name` 的默认值 Enter 后在框里点一下再接着输入，点别的行后写成 “Pets app!” | ✅ |
| Remove Keys 先查引用（Safe Delete，2026-10-28）：删除前在项目里查选中键的 `R.string.x`（代码）和 `@string/x`（XML）引用；没有引用时确认 “Delete string resource \"x\" from all locales?”；有引用时弹 “Usages Detected”（“The string resource \"hello\" has 2 usages that are not safe to delete.”，下面列出 `路径:行号`），可 Cancel 或 Delete Anyway。Linux 实测：`hello` 被 Kotlin 的 `R.string.hello` 和布局的 `@string/hello` 引用，弹出 Usages Detected 并列出两处，Cancel 后不删、Delete Anyway 后两种语言都删了；没被引用的 `bye` 直接确认删除 | ✅ |

Linux 实测（Xvfb，含 values、values-fr、values-zh-rCN、values-night 的示例项目）：打开 `values/strings.xml` 出现横幅，点 Open editor 打开表格，settings 的法语和 welcome 的中法两列标红；双击 settings 的法语格输入 `Parametres d'app` 回车，`values-fr/strings.xml` 写入 `Parametres d\'app`，该行恢复正常；Add Key 输入已存在的 `hello` 提示 “Key 'hello' already exists”，改为 `about` 后写入并选中；Show Keys Needing Translations 只剩 about、welcome；Remove Keys 确认后 about 从文件删除；Add Locale 选 German 新建 `values-de/strings.xml`，出现 “German (de)” 列，其余键变红；勾选 welcome 的 Untranslatable 写入 `translatable="false"`。

Linux 实测（Xvfb，多目录）：项目含 `app/src/main/res`（values、values-fr）、`app/src/free/res`（覆盖 app_name）、`lib/src/main/res`（values、values-de）；表格出现 French、German 两列，app_name 有 main 和 free 两行；在 lib_title 的法语格输入 `Bibliotheque` 新建了 `lib/src/main/res/values-fr/strings.xml`；Add Key 把 Resource Folder 选成 `app/src/free/res`，`promo` 写进 free 的 strings.xml；Ctrl 多选 free 的 app_name 和 promo 后 Remove Keys，只从 free 删除，main 的 app_name 保留。

Linux 实测（Xvfb，过滤与固定列）：9 个语言列时 Shift+滚轮向右滚，Key 到 Default Value 四列不动、语言列滚到 Italian / Japanese；Show Japanese (ja) 后只剩日语一列，选中 hello 的日语格按 Delete，`values-ja/strings.xml` 里的 hello 被删除；Filter by Text 输入 `bibli` 只剩 lib_title 一行。

## 32. Vector drawable 预览（2026-10-16）

Android Studio 打开 `res/drawable*/`、`mipmap*/` 下的 vector XML 时的预览。代码：`src/domain/vector_drawable.rs`（VectorDrawable → SVG），界面 `src/ui/file_editor/vector_preview.rs`，gutter 图标在 `src/ui/file_editor/previews.rs`。

| 功能 | 状态 |
|---|---|
| 编辑器右上角 Code / Split / Design 三个按钮（默认 Split）：Split 在 XML 右侧显示预览，Design 只显示预览（不显示 gutter），Code 只有 XML；预览按长边 256 px 缩放，下方注明 “24 × 24 dp”；编辑 XML 时即时重画；无法渲染时显示原因 | ✅ |
| 转换：`pathData`（与 SVG 路径语法相同）、`fillColor` / `strokeColor`（`#RGB` `#ARGB` `#RRGGBB` `#AARRGGBB`、`@color/…` 按项目资源解析、`@android:color/white` 等、`?attr/…` 按默认主题近黑色）、`fillAlpha` / `strokeAlpha`、`strokeWidth`、`strokeLineCap` / `strokeLineJoin` / `strokeMiterLimit`、`fillType="evenOdd"`；`<group>` 的 pivot / rotation / scale / translate（Android 的变换顺序）、`<clip-path>`；`<aapt:attr>` 里的线性 / 径向 / sweep 渐变（`<item>` 或 start / center / endColor；sweep 以 `centerX/Y` 为中心从 3 点钟方向顺时针，2026-11-10 起和第 39 节 shape 共用细扇形拼成的 `<pattern>`，以前只用首色）；`<vector>` 的 `android:tint`、`android:alpha` | ✅ |
| gutter 预览：布局 XML 的 `@drawable/ic_star`、代码里的 `R.drawable.ic_star` 指向 vector 时，行号旁画出缩略图（以前只有位图） | ✅ |
| trimPathStart / End / Offset（按路径实际长度画成虚线）；animated-vector 画初始帧；预览缩放：放大、缩小、1:1、适应窗口（shape / selector / layer-list 见第 39 节）。Xvfb 实测：环形 trimPathEnd 0.75、勾号 trimPathEnd 0.6、rotate 45° 都对，缩放到 1600% / 100% 正常 | ✅ |
| 主题属性按 manifest 里 application 的主题解析（沿 parent 和点号前缀找，`?attr/` 指向另一个 `?attr/` 也跟着走；parent 是库里的主题时接着在库 AAR 的 `res/values/values.xml` 里找，库里的 `@color/…` 也解析，见第 39 节；框架主题读不到时按 AS 默认画近黑色）；Toggle Transparency Chessboard 透明棋盘格背景（同 IntelliJ 图片查看器，5 px 白 / 浅灰格，默认关）。Xvfb 实测：`?attr/colorSecondary` → `?attr/colorPrimary` → `@color/brand` 画成粉色，`?android:attr/colorAccent` 画成绿色，棋盘格开关正常 | ✅ |

Linux 实测（Xvfb）：打开 `drawable/ic_star.xml`（填充 `@color/accent` 的五角星，里面一个按 pivot 缩放 0.4 的白色圆），右侧显示橙色星和白色圆，注明 “24 × 24 dp”；把圆的 `#FFFFFF` 改成 `#D50000`，预览立即变红；点 Design 只显示预览、gutter 色块和改动标记不再显示；打开 `layout/main.xml`，`android:src="@drawable/ic_star"` 那一行的 gutter 出现星形图标。

## 33. Reformat Code（2026-10-16）

IntelliJ 的 Code › Reformat Code（Ctrl+Alt+L，macOS ⌘⌥L），Kotlin / Java。代码：`src/domain/reformat.rs`，编辑器入口 `FileEditor::reformat_code`；Find Action 里也有（AS 的编辑器右键菜单没有它）。

| 功能 | 状态 |
|---|---|
| 范围：有选区时只格式化选中的行，否则整个文件；一次可撤销的编辑，光标留在原来的代码上；提示 IntelliJ 的 “Formatted N lines” / “No lines changed: content is already properly formatted” | ✅ |
| 缩进：按所在括号重新缩进（单位取文件已有的缩进，2 空格文件保持 2 空格，否则 4 空格，Tab 文件用 Tab）；Kotlin 官方风格的参数、链式调用、`=` 后表达式、`?:`、`when` 分支的 `->` 续一级，`&&` / `\|\|` 续两级，同一语句里并列的续行对齐，嵌套续行再深一级；属性的 `get()` / `set()` 在属性下一级；类头 `:` 后的父类列表续一级而类体按类缩进；Java 续行 8、`case` 体在标签下一级、方法声明多行参数与第一个参数对齐（IntelliJ 的 ALIGN_MULTILINE_PARAMETERS），方法体按声明行缩进 | ✅ |
| 空格：`,` 后加空格；`if` / `for` / `while` / `when` / `catch` / `switch` 后加空格；`{` 前加空格（`){`、`else{`、`foo{`，数组初始化 `]{` 除外），`}else` / `}catch`；赋值、`==` / `!=` / `===`、`&&` / `\|\|` 两侧单个空格；比较 `<` `>` `<=` `>=` 两侧加空格（只在两边是数字或小写名字时，避免误伤泛型 `List<Int>`）；Kotlin 冒号 `name: Type`、`fun f(): Int`，父类 / 构造函数委托 / `object :` / 类型参数上界 `<E : Any>` 冒号前加空格；多个空格合成一个，行尾空格去掉 | ✅ |
| 空行最多保留 2 行（IntelliJ 默认 KEEP_BLANK_LINES_IN_CODE = 2）；字符串、字符、注释、Kotlin 原始字符串 / Java 文本块、`${…}` 模板内容原样保留；块注释的 ` * ` 行跟着注释对齐 | ✅ |
| XML 文件（`src/domain/xml_reformat.rs`）：按 AS 预置的 Android XML 风格（AOSP `AndroidXmlPredefinedCodeStyle` / `AndroidXmlPolicy`）：4 空格缩进和续行、空标签 `<View />`；属性重排（`xmlns:android`、其他 xmlns、`android:id`、`android:name`、`name`、`style`、无前缀属性、`android:` 按 `AttributeComparator` 的 layout_width / layout_height / layout_* / 其余、最后 `app:` `tools:` 等按名字）；layout / manifest / 其他资源每个属性一行，有多个属性且没有 xmlns 时第一个属性也换行；values 属性留在标签行；layout 每个子标签前空一行，manifest 根标签后和同名标签组之间空一行，values 的 style 前后空一行；文字、注释、CDATA 原样保留，最多保留 2 个空行；非 Android XML 只重新缩进、属性保持原顺序和换行。编辑器 Ctrl+Alt+L 格式化整个文件（XML 不按选中行），项目视图的 Reformat Code 也处理 XML；标签不配对时不改 | ✅ |
| Code › Reformat File…（Ctrl+Alt+Shift+L，IntelliJ 的 `LayoutCodeDialog`）：标题 “Reformat File: 文件名”；Scope 选 Only changes uncommitted to VCS（只格式化 gutter 里的改动块，文件没改动时灰掉）/ Selected text（没有选区时灰掉，提示 “No text selected in editor”）/ Whole file，有选区时默认选中文字，上次选了 VCS 改动且有改动时默认它；Options 有 Optimize imports（Kotlin / Java 才显示）和 Code cleanup（删掉未用的 import），按钮 Run；这次的选择记住，之后不开对话框的 Ctrl+Alt+L 也照着优化 import（同 IntelliJ 的 LastRunReformatCodeOptionsProvider）；提示 “Formatted N lines, removed N imports”。Xvfb 实测：Kotlin 文件只新加的一行被格式化、两个未用 import 被删；勾过 Optimize imports 后 Ctrl+Alt+L 也删 import | ✅ |
| 括号内空格去掉（`foo( a )` → `foo(a)`，IntelliJ 默认 SPACE_WITHIN_PARENTHESES / BRACKETS 关）；Kotlin 字符串模板 `${…}` 里的表达式按代码加空格（`${foo( a,b )}` → `${foo(a, b)}`）；`.editorconfig`（`src/domain/editorconfig.rs`，从文件所在目录往上到项目根或 `root = true` 的文件，近的覆盖远的；section glob 支持 `*` `**` `?` `{a,b}` `[abc]`）的 `indent_style` / `indent_size` / `tab_width` 优先于文件自己的缩进，Kotlin / Java / XML 都用，编辑器和项目视图的 Reformat Code 都按它。Xvfb 实测：`[*.{kt,kts}] indent_size = 2` 下 Kotlin 文件按 2 空格缩进，`fun a( x:Int )` 变 `fun a(x: Int)`，`"${foo( x,1 )}"` 变 `"${foo(x, 1)}"`；Signal 60 个 Kotlin 文件回归和改之前一样（702 行差异，都是原有的 2 空格续行） | ✅ |
| Gradle Groovy 脚本（`build.gradle`、`settings.gradle`）的 Reformat Code（2026-10-27）：编辑器里 Ctrl+Alt+L、Reformat File 对话框（没有 Optimize imports 选项）和 Project 窗口对文件 / 目录都可用；按 IntelliJ 的 Groovy 默认风格：缩进同 Java（按括号，单位取文件的或 `.editorconfig` 的），括号里的续行 8；`key: value`（map、命名参数 `fileTree(dir: 'libs')`、`type: Delete`）冒号后一个空格、前面不留；`a ? b : c` 冒号两边空格；`=`、比较、`,`、`{` 前等空格同 Kotlin / Java；`"${…}"` 模板里按代码处理；不带括号的多行命令参数（`proguardFiles a,` 换行 `'b'`）续一级（8）；单引号字符串原样。代码：`domain::reformat::reformat_groovy`（与 Java / Kotlin 共用一套，按 `Flavor` 区分）、`usecase::clean_up_files` | ✅ |
| Settings › Editor › Code Style（2026-10-27）：General 的 “Detect and use existing file indents for editing”（默认开）；Java / Kotlin / Groovy / XML 各自的 Tabs and Indents：Use tab character、Indent、Continuation indent（默认 Java 4/8、Kotlin 4/4、Groovy 4/8、XML 4/4）；可搜索；存进 settings.conf。Reformat Code（编辑器、Reformat File、Project 窗口）的缩进单位：`.editorconfig` 优先，其次开着检测时取文件已有的（文件看不出时用设置的），关掉检测或 XML 时用设置的；续行按设置的续行与缩进之比换算。Xvfb 实测：Kotlin 设成缩进 2、续行 8 并关掉检测，没有缩进的 `val a =` 换行 `1` 格式化成 2 空格缩进、续行 10 列。代码：`domain::code_style`、`domain::reformat::IndentStyle` | ✅ |
| 行尾是 `+` `-` `*` `/` `%` 的下一行按续行缩进（2026-10-27；Kotlin 续一级、Java 8），之后并列的行对齐（`"a" +` / `"b" +` / `"c"`）；`i++`、`--`、`->`、`import a.*` 不算。nowinandroid 310 个 Kotlin 文件对照：与原文不同的行从 268 降到 209，运算符后的行全部与原文一致 | ✅ |
| Kotlin 右边界 120 换行（2026-10-27，按 IntelliJ 源码 `KotlinOfficialStyleGuide`：CALL_PARAMETERS_WRAP / METHOD_PARAMETERS_WRAP 为 chop down if long，`(` 后和 `)` 前换行，不加尾逗号；METHOD_CALL_CHAIN_WRAP 为 wrap if long）：一行超过 120 列时，最外层的、最后一项超出边界的实参 / 形参列表逐项一行（缩进一级），拆出的行仍超长就继续拆里层；声明的参数没超出但返回类型超出时拆参数；都不行时在边界内最后一个链式调用 `.call(` 前换行（续一级）；长字符串、`if (` 等条件不拆；Java / Groovy 按 IntelliJ 默认不换行。nowinandroid 310 个文件：53 行超长里拆了 4 行，结果与 IntelliJ 一致；再格式化一遍不变 | ✅ |
| 注解的使用处目标 `@get:Rule`、`@field:JvmField`、`@file:JvmName` 冒号两边不加空格；声明的类型参数 `fun <reified T>`、`class <T>` 的 `<` 不当比较符加空格（2026-10-27，nowinandroid 回归时发现的旧问题） | ✅ |
| Kotlin 超长行在 `=` 后换行（2026-10-27，ASSIGNMENT_WRAP、WRAP_EXPRESSION_BODY_FUNCTIONS 为 wrap if long）：列表和链式调用都拆不了时，表达式体函数和属性的值移到下一行（缩进一级），只在移过去能放下时才换（单个长字符串不动）。nowinandroid 里 `override fun getSearchContentsCount(): Flow<Int> = combine(…) { … }` 换成两行，其余不变，再格式化一遍不变 | ✅ |
| Kotlin 父类列表超长时换行（2026-10-28，EXTENDS_LIST_WRAP 为 wrap if long）：`class` / `interface` / `object` 头部超过右边界、而构造参数没有超出时，`:` 后的父类按顺序尽量排在同一行，放不下的那个换到下一行（缩进一级），后面的接着排；类体的 `{` 跟在最后一个父类后面，类体缩进不受影响；再格式化一遍不变。Java 按 IntelliJ 默认（Do not wrap）不换。nowinandroid 241 个 main 源文件的格式化结果不变。Linux 实测：`class ExtremelyLongPetRepositoryImplementation(val name: String) : PetRepository(), Comparable<Pet>, java.io.Serializable, Runnable {` 按 Ctrl+Alt+L 后在 `java.io.Serializable` 前换行 | ✅ |
| Rearrange code（2026-10-27，`domain::rearrange`）：Reformat File 对话框里 Java 文件多一个 “Rearrange code” 选项，和其他选项一样记住，之后 Ctrl+Alt+L 也照做；按 IntelliJ `JavaRearranger` 的默认规则排每个类（含嵌套类）的成员：static final 字段、static 字段（各按 public / protected / 包内 / private）、static 初始化块、final 字段、其他字段、初始化块、构造函数、static 方法、方法、嵌套 enum、interface、static 类、类；同一规则内保持原顺序；setter 紧跟它的 getter（GETTERS_AND_SETTERS 分组）；字段初始化用到后面的字段时放到那个字段之后；注释和注解跟着成员走；enum 常量留在最前；interface 的字段按 public static final 算。IntelliJ 的 Kotlin 插件没有 rearranger，Kotlin 文件不显示这个选项。提示 “Formatted N lines, rearranged code”；编辑器右键菜单和 Find Action 里另有单独的 Rearrange Code（只重排不格式化，非 Java 文件灰掉）。实测：gson 87 个源文件里重排了 41 个，再排一遍不变，非空行一行不少，重排后 javac 编译通过；Xvfb 里方法 / 字段 / 构造函数打乱的类按顺序排好 | ✅ |
| Code Style 的 Spaces 补充（2026-10-28）：Java 的 Before keywords：'else' / 'while' / 'catch' / 'finally'（默认都开，关掉后 `} else` → `}else`）；Kotlin 的 Other：Before colon, after declaration name（默认关）、After colon, before declaration type（默认开）、Before colon in new type definition / After colon in new type definition（默认开，`class A : B`、`<T : Any>`）；和其他 Spaces 选项一样按语言存进 settings.conf（旧的 14 位设置照样读，新选项取默认值）、可搜索。nowinandroid、gson 的格式化结果不变。Linux 实测：设置里打开 Before colon, after declaration name 后，Ctrl+Alt+L 把 `class Box(val name: String) : Any()` 和 `fun size(): Int` 变成 `val name : String`、`fun size() : Int` | ✅ |
| Spaces 的 Around operators: Additive / Multiplicative（2026-11-05，默认开，照 IntelliJ）：Reformat Code 把二元的 `a+b*2-(a%b)/-1` 写成 `a + b * 2 - (a % b) / -1`；正负号（`-1`、`return -x`、`if (n > 0) -1`、`(int) -d`）、`++` / `--`、`+=`、`->`、`1e-5`、`<*>`、`*args` 不动；关掉时去掉空格，但不会让 `a - -b` 连成 `--`。Java / Kotlin 页各有两个勾选框（Gradle 脚本不处理）。Linux 实测：Calc.java 里 `int sum = a+b*2-(a%b)/-1;` Ctrl+Alt+L 后是 `a + b * 2 - (a % b) / -1`；设置里取消 Additive 后再格式化是 `a+b * 2-(a % b) / -1`，存为 `code_style_java_spaces` 的第 23、24 位 | ✅ |
| Spaces 的 Before left brace 和 In ternary operator（2026-11-08，Java，默认都开，照 IntelliJ）：Before left brace 有 Class、Method、'if'、'else'、'for'、'while'、'do'、'switch'、'try'、'catch'、'finally'、'synchronized' 12 项，关掉的项 Reformat Code 去掉 `{` 前的空格（`class A{`、`void f(){`）；In ternary operator 有 Before / After '?'、Before / After ':'，`c?1:2` 写成 `c ? 1 : 2`，关掉时去掉对应空格（`case 1:`、标签、`for (x : xs)` 的冒号不当三元）。存为 `code_style_java_spaces` 的第 25–40 位，旧设置照样读。Signal 60 个 Java 文件的格式化结果不变。Linux 实测：Tern.java 里 `class Tern{ int f(boolean c){ if(c){ return c?1:2;` 按 Ctrl+Alt+L 后是 `class Tern {`、`int f(boolean c) {`、`if (c) {`、`return c ? 1 : 2;` | ✅ |
| Spaces 的箭头（2026-11-08，默认都开，照 IntelliJ）：Java 的 Around operators › Lambda arrow（`() -> go()`，switch 规则的 `->` 也按它）；Kotlin 的 Around operators › Around arrow in function types（`(Int) -> Int`）、Around arrow in 'when' clause（`1 -> a()`）和 Other › Before lambda arrow（`{ x -> x }`、`{ (a, b) -> a }`，箭头后总有空格，行尾的箭头后不加）；多余的空格并成一个；各语言页一个勾选框，可搜索，存进 settings.conf（`Spaces` 现在 44 位，旧的照样读）。Signal 最大的 60 个 .kt 格式化结果与改动前完全相同，30 个最大的 .java 里只多改了一处 `r->new …` → `r -> new …`。Linux 实测：`(Int)->Int`、`{ x->g(x) }`、`0->0`、`else  ->   ys[0]` 用 Ctrl+Alt+L 后都是一个空格；取消 Around arrow in 'when' clause 后再格式化成 `0->0`、`else->ys[0]`，其余不变 | ✅ |
| Kotlin Spaces 页剩下的三项（2026-11-08，照 IntelliJ 的 KotlinCodeStyleSettings）：Other › In simple one line methods（默认开）：同一行里开合的 lambda 和函数体花括号内加空格（`{it * 2}` → `{ it * 2 }`、`fun f() {return n}` → `{ return n }`，多行 lambda 的 `{x ->` → `{ x ->`），关掉后去掉；类体和 if / when / else / try 等的块总是 `{ x }`，空的 `{}` 和字符串模板 `${x}` 不动。Around operators › Unary operator（默认关）：前缀 `!`、正负号、`++` / `--` 和操作数之间的空格去掉（`! done` → `!done`，`i ++` → `i++`），开了加上；`!in`、`!is`、`!!`、`!=` 不算，`- -x` 不会粘成 `--x`。Around operators › Range operator（默认关）：`0 .. 9` → `0..9`、`1 ..< n` → `1..<n`，开了两边加空格。Signal 语料改动行数不变。Linux 实测：Ctrl+Alt+L 把 `xs.map {it * 2}`、`0 .. 9`、`! true` 改成 `xs.map { it * 2 }`、`0..9`、`!true`，设置里关掉 In simple one line methods、开 Unary / Range 后得到相反结果 | ✅ |
| Java Spaces 页的 Within 和 Unary operator（2026-11-08，照 IntelliJ 的 SPACE_WITHIN_* / SPACE_AROUND_UNARY_OPERATOR，默认都关）：Within 有 Brackets、Array initializer braces、Empty array initializer braces、Grouping / Method declaration / Empty method declaration / Method call / Empty method call / 'if' / 'for' / 'while' / 'switch' / 'try' / 'catch' / 'synchronized' / Type cast / Annotation parentheses 17 项，打开的项 Reformat Code 在同一行开合的括号内加空格（`if ( a > 0 )`、`f( x )`、`foo( )`、`( String ) o`、`b[ i ]`、`@Ann( x = 1 )`、`new int[] { 1 }`），关掉的去掉；lambda 参数 `(x) ->` 不动，括号后紧跟注释时空格保留。Array initializer braces 关掉时保持原样（不去掉 `{ 1 }` 的空格，Signal 等项目常这样写）。Unary operator 关：`! a`、`- i`、`~ a`、`++ a`、`a ++`、`(int) - a` 去掉空格，开则加上；续行开头的 `+ b` 不动。Linux 实测：设置页搜 Grouping 能找到这组，勾 'if' parentheses 后 Reformat 把 `if (a > 0)` 变成 `if ( a > 0 )`、`- a` 变成 `-a`；Signal 400 个 Java 文件回归改动行数不变 | ✅ |
| Java Within 剩下的五项（2026-11-09，照 IntelliJ 的 SPACE_WITHIN_BRACES、JavaCodeStyleSettings 的 SPACES_WITHIN_ANGLE_BRACKETS / SPACE_WITHIN_RECORD_HEADER / SPACE_WITHIN_DECONSTRUCTION_LIST / SPACES_INSIDE_BLOCK_BRACES_WHEN_BODY_IS_PRESENT，默认都关）：Code braces 开时同一行开合的代码块（方法体、if / lambda 等的块）写成 `{ return; }`、空的 `{ }`；Spaces inside block braces when body is present 只给非空的加；两项都关时保持原样（和数组初始化花括号一样，不去掉已有空格）；record 的类体不算代码块。Angle brackets：类型参数 `List< String >`，关时去掉（也修好了原来留下的 `List<byte[] >`），开时加上，菱形 `<>` 不变，`a < b && c > d` 不当类型参数。Record header：`record P( int x )`；Deconstruction list：`o instanceof P( int x, int y )`、`case P(…)`。Linux 实测：设置页搜 Deconstruction 能找到，勾 Code braces 后 Reformat 把 `void f() {return;}` 变成 `{ return; }`、`List< String >` 变成 `List<String>`；Signal 400 个 Java 文件回归改动行数 15766 → 15764 | ✅ |
| Code Style 的 Imports 设置（2026-11-09，照 IntelliJ 的 CLASS_COUNT_TO_USE_IMPORT_ON_DEMAND / NAMES_COUNT_TO_USE_IMPORT_ON_DEMAND / PACKAGES_TO_USE_IMPORT_ON_DEMAND 和 Kotlin 的 NAME_COUNT_TO_USE_STAR_IMPORT(_FOR_MEMBERS) / PACKAGES_TO_USE_STAR_IMPORTS）：Java 页 Class count to use import with '*'（默认 5）、Names count to use static import with '*'（默认 3）、Packages to use import with '*'（默认 `java.awt.*; javax.swing.*`）；Kotlin 页 Top-level symbols（5）、Java statics and enum members（3）、包列表（默认 `java.util.*; kotlinx.android.synthetic.**; io.ktor.**`，`.**` 含子包）。Optimize Imports（Ctrl+Alt+O、Reformat File 里的 Optimize imports、Project 窗口对目录、保存时自动）把同一个包里达到数量的 import（静态 import / Kotlin 里大写类名下的成员按成员数）合成一个 `*`，列表里的包总是合；有别名或行尾注释的 import 不合。提示改成 “Removed 9 imports, added 3 imports”。设置存为 `code_style_java_imports=5,3,java.awt.*;javax.swing.*`，可搜索。不检查合并后两个 `*` 包里同名类的冲突（IntelliJ 会补一条单独 import）。Linux 实测：5 个 `java.util` 和 3 个 `static java.lang.Math` 的 import 按 Ctrl+Alt+O 变成 `java.util.*` 和 `static java.lang.Math.*`；把类数改成 9 后再按，`java.util` 的五条保留、提示 “Removed 3 imports, added 1 import” | ✅ |
| Code Style 的 Wrapping and Braces（2026-11-09，照 IntelliJ 的 CALL_PARAMETERS_WRAP / METHOD_PARAMETERS_WRAP / METHOD_CALL_CHAIN_WRAP / EXTENDS_LIST_WRAP / ASSIGNMENT_WRAP）：Java、Kotlin 页各有下拉框 Method call arguments、Method declaration parameters、Chained method calls、Extends / implements list（只 Kotlin）、Assignment statement（Kotlin 叫 Assignment and expression body），可选 Do not wrap / Wrap if long / Chop down if long；默认照 IntelliJ：Java 全是 Do not wrap，Kotlin 是 chop / chop / wrap / wrap / wrap（原来的行为）。Java 打开后：第一个参数留在 `(` 后，其余续行缩进（声明的形参对齐到第一个后面），`)` 跟在最后一个后面；Wrap if long 每行尽量多放；Kotlin 的 Wrap if long 在 `(` 后换行、`)` 单独一行、中间每行尽量多放。链式调用照 IntelliJ（Wrap first call 默认关）不在链里第一个调用前换行，这也修好了 Kotlin 原来把 `System.currentTimeMillis()`、`Log.w(…)`、返回类型 `AccountData.Mode` 拆在点前的问题（Signal 200 个最大的 .kt 文件与原文不同的行 24019 → 23752）。设置存为 `code_style_java_wrapping=2,1,0,0,0`，可搜索；Groovy 不换。Signal 400 个 Java 文件把选项全打开时再格式化一遍不变。Linux 实测：Java 实参选 Chop down if long、形参选 Wrap if long 后，Ctrl+Alt+L 把 128 列的方法头和 130 列的调用换成对齐的两行和每行一个实参，再按一次提示没有改动 | ✅ |
| Keep when reformatting › Line breaks（2026-11-09，IntelliJ 的 KEEP_LINE_BREAKS，默认开）：Java / Kotlin 页 Wrapping and Braces 下各一个勾选框。关掉后 Reformat Code 把续行并回上一行：括号里的实参 / 形参（`f(int a,` + `int b)` → `f(int a, int b)`）、行尾是二元运算符或 `=` 的表达式（`a +` + `b` → `a + b`）、以 `.` / `?.` / `?:` / `&&` / `||` 开头的行（`s.append(a)` + `.append(b)` → 一行）。只在合并后整段放得进右边界时才合（放不下的保持原样，不会把长调用合成一行再拆得更乱；IntelliJ 是合并后再按 Wrapping 选项换行）。注释、空行、字符串、`{ }` 代码块、以 `;` `{` `}` `->` 结尾的行不合；Kotlin 带尾逗号的列表保持逐行；选中一部分时只合选区里的行。设置存为 `code_style_java_wrapping` 的第 6 位（旧的 5 位设置照样读，取默认开）。Signal 400 个 Java 和 200 个最大的 .kt 文件关掉后格式化，再格式化一遍不变，没有把两条语句合到一行。值移到下一行仍超长时不换，保持现状：nowinandroid 对照时和 IntelliJ 一致，里面的实参列表照 Method call arguments 拆。Linux 实测：取消勾选后，`int f(int a,` / `int b)`、`int x = a +` / `b;`、`Math.max(x,` / `a)` 按 Ctrl+Alt+L 都并成一行 | ✅ |
| Wrapping and Braces 的大括号位置和关键字换行（2026-11-09，照 IntelliJ 的 CLASS_BRACE_STYLE / METHOD_BRACE_STYLE / BRACE_STYLE 和 ELSE_ON_NEW_LINE / WHILE_ON_NEW_LINE / CATCH_ON_NEW_LINE / FINALLY_ON_NEW_LINE，默认 End of line、都不换行）：Java 页 'else' / 'while' / 'catch' / 'finally' on new line 和 Braces placement 的类声明 / 方法声明 / 其他（if、for、while、do、try、catch、finally、switch、synchronized）三项 Next line 勾选框；Kotlin 页 'else' / 'catch' / 'finally' on new line。Reformat Code 照选项把 `} else {` 拆成两行或把单独一行的 `else` 并回 `}` 后（`when` 的 `else ->` 不算；`while` 只认 do-while），把 `{` 移到下一行或把单独一行的 `{` 并回声明或语句后（照 IntelliJ 默认会把 Allman 风格的 `{` 并回去）；lambda、数组初始化、匿名类、初始化块的 `{` 不动，有注释的行不动。设置存为 `code_style_<lang>_wrapping` 的第 7–13 位，旧设置照样读。Signal 400 个 Java 文件结果不变（改动行数 15764），200 个 .kt 文件也不变。Linux 实测：勾 'else' on new line 和 In method declaration: Next line 后，Ctrl+Alt+L 把 `int f(int a) {` 的 `{` 移到下一行、`} else {` 拆成 `}` 和 `else {` | ✅ |
| Force braces 和 Kotlin 的 Put left brace on new line（2026-11-09，照 IntelliJ 的 IF_BRACE_FORCE / FOR_BRACE_FORCE / WHILE_BRACE_FORCE 和 Kotlin 的 BRACE_STYLE，默认 Do not force、不换行）：Java 页 Force braces: 'if' ('else') / 'for' / 'while' 三个下拉框，可选 Do not force / When multiline / Always。Always 把 `if (a > 0) return 1;` 拆成带 `{ }` 的三行，When multiline 和 Always 给条件在一行、语句体在下一行的 if / else / for / while 加上 `{ }`；do-while 的 `} while (…);`、已有 `{` 的、语句体是块或关键字语句的、注释行不动。Kotlin 页 Put left brace on new line 勾选框：类 / 接口 / object / fun / constructor / init 声明和 if / for / while / when / try 等的 `{` 移到下一行（关掉时并回去），表达式体 `= …` 和 lambda 不动。设置存为 `code_style_java_wrapping` 第 14–16 位，Kotlin 用第 13 位，旧设置照样读。Signal 400 个 Java、200 个 .kt 文件默认结果不变，三项设成 Always / 勾上后再格式化一遍不变。Linux 实测：设置页搜 Force braces 能找到，'if' 设成 Always、'for' / 'while' 设成 When multiline 后，Ctrl+Alt+L 把单行 if 和下一行写语句体的 for / while 都加上花括号；下拉框改成 Do not force 后保存到 settings.conf | ✅ |
| 不带花括号的 if / else / for / while / do 语句体缩进（2026-11-09，照 IntelliJ）：`if (x)`、`else`、`else if (…)`、`for (…)`、`while (…)`、`do` 单独一行时，下一行的语句体比它多缩进一级（原来 Reformat Code 会把这种语句体的缩进去掉），嵌套的每层加一级，语句体里的续行跟着缩进，中间的注释行也缩进；下一行是 `{` 的不算，`} while (…)` 是 do-while 的结尾不算。Kotlin 的 `return if (…)`、`val x = if (…)` 表达式分支也缩进。条件跨多行（`if (a &&` / `b)`）时语句体还不缩进。Signal 400 个 Java 文件改动行数 15764 → 15762，200 个 .kt 文件 23752 → 23750，多出的都是和原文一致的缩进。Linux 实测：Ctrl+Alt+L 把写歪的 `if` / `else` / `for` 语句体都缩进成一级 | ✅ |
| Java 的 Binary expressions 和 Ternary operation（2026-11-09，照 IntelliJ 的 BINARY_OPERATION_WRAP / BINARY_OPERATION_SIGN_ON_NEXT_LINE / TERNARY_OPERATION_WRAP / TERNARY_OPERATION_SIGNS_ON_NEXT_LINE，默认 Do not wrap、符号留在行尾）：Java 页 Wrapping and Braces 下 Binary expressions、Ternary operation 两个下拉框（Do not wrap / Wrap if long / Chop down if long）和 Operation sign on next line、'?' and ':' signs on next line 两个勾选框。超过右边界的行在最外层表达式的运算符处换行（括号层数最少的那层，先 `? :`，再 `||`、`&&`、`+ -`、`* / %`），Chop down 每个运算符都换，Wrap if long 只在放不下时换；续行缩进一个 Continuation indent，符号放行尾或下一行开头。没打开的那种运算符不算（只开 Binary 时三元表达式的分支照样在 `+` 处换）。同时修好了已换行的 Java 表达式的缩进：`if (a &&` 下面的 `b &&`、`c)` 原来一行比一行多缩进，现在对齐；行尾的 `?` / `:` 和行首的 `+ ` 等也认作续行。另外修好设置页改 Method call arguments 等下拉框时会把 Keep line breaks、大括号和 Force braces 重置成默认的问题。设置存为 `code_style_java_wrapping` 第 17–20 位。Signal 400 个 Java 文件默认改动行数 15762 → 15746（缩进修正，和原文一致），200 个 .kt 文件不变；两种选项全开时再格式化一遍不变。Linux 实测：Binary expressions 选 Chop down if long 后 Ctrl+Alt+L 把 127 列的加法拆成每个运算数一行；设置页搜 Binary expressions 能找到，勾 Operation sign on next line、改 Method call arguments 后保存，Force braces 等其他选项保留 | ✅ |
| Java 的 Class / Method / Field annotations（2026-11-09，照 IntelliJ 的 CLASS_ANNOTATION_WRAP / METHOD_ANNOTATION_WRAP / FIELD_ANNOTATION_WRAP）：Java 页三个下拉框，可选 Do not wrap / Wrap if long / Chop down if long / Wrap always。Wrap always 把类、方法、字段声明前同一行的注解（`@Override public void f()`、`@Inject @Named("b") Bar bar;`）每个放一行，Chop down if long 只在该行超过右边界时这样拆，Wrap if long 在放不下的地方换行。只认类体里（和文件顶层的类）的声明：参数、局部变量、枚举常量、多行方法头里的续行、`@interface` 和带注释的行不动。默认是 Do not wrap（IntelliJ 默认 Wrap always，会把 Signal 里 82 处 `@Test public void`、`@NonNull private final` 拆开，我们保持原样，需要时在设置里打开）。设置存为 `code_style_java_wrapping` 第 21–23 位。同一批还补上了条件跨多行时不带花括号的语句体缩进（`if (a &&` / `b)` 下一行的语句体比 `if` 多一级）。Signal 400 个 Java、200 个 .kt 文件默认结果不变；三项都设成 Wrap always 时只多出拆开的注解，再格式化一遍不变。Linux 实测：Method annotations 设成 Wrap always 后 Ctrl+Alt+L 把 `@Override public String toString()` 拆成两行、字段 `@Deprecated int count;` 不动，两行条件下的 `return 0;` 缩进一级；设置页搜 Method annotations 能找到，Field annotations 改成 Wrap always 后保存 | ✅ |
| Java 的 Enum constants（2026-11-09，照 IntelliJ 的 ENUM_CONSTANTS_WRAP，默认 Do not wrap）：Java 页 Enum constants 下拉框，可选 Do not wrap / Wrap if long / Chop down if long / Wrap always。枚举体开头写在一行里的常量（`NONE(0), INCOMING(1), OUTGOING(2);`）Wrap always 时每个一行，Chop down if long 只在超过右边界时这样拆，Wrap if long 在放不下的地方换行；括号里的逗号和字符串不算，带类体的常量（`A {`）、带注释的行、和 `enum E { A, B }` 写在同一行的不动，第一个 `;` 之后的成员不算。设置存为 `code_style_java_wrapping` 第 24 位。Signal 400 个 Java、200 个 .kt 文件默认结果不变；设成 Wrap always 时只多出拆开的常量（16 行），再格式化一遍不变。Linux 实测：设置页搜 Enum constants 能找到，改成 Wrap always 后保存，Ctrl+Alt+L 把 `NONE(0), INCOMING(1), OUTGOING(2);` 拆成三行 | ✅ |
| Kotlin 的 Elvis expressions（2026-11-09，照 IntelliJ Kotlin 的 ELVIS_WRAP，默认 Wrap if long）：Kotlin 页 Wrapping and Braces 下 Elvis expressions 下拉框，可选 Do not wrap / Wrap if long / Chop down if long。超过右边界的行在括号外的 ` ?: ` 处换行，`?:` 放到下一行行首、多缩进一级；Chop down if long 每个 `?:` 一行，Wrap if long 只在放不下时换；字符串模板 `${a ?: b}` 里的不动。赋值语句的值能单独一行时照旧在 `=` 后换，但会拆实参列表时改成在 `?:` 处换（`val code = state.code` + `?: throw IllegalStateException("…")`） | ✅ 已做（#270；Linux Xvfb 实测默认和 Chop down if long、设置保存；Signal Kotlin 语料改动行数 23750 → 23686） |
| Java 的 Local variable annotations 和 Array initializer（2026-11-09，照 IntelliJ 的 VARIABLE_ANNOTATION_WRAP / ARRAY_INITIALIZER_WRAP，默认 Do not wrap）：Java 页 Local variable annotations 下拉框（Do not wrap / Wrap if long / Chop down if long / Wrap always），把方法体里局部变量前同一行的注解（`@SuppressWarnings("unchecked") List<String> l = …;`）拆到单独的行；Array initializer 下拉框（Do not wrap / Wrap if long / Chop down if long），超过右边界的 `new String[]{A, B, …}`、`String[] a = {…}` 第一个元素留在 `{` 后、其余续行缩进，`}` 跟在最后一个后面。数组初始化里换行的元素现在按续行缩进（同 IntelliJ），原来按代码块缩进 | ✅ 已做（#272；Linux Xvfb 实测；Signal Java 语料改动行数 15746 → 15768，多的是手写成缩进一级的数组，见任务 sec33-reformat-rest-15） |
| Java 的 Throws list 和注解里的数组（2026-11-09，照 IntelliJ 的 THROWS_LIST_WRAP，默认 Do not wrap；注解数组照 ANNOTATION_ARRAY_INITIALIZER 走 Array initializer）：Java 页 Throws list 下拉框（Do not wrap / Wrap if long / Chop down if long），超过右边界的 `void f() throws A, B, C;` 第一个类型留在 `throws` 后，其余续行缩进；`@SuppressWarnings({…})`、`@Config(sdk = {…})` 跟着 Array initializer 拆。手写成多行的 `throws A,` / `implements A,` 现在按续行缩进，方法体、类体仍按声明缩进 | ✅ 已做（#273；Linux Xvfb 实测；Signal 语料改动行数不变） |
| Java 的 Throws keyword 和 Annotation parameters（2026-11-09，照 IntelliJ 的 THROWS_KEYWORD_WRAP / ANNOTATION_PARAMETER_WRAP，默认都是 Do not wrap）：Java 页两个下拉框；Throws keyword 打开时，放不下的方法头在 `throws` 前断行，`throws …` 续行缩进；Annotation parameters 打开时 `@A(x = 1, y = 2)` 太长就拆参数，续行缩进。注解的括号不再跟着实参（Method call arguments）的设置拆。缩进单位（2 / 4 空格）改成先看 `{` 后一行多缩进了几格，对齐到奇数列的参数不再让 2 空格的文件被当成 4 空格 | ✅ 已做（#274；Linux Xvfb 实测；Signal 语料 Java 改动行数 15768 → 5140，主要是缩进单位判对了，Kotlin 24934 → 24702） |
| Java 的 Parameter annotations（2026-11-09，照 IntelliJ 的 PARAMETER_ANNOTATION_WRAP，默认 Do not wrap）：Java 页 Parameter annotations 下拉框，可选 Do not wrap / Wrap if long / Chop down if long / Wrap always；方法、构造函数的参数里每个注解后断行（`@NonNull String a` → `@NonNull` / `String a`），断开的部分对齐到第一个参数下；调用里的实参、别处的注解不动。没有修饰符的包内构造函数 `A(…)` 还认不出来。缩进单位判断再改：只要 `{` 后的缩进 2 和 4 不一样多就按多数定 | ✅ 已做（#275；Linux Xvfb 实测；Signal 语料 Java 改动行数 5140 → 5107，Kotlin 不变） |
| Kotlin 的 Class / Method / Field / Local variable annotations（2026-11-09，照 IntelliJ 的 CLASS_ANNOTATION_WRAP / METHOD_ANNOTATION_WRAP / FIELD_ANNOTATION_WRAP / VARIABLE_ANNOTATION_WRAP）：Kotlin 页四个下拉框，可选 Do not wrap / Wrap if long / Chop down if long / Wrap always。类和 `object`、`fun` 和 `constructor`、属性（代码块里的是局部变量）前同一行的注解按设置拆到单独的行，`@get:Rule` 这样带使用处目标的注解算一个；构造参数、`@OptIn(…) go()` 这样的语句、`@file:` 不动。默认 Do not wrap，和 Java 一样保持原样 | ✅ 已做（#276；Linux Xvfb 实测；Signal 语料 Kotlin 默认不变，Wrap always 时只拆 1 处局部变量，三种模式第二遍都是 0 行） |
| Java 的 Keep when reformatting 其余五项（2026-11-09，照 IntelliJ 的 KEEP_SIMPLE_BLOCKS_IN_ONE_LINE / KEEP_SIMPLE_METHODS_IN_ONE_LINE / KEEP_SIMPLE_LAMBDAS_IN_ONE_LINE / KEEP_SIMPLE_CLASSES_IN_ONE_LINE / KEEP_CONTROL_STATEMENT_IN_ONE_LINE）：Java 页 Line breaks 下面五个勾选框 Simple blocks / Simple methods / Simple lambdas / Simple classes in one line、Control statement in one line。取消勾选后，写在一行里的方法体 `void f() { g(); }`、`() -> { go(); }`、`if (a) { b(); } else { c(); }`、`class B {}` 拆成多行，每条语句一行，空的 `{}` 也拆成 `{` / `}`；控制语句 `if (a) return;`、`for (…) go(i);`、`else x();` 的语句体放到下一行。数组初始化 `{1, 2}`、`switch` 不动。默认全部勾选，保持文件原样（IntelliJ 默认只保留控制语句，前四项不勾） | ✅ 已做（#277；Linux Xvfb 实测；Signal 语料默认不变，五项都关时多改 638 行、第二遍 0 行） |
| Java 的 'if()' statement › Special 'else if' treatment 和 'for()' statement 的换行、Align when multiline（2026-11-09，照 IntelliJ 的 SPECIAL_ELSE_IF_TREATMENT（默认开）、FOR_STATEMENT_WRAP（默认 Do not wrap）、ALIGN_MULTILINE_FOR（默认开））：Special 'else if' treatment 开着时，单独一行的 `else`（`} else`）和下一行的 `if (…)` 合成 `} else if (…)`；关掉后 `else if` 拆开，`if` 放到下一行并多缩进一级，后面的分支跟着阶梯缩进。'for()' statement 下拉框（Do not wrap / Wrap if long / Chop down if long）：超过右边界的 `for (a; b; c)` 在 `;` 后换行；Align when multiline 开着时各部分对齐到第一部分下面（手写成多行的 for 头也这样对齐），关掉用续行缩进。同一批修了 Java 里 `step + step`、`to - 1` 这样的变量名后面的 `+` / `-` 被当成正负号（Kotlin 的 `step`、`to` 等关键字规则只用于 Kotlin） | ✅ 已做（#278；Linux Xvfb 实测；Signal 语料默认不变，强制打开时第二遍 0 行） |
| Java 的 'try-with-resources' 和 'for()' 的括号换行（2026-11-09，照 IntelliJ 的 RESOURCE_LIST_WRAP（默认 Do not wrap）、ALIGN_MULTILINE_RESOURCES（默认开）、RESOURCE_LIST_LPAREN_ON_NEXT_LINE / RPAREN_ON_NEXT_LINE 和 FOR_STATEMENT_LPAREN_ON_NEXT_LINE / RPAREN_ON_NEXT_LINE（默认关））：Java 页 'try-with-resources' 下拉框，超过右边界的 `try (A a = …; B b = …)` 在 `;` 后换行，Align when multiline 开着时对齐到第一个资源下；'for()' 和 'try-with-resources' 各有 New line after '(' 和 Place ')' on new line 勾选框，跨行的头部第一部分移到 `(` 下一行（续行缩进），`)` 单独起一行和语句对齐；写在一行里的头部不动 | ✅ 已做（#279；Linux Xvfb 实测；Signal 语料默认不变，强制打开时第二遍 0 行） |
| Java 的 'assert' statement、方法调用 / 声明的括号换行和 Kotlin 的 Parameter annotations（2026-11-09，照 IntelliJ 的 ASSERT_STATEMENT_WRAP / ASSERT_STATEMENT_COLON_ON_NEXT_LINE、CALL_PARAMETERS_LPAREN_ON_NEXT_LINE / RPAREN_ON_NEXT_LINE、METHOD_PARAMETERS_LPAREN_ON_NEXT_LINE / RPAREN_ON_NEXT_LINE 和 Kotlin 的 PARAMETER_ANNOTATION_WRAP，默认都是关 / Do not wrap）：Java 页 'assert' statement 下拉框，超过右边界的 `assert a : "msg";` 在 `:` 后断行（勾 Place ':' on new line 时在 `:` 前），消息续行缩进。Method declaration parameters / Method call arguments 各有 New line after '(' 和 Place ')' on new line 勾选框：参数跨行时（调用要两个以上实参，声明只有一个参数时看括号是否跨行）第一个参数移到 `(` 下一行，`)` 单独起一行，和 IntelliJ 一样带 lambda 的调用也算跨行；写在一行里的不动。Kotlin 页加了 Parameter annotations 下拉框：每个注解后断行，后面参数的注解另起一行，Wrap always 时写在一行里的 `fun f(@A x: Int)`、`class A(@Inject val a: A)` 按官方风格拆成 `(` / 每个参数 / `)`。同一批修了以 `.5f` 这样的数字开头的续行被当成链式调用多缩进 | ✅ 已做（#280；Linux Xvfb 实测；Signal 语料默认不变，强制打开时第二遍 0 行） |
| Kotlin 的方法调用 / 声明括号换行和 Java 的 Parenthesized expression（2026-11-09，照 IntelliJ 的 Kotlin CALL_PARAMETERS_LPAREN_ON_NEXT_LINE / RPAREN_ON_NEXT_LINE、METHOD_PARAMETERS_LPAREN_ON_NEXT_LINE / RPAREN_ON_NEXT_LINE（Kotlin 官方风格默认都开）和 Java 的 PARENTHESES_EXPRESSION_LPAREN_WRAP / RPAREN_WRAP（默认关））：Kotlin 页 Function declaration parameters / Function call arguments 各有 New line after '(' 和 Place ')' on new line 勾选框。开着时，实参跨行（lambda、`object` 里的换行不算）的调用第一个实参移到 `(` 下一行、`)` 单独起一行，太长被拆开的列表也这样；声明保留原来的换行。关掉后声明里 `(` 后和 `)` 前的换行去掉，拆开的列表第一项留在 `(` 后、`)` 跟在最后一项后。Java 页加 Parenthesized expression 的两个勾选框，跨行的 `(a +` / `b)` 拆成 `(` / … / `)`，`if (…)` 这样的条件括号不算 | ✅ 已做（#281；Linux 单元测试；Signal 语料默认不变（Kotlin 默认开也是 0 行变化），强制开关后第二遍 0 行） |
| Java 的 Align when multiline（参数、实参）和 Record components（2026-11-09，照 IntelliJ 的 ALIGN_MULTILINE_PARAMETERS（默认开）、ALIGN_MULTILINE_PARAMETERS_IN_CALLS（默认关）、RECORD_COMPONENTS_WRAP（默认 Do not wrap）、ALIGN_MULTILINE_RECORDS（默认开）、NEW_LINE_AFTER_LPAREN_IN_RECORD_HEADER / RPAREN_ON_NEW_LINE_IN_RECORD_HEADER（默认关））：Java 页 Method declaration parameters / Method call arguments 的 Align when multiline 勾选框，关掉参数对齐后续行用续行缩进，打开实参对齐后跨行的调用实参对齐到第一个实参下（太长被拆开时也一样）；Record components 下拉框和 Align when multiline、New line after '('、Place ')' on new line 勾选框，`record R(…)` 不再跟着方法参数的设置拆 | ✅ 已做（#282；Linux 单元测试；Signal 语料默认不变，强制打开时第二遍 0 行） |
| Java 的 Binary expressions › Align when multiline（2026-11-09，照 IntelliJ 的 ALIGN_MULTILINE_BINARY_OPERATION，默认关）：Java 页勾选框，打开后跨行的 `&&`、`||`、`+` 等表达式的后续操作数对齐到第一个操作数下（`=` 后、`return` 后或未闭合的 `(` 后），运算符放在行首时也一样；三元表达式的 `?` / `:` 行不变 | ✅ 已做（#283；Linux 单元测试；Signal 语料默认不变，强制打开时第二遍 0 行） |
| Java 的 Ternary operation / Throws list / Extends list › Align when multiline（2026-11-09，照 IntelliJ 的 ALIGN_MULTILINE_TERNARY_OPERATION / ALIGN_MULTILINE_THROWS_LIST / ALIGN_MULTILINE_EXTENDS_LIST，默认都关）：Java 页三个勾选框。三元表达式的 `? a` / `: b` 行对齐到条件下；`throws A,` / `implements C,` 后面的类型对齐到关键字后的第一个类型下，类体和方法体的缩进不受影响 | ✅ 已做（#284；Linux 单元测试；Signal 语料默认不变，强制打开时第二遍 0 行） |
| Java 的 Assignment statement / Chained method calls / Array initializer › Align when multiline（2026-11-09，照 IntelliJ 的 ALIGN_MULTILINE_ASSIGNMENT / ALIGN_MULTILINE_CHAINED_METHODS / ALIGN_MULTILINE_ARRAY_INITIALIZER_EXPRESSION，默认都关）：Java 页三个勾选框。连续赋值 `a =` 下一行的 `b = c` 对齐到 `a`；链式调用续行的 `.call()` 对齐到上一行限定符后第一个调用的点（`this.builder.append(a)` 对齐到 `.append`，`new A.B()` 整个是限定符）；数组初始化器 `{1, 2,` 的后续元素对齐到第一个元素下 | ✅ 已做（#285；Linux 单元测试；Signal 语料默认不变，强制打开时第二遍 0 行） |
| Kotlin 的 'when' statements › Align 'when' branches in columns 和 Line break after multiline 'when' entry（2026-11-09，照 IntelliJ 的 ALIGN_IN_COLUMNS_CASE_BRANCH，默认关；LINE_BREAK_AFTER_MULTILINE_WHEN_ENTRY，默认开）：Kotlin 页两个勾选框。对齐时同一个 `when` 里各分支的 `->` 补空格对齐到最靠右的那个；换行开着时跨多行的分支和下一个分支之间空一行（中间隔着注释不加） | ✅ 已做（#286；Linux 单元测试；Signal Kotlin 语料只多了多行分支后的空行，和 AS 默认一样；强制打开对齐时第二遍 0 行） |
| Java 的 Deconstruction list（2026-11-09，照 IntelliJ 的 DECONSTRUCTION_LIST_WRAP（我们默认 Do not wrap）、ALIGN_MULTILINE_DECONSTRUCTION_LIST_COMPONENTS（默认开）、NEW_LINE_AFTER_LPAREN_IN_DECONSTRUCTION_PATTERN / RPAREN_ON_NEW_LINE_IN_DECONSTRUCTION_PATTERN（默认开））：Java 页一个 Wrap 下拉框和三个勾选框，管 `o instanceof Point(int x, int y)`、`case Point(…)` 和嵌套的记录模式。之前这些括号按方法调用的选项排；`case Point(` 也不再被当成方法声明 | ✅ 已做（#287；Linux 单元测试；Signal 语料里没有记录模式，默认输出不变） |
| Kotlin 的 Use continuation indent（2026-11-09，照 IntelliJ 的 CONTINUATION_INDENT_IN_PARAMETER_LISTS / IN_ARGUMENT_LISTS / FOR_EXPRESSION_BODIES / FOR_CHAINED_CALLS / IN_SUPERTYPE_LISTS / IN_IF_CONDITIONS / IN_ELVIS，官方风格全关）：Kotlin 页七个勾选框（函数声明参数、函数调用实参、表达式体、链式调用、父类型列表、`if()` 条件、Elvis）。关着时用普通缩进，开着时用 Tabs and Indents 里的续行缩进；以前 Kotlin 一律用续行缩进，续行缩进不等于缩进时和 AS 不一样。顺带：切开长行后的复排最多再跑两遍，续行缩进设成 8 时不再出现第二遍还变的行 | ✅ 已做（#288；Linux 单元测试；Signal 语料默认不变，续行 8 加七项全开时第二遍 0 行） |
| Keep when reformatting › Comment at first column、Java 的 'switch' statement › Indent 'case' branches、Kotlin 的 Use continuation indent in context parameters（2026-11-09，照 IntelliJ 的 KEEP_FIRST_COLUMN_COMMENT（默认开）、INDENT_CASE_FROM_SWITCH（默认开）、CONTINUATION_INDENT_IN_CONTEXT_PARAMETER_LISTS（默认关））：从第 0 列开始的注释（Java 的 `//`、`/* */` 及其后续行，Kotlin 的 `//`，比如 Ctrl+/ 注掉的代码）格式化时留在第 0 列；关掉 Indent 'case' branches 时 `case` 标签和 `switch` 对齐 | ✅ 已做（#289；Linux 单元测试；Signal 语料只是第 0 列的注释不再被缩进，Java 少改 4 行、Kotlin 少改 41 行；两项都关时第二遍 0 行） |
| Chained method calls › Wrap first call（Java、Kotlin）和 Java 的 Group declarations › Align fields / variables / assignments in columns（2026-11-10，照 IntelliJ 的 WRAP_FIRST_METHOD_IN_CALL_CHAIN、ALIGN_GROUP_FIELD_DECLARATIONS、ALIGN_CONSECUTIVE_VARIABLE_DECLARATIONS、ALIGN_CONSECUTIVE_ASSIGNMENTS，都默认关）：打开 Wrap first call 后链式调用的第一个调用后面还有调用时也可以在它前面换行；Group declarations 把类体里连续的单行字段的类型、名字、`=` 对齐成列（中间的注释行不断开，有修饰符和没有修饰符的不放一组），方法体里连续的单行局部变量把名字和 `=` 对齐，连续的赋值语句把 `=` 对齐，空行或别的语句断开一组 | ✅ 已做（#290；Linux 单元测试；Signal 语料默认 0 行变化，全打开时第二遍 0 行；字段上一行单独写的注解会断开一组，IntelliJ 会接着对齐） |
| Java 的 Keep when reformatting › Multiple expressions in one line 和 Modifier list › Wrap after modifier list（2026-11-10，照 IntelliJ 的 KEEP_MULTIPLE_EXPRESSIONS_IN_ONE_LINE、MODIFIER_LIST_WRAP，都默认关）：前者关着时代码块里一行写的几条语句（`a(); b();`）拆成一行一条；后者打开时类成员（和顶层类）开头的修饰符和注解单独占一行，类型 / 名字从下一行同样的缩进开始，构造函数的参数照旧对齐到第一个参数下面 | ✅ 已做（#291；Linux 单元测试；Signal 语料默认 0 行变化（没有一行多条语句的写法），两项都打开时第二遍 0 行；`case` 标签那一行和同一行 `{ … }` 里的多条语句不拆，带参数的注解单独一行时后面的构造函数不当声明对齐） |
| Java 的 Group declarations › Align simple methods in columns、Assignment statement › Assignment sign on next line、'switch' statement › Indent 'break' from 'case'（2026-11-10，照 IntelliJ 的 ALIGN_SUBSEQUENT_SIMPLE_METHODS（默认关）、PLACE_ASSIGNMENT_SIGN_ON_NEXT_LINE（默认关）、INDENT_BREAK_FROM_CASE（默认开））：连续的单行方法（`int a() { return 1; }`，中间隔空行也算，注释断开）把方法体的 `{` 对齐成列（要开着 Simple methods in one line）；赋值换行时 `=` 放到下一行开头；关掉 Indent 'break' from 'case' 时 case 体里的 `break` 和 `case` 标签对齐 | ✅ 已做（#292；Linux 单元测试；Signal 语料默认 0 行变化，三项全开（再加 Assignment Wrap if long）时第二遍 0 行） |
| Java 的 Array initializer › New line after '{' / Place '}' on new line 和 Field / Parameter annotations › Do not wrap after single annotation（2026-11-10，照 IntelliJ 的 ARRAY_INITIALIZER_LBRACE_ON_NEXT_LINE / RBRACE_ON_NEXT_LINE、DO_NOT_WRAP_AFTER_SINGLE_ANNOTATION / _IN_PARAMETER，都默认关）：跨行的数组初始化 `{` 后面、`}` 前面换行；字段或参数只有一个注解时不按注解换行选项换行 | ✅ 已做（#293；Linux 单元测试；Signal 语料默认 0 行变化，全打开（注解都设成 Wrap always）时第二遍 0 行） |
| Java 的 Chained method calls › Builder methods（2026-11-10，照 IntelliJ 的 BUILDER_METHODS 和 ChainMethodCallsBlockBuilder，默认空）：设置页填逗号分隔的方法名，链式调用里这些方法总是换行（续行缩进），链的第一个调用照 Wrap first call 规则；只处理一行最外层的链，实参里的链不拆；settings.conf 另存 `code_style_java_builders=a,b`。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Chained method calls › Keep builder methods indents（2026-11-10，照 IntelliJ 的 KEEP_BUILDER_METHODS_INDENTS，默认关）：连续以 `.` 开头的链式调用行里，按原文缩进保留相对 Builder methods 调用中最浅那行多出来的部分（没有 Builder 方法的链不变），缩进用 Tab 时不做。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Braces placement › Do not indent top level class members 和 Chained method calls › Wrap trailing semicolon after call chain（2026-11-10，照 IntelliJ 的 DO_NOT_INDENT_TOP_LEVEL_CLASS_MEMBERS、WRAP_SEMICOLON_AFTER_CALL_CHAIN，都默认关）：前者顶层类体里的成员不缩进（嵌套类照常）；后者已换行、调用不少于三个（不算 Builder methods）的链式调用，在调用语句、字段和局部变量初始化的末尾把 `;` 放到单独一行，声明的 `;` 和链的续行对齐，调用语句的和语句对齐；`return`、赋值、`for` 里的不动（照 IntelliJ 的 JavaFormatterSpaceTest 和 JavaSpacePropertyProcessor）。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Multi-catch types 和它的 Align when multiline（2026-11-10，照 IntelliJ 的 MULTI_CATCH_TYPES_WRAP（默认 Wrap if long）、ALIGN_TYPES_IN_MULTI_CATCH（默认开））：`catch (A | B | C e)` 超过右边界时在 `|` 后面换行（Chop down if long 每个类型一行），续行对齐到第一个类型，关掉对齐用续行缩进（照 IntelliJ JavaFormatterAlignmentTest）。Linux 单测 + Signal 语料验证（语料里没有超长的 multi-catch，默认和打开 Chop 都是 0 行变化，第二遍 0 行） | ✅ |
| Java 的 Braces placement › In lambda declaration: Next line（2026-11-10，照 IntelliJ 的 LAMBDA_BRACE_STYLE，默认 End of line）：lambda 体的 `{` 放到下一行，和 `->` 所在行同缩进，关着时已在下一行的 `{` 保持原样（IntelliJ 只在关掉 Keep line breaks 时移回）（照 IntelliJ JavaFormatterBracesTest 的 testLambdaBraceStyle）；switch 规则 `case X -> {` 不算 lambda。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Text blocks 和 'case' statement on new line（2026-11-10，照 IntelliJ 的 TextBlockBlock / ALIGN_MULTILINE_TEXT_BLOCKS 和 CASE_STATEMENT_ON_NEW_LINE）：文本块的各行去掉公共缩进后放到开头 `"""` 所在行缩进加续行缩进处，Align when multiline（默认关）打开时对齐到开头的 `"""`；只有 `"""` 的结尾行放在这个缩进，空白行变成缩进本身（照 IntelliJ 的 testTextBlock 和 test_alignMultilineTextBlock），扫描时认出文本块里的 `\"""` 转义。'case' statement on new line（默认开）：`case 1: f();` 在标签后换行，`case 1: {`、注释和 `case 1 -> f();` 不动。Linux 单测 + Signal 语料验证（默认多出的 98 行全是 case 后的语句换行，照 IntelliJ 默认；关掉时和原来一样，第二遍 0 行） | ✅ |
| Java 的 Switch expressions 和 Extends keyword（2026-11-10，照 IntelliJ 的 SWITCH_EXPRESSIONS_WRAP（默认 Wrap if long）和 EXTENDS_KEYWORD_WRAP（默认 Do not wrap））：`case A, B, C ->` / `case A, B:` 的标签列表超过右边距时在逗号后换行，后面的标签对齐到第一个下面（IntelliJ 总是对齐），Chop down if long 一行一个（照 IntelliJ JavaFormatterWrapTest 的 testCaseLabelElementListEnum / Numbers），记录模式括号里的逗号和带泛型的模式不算；类声明头超长时在 `extends` / `implements` / `permits` 前换行、续行缩进，Wrap if long 在头部放得下的最后一个关键字前断，Chop down if long 每个关键字前都断，类型参数里的 `extends` 不算。IntelliJ 的 Wrap always 和别的 Wrap 下拉框一样没做。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Labeled statement、Align parenthesised when multiline 和 Throws keyword 的 Align when multiline（2026-11-10）：带标签的语句（`outer: for (…) {`）总是在标签后换行、同缩进（IntelliJ 的 LabeledJavaBlock 固定这样做，LABELED_STATEMENT_WRAP 在 IntelliJ 里没有对应的字段）；ALIGN_MULTILINE_METHOD_BRACKETS（默认关）打开时方法声明和调用里独占一行的 `)` 对齐到它的 `(`（`new Foo(`、`switch (` 等不算，照 IntelliJ 的 processParenthesisBlock），后面的 `{` 体照语句缩进；ALIGN_THROWS_KEYWORD（默认关）打开时独占一行的 `throws` 放在方法声明的缩进（照 IntelliJ JavaFormatterAlignmentTest 的 testAlignThrowsKeyword）。Linux 单测 + Signal 语料验证（默认 0 行变化，语料里没有标签；两项打开时第二遍 0 行） | ✅ |
| Java 的 Ensure right margin is not exceeded（2026-11-10，照 IntelliJ 的 WRAP_LONG_LINES，默认关）：别的换行做完后仍超过右边距的 `//` 注释在边距前最后一个空格处断开（空格留在第一行末尾，后半段另起一行 `// `），字符串字面量在边距前的空格处拆成 `"…" +` 和续行的 `" …"`（照 IntelliJ JavaFormatterWrapTest 的 testWrapLongLine / testWrapLongLineWithSelection）；`case` 标签和文本块里的不拆。块注释 / Javadoc 和普通代码见下面两行。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Ensure right margin is not exceeded 用在块注释和 Javadoc 上（2026-11-10）：独占一行的块注释 / Javadoc 行超过右边距时在空格处断开，空格留在前一行末尾，太长就继续断；`/**` 行和 ` * ` 行的后半段接在 ` * ` 后面，`/*` 行和没有星号的行接在原缩进处（照 IntelliJ testWrapLongLine：断点比边距少两列，行注释同样改成这样）。跟在代码后面的块注释不拆；Javadoc 里没有星号的行不补 ` * `（那是 IntelliJ 的 Javadoc 格式化）。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Parenthesized expression › Align when multiline（2026-11-10，照 IntelliJ 的 ALIGN_MULTILINE_PARENTHESIZED_EXPRESSION，默认关）：跨行的括号表达式（`= (a +`、`return (a &&`、`if ((a &&` 里面那层、`-> (` 等）的后续行对齐到 `(` 后的第一个字符；方法调用 / 声明、`if` / `while` 等语句的括号、泛型 `<>(` 不算。Tab 缩进时不对齐。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时 4 行对齐、第二遍 0 行） | ✅ |
| Java 的 Method call arguments › Take priority over call chain wrapping（2026-11-10，照 IntelliJ 的 PREFER_PARAMETERS_WRAP，默认关）：Chained method calls 和 Method call arguments 都换行时，关着（IntelliJ 默认）先在链式调用处断开、实参列表还超才拆，跟 IntelliJ 外层 Wrap 优先一致（WrapProcessor 的 canReplaceWrapCandidate）；打开时先拆实参。只管链上自己的实参（断点到实参列表之间只有调用，没有运算符），`a.b(x) && c(y, z)` 这类照旧拆后面的实参。Linux 单测 + Signal 语料验证（默认 0 行变化；临时打开两种换行时，两种取值第二遍都是 0 行） | ✅ |
| Java 的 Ensure right margin is not exceeded 用在普通代码上（2026-11-10）：别的选项都不拆、仍超过右边距的代码行，按实参 / 形参列表、赋值和二元运算都是 Wrap if long 再拆一次（`=` 后换行、值放到续行缩进处，形参照 Align when multiline 对齐到第一个下面；照 IntelliJ testNoImportWrap / testNoWrapOnEllipsis / testNoWrapInDouble），字符串仍优先按上面拆。同时 Java 的形参列表本身不超、后面的 ` {` 超过边距时也按形参的 Wrap 设置拆（以前只有 Kotlin 这样）。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Annotation parameters 的 Align when multiline、New line after '(' 和 Place ')' on new line（2026-11-10，照 IntelliJ 的 ALIGN_MULTILINE_ANNOTATION_PARAMETERS / NEW_LINE_AFTER_LPAREN_IN_ANNOTATION / RPAREN_ON_NEW_LINE_IN_ANNOTATION，默认都关）：跨行的注解参数列表，Align 打开时后续行对齐到第一个参数（只有一个参数时不对齐，照 AnnotationInitializerBlocksBuilder）；两个括号选项打开时第一个参数另起一行、`)` 单独一行回到注解的缩进（照 JavaSpacePropertyProcessor 的 dependent line feed，单行的列表不动）。Linux 单测验证；Signal 语料里没有跨行的注解参数，默认和打开时都是 0 行变化 | ✅ |
| Java 的 Method parentheses › New line when body is presented（2026-11-10，照 IntelliJ 的 NEW_LINE_WHEN_BODY_IS_PRESENTED，默认关）：打开时 Keep when reformatting 的 Simple blocks / methods / lambdas in one line 只保留空的 `{}` 在一行，有内容的方法体、`if` / `while` 等语句块、lambda 体拆成多行（照 IntelliJ JavaFormatterNewLineTest 的 testMoveSimple…OnNewLineWhenPresent / testDoNotMove…WhenAbsent）；类体不受影响，模板文件里的 `${…}` 不当成代码块。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Enum field annotations（2026-11-10，照 IntelliJ 的 ENUM_FIELD_ANNOTATION_WRAP，默认 Do not wrap）：枚举常量前的注解（`@Deprecated RED,`、`@JsonProperty("g") GREEN(1) {`）按设置的 Wrap always / Wrap if long / Chop down if long 拆到单独的行；枚举体里第一个 `;` 之后的字段不算。设置页 Java 的注解下拉框多一项。Linux 单测 + Signal 语料验证（语料里没有带注解的枚举常量，默认和打开都是 0 行变化） | ✅ |
| Java 的 Record components › Wrap always 和 Annotations new line（2026-11-10，照 IntelliJ 的 RECORD_COMPONENTS_WRAP / ANNOTATION_NEW_LINE_IN_RECORD_COMPONENT，默认 Do not wrap / 关）：Record components 下拉框多了 Wrap always，记录头的组件除第一个外各起一行（Align when multiline 时对齐到 `(` 后），类型实参和注解值里的逗号不算；勾 Annotations new line 且组件是 Wrap always 时，每个组件的注解各占一行。记录组件不再跟着 Parameter annotations 拆（同 IntelliJ）。Use flying geese braces 在 IntelliJ 里只有 Groovy 实现，Java 不起作用，不做。Linux 单测 + Signal 语料验证（语料里没有 record，默认和打开都是 0 行变化） | ✅ |
| Java 的 Method declaration parameters › Wrap always（2026-11-10，照 IntelliJ 的 METHOD_PARAMETERS_WRAP = WRAP_ALWAYS）：下拉框多了 Wrap always，方法和构造函数声明的参数除第一个外各起一行，Align when multiline 时对齐到 `(` 后，否则续行缩进；调用不动。`(` 后直接换行的头和第一个括号是注解的行还认不出。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时多出的都是拆开的参数，第二遍 0 行） | ✅ |
| Java 的 Method call arguments › Wrap always（2026-11-10，照 IntelliJ 的 CALL_PARAMETERS_WRAP = WRAP_ALWAYS）：下拉框多了 Wrap always，写在一行里、有两个以上实参的调用（包括 `new` 和链式里的调用、实参里套的调用）第一个实参留在 `(` 后，其余各起一行，Align when multiline 时对齐到 `(` 后；声明、注解、记录头、解构模式和已经跨行的调用不动。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时多出的都是拆开的实参，第二遍 0 行） | ✅ |
| Java 的 Throws list / Throws keyword › Wrap always（2026-11-10，照 IntelliJ 的 THROWS_LIST_WRAP / THROWS_KEYWORD_WRAP = WRAP_ALWAYS）：两个下拉框多了 Wrap always，方法头的 `throws` 总是另起一行（续行缩进，勾 Align throws keyword 时对齐到方法头），throws 后的异常类型除第一个外各起一行（勾 Align when multiline 时对齐到第一个类型）。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时多出的都是 throws 换行，第二遍 0 行） | ✅ |
| Java 的 Deconstruction list / Annotation parameters / Array initializer › Wrap always（2026-11-10，照 IntelliJ 的 DECONSTRUCTION_LIST_WRAP / ANNOTATION_PARAMETER_WRAP / ARRAY_INITIALIZER_WRAP = WRAP_ALWAYS）：三个下拉框多了 Wrap always，写在一行里的解构模式 `P(int x, int y)`、注解参数 `@A(x = 1, y = 2)`、数组初始化 `{1, 2}` 第一项留在括号后，其余各起一行，各自的 Align when multiline 打开时对齐到第一项；解构模式默认括号也各占一行。注解里的数组 `@A(x = {1, 2})` 还不拆。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 'for()' statement / 'try-with-resources' / Multi-catch types › Wrap always（2026-11-10，照 IntelliJ 的 FOR_STATEMENT_WRAP / RESOURCE_LIST_WRAP / MULTI_CATCH_TYPES_WRAP = WRAP_ALWAYS）：三个下拉框多了 Wrap always，写在一行里的 for 头每个 `;` 后、try 的资源每个 `;` 后、catch 的类型每个 `|` 后另起一行，各自的 Align when multiline 打开时对齐到 `(` 后；foreach 不动。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Chained method calls › Wrap always（2026-11-10，照 IntelliJ 的 METHOD_CALL_CHAIN_WRAP = WRAP_ALWAYS）：下拉框多了 Wrap always，一行最外层的链里除第一个调用外每个 `.call(` 前断行（勾 Wrap first call 时第一个也断），续行缩进；实参里的链不动，Align when multiline 对这样拆开的链还不起作用。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Binary expressions / Ternary operation › Wrap always（2026-11-10，照 IntelliJ 的 BINARY_OPERATION_WRAP / TERNARY_OPERATION_WRAP = WRAP_ALWAYS，不同优先级的子表达式也是 child wrap）：两个下拉框多了 Wrap always，放得下的行也在最外层表达式的运算符处断开，各段里的运算符再断（`a + b * c` 拆成三行），Operation sign on next line / '?' and ':' signs on next line 照样生效；在空格整理之后做，`a+b` 也算。Linux 单测 + Signal 语料验证（默认 0 行变化，打开时第二遍 0 行） | ✅ |
| Java 的 Assignment statement / 'assert' statement / Extends keyword › Wrap always（2026-11-10，照 IntelliJ 的 ASSIGNMENT_WRAP / ASSERT_STATEMENT_WRAP / EXTENDS_KEYWORD_WRAP = WRAP_ALWAYS）：三个下拉框多了 Wrap always，放得下的行也断：赋值和变量初始化在 `=` 后（勾 Assignment sign on next line 时在前），`assert` 在 `:` 后（或前），类头在每个 `extends` / `implements` / `permits` 前；和 Binary expressions 的 Wrap always 一起开时值里的运算符再断。Linux 单测 + Signal 语料验证（默认 0 行变化，三个都打开时第二遍 0 行） | ✅ |
| Java 的 JavaDoc › Enable leading asterisks（2026-11-10，照 IntelliJ 的 JD_LEADING_ASTERISKS_ARE_ENABLED，默认开）：Javadoc（`/**`）里没有 `*` 的行补上 ` * `，对齐在 `/**` 的 `*` 下；比第一行无星号文字缩得更深的部分（`<pre>` 里的代码）保留多出的缩进；Javadoc 里的空行变成 ` *`。普通 `/* */` 块注释不动。设置页 Wrapping and Braces 的勾选项里有“JavaDoc: Enable leading asterisks”。JavaDoc 页的其他格式化（参数描述对齐、空行等）还没做。Linux 单测 + Signal 语料验证（默认 0 行变化：语料的 Javadoc 都带星号） | ✅ |
| Kotlin 的 Function call arguments / Function declaration parameters › Wrap always（2026-11-10，照 IntelliJ KotlinCommonBlock 的 CALL_PARAMETERS_WRAP / METHOD_PARAMETERS_WRAP = WRAP_ALWAYS，第一项不包）：两个下拉框多了 Wrap always，两项以上的实参 / 形参列表放得下也拆成每项一行（`(` 后、`)` 前照括号选项换行），项里的列表再拆；一项的不动。Linux 单测 + Signal Kotlin 语料验证（默认 0 行变化，两个都打开时第二遍 0 行） | ✅ |
| Kotlin 的 Chained function calls / Extends / implements list / Assignment and expression body / Elvis expressions › Wrap always（2026-11-10，照 IntelliJ KotlinCommonBlock 的 METHOD_CALL_CHAIN_WRAP / EXTENDS_LIST_WRAP / ASSIGNMENT_WRAP / WRAP_ELVIS_EXPRESSIONS = WRAP_ALWAYS）：四个下拉框多了 Wrap always，放得下的行也断：接收者是调用的 `.call` 前（勾 Wrap first call 时第一个也断）、第一个之后每个父类前、`=` 后、每个 `?:` 前。赋值只断声明（`val` / `var` / `fun` / `get()` / `set(`）和带 `.` / `[` 的目标，单独一个名字的 `x = y` 不断，免得把命名实参 `text = "a",` 拆开（Java 的 Assignment Wrap always 也照这个规则跳过注解里的 `value = 1`）。Linux 单测 + Signal Kotlin 语料验证（默认 0 行变化，全部打开时第二遍 0 行） | ✅ |
| Java 的 JavaDoc › Blank lines: After description、Align parameter descriptions、Align thrown exception descriptions（2026-11-10，照 IntelliJ JDComment / JDParamListOwnerComment 的 generate，三项默认开）：Javadoc 的描述和第一个标签之间留一行 ` *`（多的空行并成一行）；`@param`、`@throws` / `@exception` 的描述对齐到最长名字后一格，描述的后续行对齐在下面。只处理 `/**` 和 `*/` 各占一行的 Javadoc；`<pre>` 里的 `@` 行不当标签；没改的行原样保留。没做：标签重排（IntelliJ 按描述、@param、@return、@throws、其他、@see、@since、@deprecated 重新生成）、按右边距重排文字（JD_PRESERVE_LINE_FEEDS 默认关）、`@exception` 改 `@throws`。只在整个文件重排时做（选区重排不做）。Linux 单测 + Signal 语料验证（默认 73 行变化：Signal 原来用两格对齐的 @param 改成一格，都是照 IntelliJ 的算法；第二遍 0 行） | ✅ |
| Java 的 JavaDoc › Blank lines: After parameter descriptions、After return tag（2026-11-10，照 IntelliJ JDParamListOwnerComment / JDMethodComment 的 generateSpecial，两项默认关）：最后一个 `@param`（连同续行）后面、每个 `@return` 后面留一行 ` *`，只在后面还有别的标签时加（IntelliJ 会删掉 `*/` 前多出的空行）；已经有空行的不重复加。设置页 Wrapping and Braces 的 “JavaDoc: Blank lines: …” 两项，settings.conf 第 121–122 位。Linux 单测 + Signal 语料验证（默认 0 行变化；两项打开 +37 行，第二遍 0 行） | ✅ |
| Java 的 JavaDoc › Use @throws rather than @exception、Keep empty @param / @return / @throws tags（2026-11-10，照 IntelliJ 的 JD_USE_THROWS_NOT_EXCEPTION / JD_KEEP_EMPTY_PARAMETER / JD_KEEP_EMPTY_RETURN / JD_KEEP_EMPTY_EXCEPTION，四项默认开）：`@exception` 改成 `@throws`（在对齐之前改，对齐按新名字算）；关掉 Keep empty 时删掉没有描述的 `@param x`、`@return`、`@throws X`（下一行是续行的不算空）。设置页 Wrapping and Braces 的 “JavaDoc: …” 四项，settings.conf 第 123–126 位。Linux 单测 + Signal 语料验证（默认 0 行变化；Keep empty 全关 + 空行全开时 5309 行，第二遍 0 行） | ✅ |
| Java 的 JavaDoc › Generate "<p>" on empty lines、Keep empty lines（2026-11-10，照 IntelliJ JDParser.formatJDTagDescription 的 JD_P_AT_EMPTY_LINES / JD_KEEP_EMPTY_LINES，两项默认开）：Javadoc 描述（第一个标签之前）段落之间的空行变成 ` * <p>`；下一段以 HTML 标签开头（`<p>`、`<ul>`、`<pre>` 等，照 `BasicHtmlUtil.startsWithTag` 的正则）、在 `<pre>` 里、在 `{@code …}` / `{@snippet …}` 里的不加。关掉 Keep empty lines 时描述里段落间的空行删掉。设置页 Wrapping and Braces 的 “JavaDoc: …” 两项，settings.conf 第 127–128 位。Linux 单测 + Signal 语料验证（默认 +57 行，都是段落间空行改成 `<p>`，和 Signal 里已经被 IntelliJ 格式化过的文件一样；第二遍 0 行；强制全开 + Keep empty 全关 0 行不稳定） | ✅ |
| Java 的 JavaDoc › Do not wrap one line comments（2026-11-10，照 IntelliJ JDComment.generate 的 JD_DO_NOT_WRAP_ONE_LINE_COMMENTS，默认关）：单独占一行的 `/** text */` 展开成 `/**`、` * text`、` */` 三行；跟在代码后面的、`/**/`、`/** */` 不动。勾上后单行 Javadoc 保持原样。设置页 Wrapping and Braces 的 “JavaDoc: Do not wrap one line comments”，settings.conf 第 129 位。Linux 单测 + Signal 语料验证（默认 5331 → 5417 行：Signal 里 28 个单行 Javadoc 展开，跟 IntelliJ 一样；第二遍 0 行） | ✅ |
| Java 的 JavaDoc 标签重排（2026-11-10，照 IntelliJ JDComment / JDParamListOwnerComment / JDMethodComment / JDClassComment 的 generate，没有开关）：整文件重排时把标签按 IntelliJ 生成的顺序排：`@param`、`@return`、`@throws` / `@exception`（方法）、`@author`、`@version`（类）、其他标签（按原顺序）、`@see`、`@since`、`@deprecated`；每个标签连同续行一起移动。看 `*/` 后面的代码（跳过注解）判断注释的是类、方法还是别的；不认的标签按“其他”排。标签段里有空行或 `<pre>` 的不动。Linux 单测 + Signal 语料验证（Signal 里没有顺序不对的，0 行变化；第二遍 0 行） | ✅ |
| Kotlin 的 Assignment statement 对单独 `x = y` 的 Wrap always（2026-11-10，照 IntelliJ KotlinCommonBlock：KtProperty 的 `=`、KtBinaryExpression 的 `=` 都用 ASSIGNMENT_WRAP）：`total = a` 这种裸赋值也在 `=` 后断行；`+=` 等复合赋值不断（不是 EQ）；上一行以 `(` 或 `,` 结尾的行（拆开的实参 / 形参列表里的具名实参、默认值）不断。Linux 单测 + Signal 语料验证（默认 0 行变化；强制 Wrap always 80354 行，第二遍 0 行） | ✅ |
| Java 的 JavaDoc › Wrap at right margin、Preserve line feeds（2026-11-16，照 IntelliJ JDParser 的 WRAP_COMMENTS / JD_PRESERVE_LINE_FEEDS 和 `toArrayWrapping` / `computeWrapPosition`，两项默认关）：打开 Wrap at right margin 后，Javadoc 的每段（描述或一个标签，到空行、下一个标签或以 HTML 标签开头的行为止）合成一行再按右边距在空格处重新折行，尽量不拆开 `{@link …}` 这类内联标签；`<pre>` 里的不动，以 HTML 标签开头的行单独成段；对齐的 `@param` / `@throws` 续行对齐在描述下面。再打开 Preserve line feeds 时不合并行，只拆过长的行。设置页 Wrapping and Braces 的 “JavaDoc: …” 两项，settings.conf 第 130–131 位。和 IntelliJ 的差别：折行位置取严格小于宽度的空格（IntelliJ 允许正好等于，会导致第二遍再拆）。Linux 单测 + Signal 语料验证（默认 0 行变化；打开 Wrap at right margin 5902 行、再加 Preserve line feeds 5492 行，第二遍都 0 行） | ✅ |
| Java 的 JavaDoc › Param description on new line、Indent continuation lines（2026-12-05，照 IntelliJ JDParamListOwnerComment 的 `generateList` 和 JD_INDENT_ON_CONTINUATION，两项默认关，在 Settings › Code Style › Java › Wrapping and Braces）：Param description on new line 打开后 `@param name` 单独一行，描述放在下一行、缩进一个续行缩进（8），描述原来的续行也跟着缩进，这时不再做 @param 对齐；Indent continuation lines 打开后其他标签（@return、@see、没对齐的 @throws 等）的续行缩进一个续行缩进；打开 Wrap at right margin 时折出的行也按这两项缩进。Signal 语料（60 个 .kt + 60 个 .java）：默认设置下和改动前结果完全一样；两项都打开时 872 行变化，第二遍都 0 行 | ✅ |
| Wrapping and Braces 页的其他选项（JavaDoc 的 Keep invalid tags、Enable JavaDoc formatting 等） | ❌ 未做（任务 sec33-reformat-rest-74） |
| Reformat Code 第二遍不再改动（格式化过的代码再格式化一次不变）：长行被拆开后，按拆出的新续行把后面的行再排一遍（lambda / 代码块的体跟着续行缩进，变成多行的声明前后的空行），和按两次 Reformat Code 的结果一样 | ✅ 已做（#271；Signal Kotlin 200 个、Java 400 个文件第二遍 0 行变化，Java Binary / Ternary 打开时也是 0；语料测试 `formatted_sources_are_stable` 现在会检查第二遍） |
| Rearrange 只对选中范围 / VCS 改动（2026-10-28，照 IntelliJ 带范围的 ArrangementEngine）：Reformat File 对话框选 Selected text 或 Only changes uncommitted to VCS 并勾 Rearrange code 时（以及记住了 Rearrange 后带选区按 Ctrl+Alt+L），只重排这些行碰到的成员：每个类里连续一段被碰到的成员按默认规则在它们之间排序，其余成员和这一段前面的空行原样不动；范围在嵌套类里时只排那个类的成员；之后的格式化按重排后的行（被移动的成员整段都格式化）。编辑器的 Rearrange Code 有选区时同样只排选中的成员。`domain::rearrange::rearrange_java_in`。Linux 实测：`a()`、`b()`、`x`、`Order()`、`y` 的类里选中 `b()` 到 `Order()` 这几行，Rearrange Code 后变成 `a()`、`x`、`Order()`、`b()`、`y`；Reformat File 对话框选 Selected text 勾 Rearrange code 结果相同 | ✅ |
| Blank Lines › Keep maximum blank lines（2026-10-28）：Settings › Editor › Code Style 的 Java / Kotlin / Groovy 各有 In declarations、In code、Before '}'（IntelliJ 默认都是 2，Kotlin 官方风格也不改），存为 `code_style_kotlin_blank=1,0,0` 这样的行（默认值不写）；Reformat Code 按它删多余的空行：`}` 前用 Before '}'，类 / 接口 / object / enum / record 的体和文件顶层用 In declarations（object 表达式、Java 匿名类也算），函数体、lambda 等用 In code。Linux 实测：Kotlin 设成 1 / 0 / 0 后 Ctrl+Alt+L 把类里成员之间的两个空行变一个、函数体里的和 `}` 前的空行都删掉；设置页里把 In code 改成 1、点 OK 后再格式化，函数体里留一个空行 | ✅ |
| Blank Lines › Minimum blank lines（2026-10-28）：Reformat Code 在成员之间补够空行（只加不删，加在成员前面紧挨着的注释 / 注解之前）。Java 按 IntelliJ 的 After package、Before imports、After imports（各 1）、Around class（1）、After class header（0）、Around field / field in interface（0）、Around method / method in interface（1）、Around initializer（1）、Before class end（0），两个成员之间取两边的较大值；Kotlin 按 `kotlinSpacingRules.kt`：package、import 和 `@file:` 注解后 1 行，函数、类、object 之间（以及属性和函数之间）前一个占多行时 1 行、单行的不加，属性之间不加，其他声明之间 1 行，注释或注解单独成行的声明前按 Before declaration with comment or annotation（1），类体第一个函数或属性前按 After class header（0）。Settings › Editor › Code Style 的 Java、Kotlin 页可改，存为 `code_style_java_min_blank=…`（默认值不写）；Groovy 不加。nowinandroid 的 241 个 main 源文件和 gson 的 122 个：删掉所有空行再格式化，补回的空行没有一处是原文没有的（只多出一处：nowinandroid 里 enum 的 `}` 后紧跟函数，IntelliJ 也会加）。Linux 实测：Java 文件 Ctrl+Alt+L 在 package、import、方法之间补上空行，字段之间不加；设置里把 Around field 改成 1 后字段之间也加上了 | ✅ |
| Minimum blank lines 的其余设置（2026-10-28）：Java 的 Before package（文件头注释和 package 之间）、After anonymous class header（`new X() {` 后第一个成员前）、Before method body（方法 `{` 后第一条语句前，空方法不加），Kotlin 的 Around 'when' branches with {}（`when` 的分支里有一个是 `-> { … }` 块时，它和前后分支之间；单行分支之间不加，分支前的注释算在分支里），默认都是 0，和 IntelliJ 一样。设置页按 IntelliJ 的顺序列出；新值接在 `code_style_*_min_blank=` 原来 12 个值后面，旧设置文件照样读。Linux 实测：设置里 Before method body 设为 1 后，Java 文件 Ctrl+Alt+L 在方法第一条语句前补了一个空行，空方法不变；Settings › Code Style 的 Java 页显示出 Before package、After anonymous class header 等新行 | ✅ |
| Code Style › Spaces（2026-10-28）：Java、Kotlin 页各多一组 Spaces 勾选项，按 IntelliJ 默认：Before parentheses 的 `if` / `for` / `while` / `catch`（Java 另有 `switch`、`try`、`synchronized`，Kotlin 另有 `when`），Around operators 的 Assignment、Logical、Equality、Relational，Other 的 Before comma（默认关）、After comma。关掉的项 Reformat Code 会去掉对应空格（`if(a==b)`、`x+=1`、`f(a,b)`），Before comma 打开时在逗号前加空格；存为 `code_style_java_spaces=…`（每项一位 0 / 1，默认值不写）。顺带修正：Java 的 `when(…)`（Mockito）和 Kotlin 的 `synchronized(…)` 不是关键字，括号前不再加空格。默认设置下 nowinandroid 241 个、gson 264 个源文件的格式化结果不变。Linux 实测：设置文件里关掉 Assignment / Logical / Equality 后，Java 文件 Ctrl+Alt+L 得到 `if (a==b&&a < 3) a+=max(a, b);`；在设置页取消勾选 After comma、点 OK 后再格式化，得到 `max(a,b)` | ✅ |
| 右边界可配置（2026-10-28）：Settings › Editor › Code Style 的 General 多一个 “Hard wrap at”（默认 120 列，存为 `code_style_hard_wrap`），`.editorconfig` 的 `max_line_length` 优先（`off` 不算）；Reformat Code 按它拆 Kotlin 超长的实参 / 形参列表、链式调用和 `=` 后的值。Linux 实测：`.editorconfig` 写 `max_line_length = 60` 后 Ctrl+Alt+L 把 85 列的 `joinToString(separator = …, prefix = …)` 逐项拆开；删掉它、设置里改成 60 也一样拆，默认 120 时不动 | ✅ |

Gradle Groovy 的 Linux 实测（Xvfb，2026-10-27）：缩进混乱的 `build.gradle`（`compileSdk=34`、`defaultConfig{`、`fileTree(dir:'libs',include:['*.jar'])`、`proguardFiles getDefaultProguardFile(…),` 换行 `'proguard-rules.pro'`）按 Ctrl+Alt+L 后各块按括号缩进（该文件的缩进多为 2 / 6 列，按文件的 2 空格），`compileSdk = 34`、`defaultConfig {`、`fileTree(dir: 'libs', include: ['*.jar'])`，`'proguard-rules.pro'` 在 `proguardFiles` 下续一级，提示 “Formatted 13 lines”。

XML 的 Linux 实测（Xvfb）：一个属性乱序、缩进 2 空格的 layout 按 Ctrl+Alt+L 后变为 AS 的样子（`xmlns:tools` 跟在 `xmlns:android` 后各占一行，`android:id` 在最前，`layout_width` / `layout_height` 在 `layout_marginTop` 前，`tools:text` 在最后，`/>` 前有空格，子 View 之间空一行），提示 “Formatted 18 lines”。

验证：除单元测试外，用 intellij-community 的 82 个已格式化源文件（Kotlin 官方风格和 IntelliJ 自己的 2 空格 Java）做回归：69 个完全不变，剩下的差异基本是源文件里本来就没格式化的行（混入的 2 空格行、多余空格）和 IntelliJ 项目自定义的对齐（测试 `domain::reformat::corpus`，`JUNCTION_FMT_DIR=目录 cargo test corpus -- --ignored --nocapture`）。Linux 实测（Xvfb）：一个缩进混乱的 Kotlin 类按 Ctrl+Alt+L 后变为 4 空格缩进、`fun total(): Int {`、`if (i > 0 && i < 100) {`、`} else {`、`.filter { it > 1 }` 链在 `items` 下一级、多余空行减到 2 行，光标仍在原行。

## 34. Parameter Info（2026-10-16）

IntelliJ 的 View › Parameter Info（Ctrl+P，macOS ⌘P），Kotlin / Java。代码：`src/domain/parameter_info.rs`（找光标所在的调用和当前实参、从声明源码取参数列表、当前参数和不匹配的重载），界面 `src/ui/file_editor/parameter_info.rs`。

| 功能 | 状态 |
|---|---|
| 光标在调用的括号里按 Ctrl+P：用 Go to Declaration 找到所有声明（重载、项目和外部库源码），弹窗显示在 `(` 上方，每个重载一行，参数照源码写法（Kotlin `name: String, times: Int = 1`、Java `int a, int b`，去掉 `val` / `var` / 可见性修饰），没有参数显示 `<no parameters>` | ✅ |
| 当前参数加粗：按光标前的逗号数（跳过字符串、字符、注释、内层括号和 lambda），Kotlin 命名实参（`times = `）按名字，vararg 收下多余的实参；实参比参数多的重载灰显 | ✅ |
| 跟随光标：移动或输入时更新加粗的参数，光标离开这次调用就关闭，Esc 关闭（补全菜单打开时 Esc 先关补全） | ✅ |
| 自动弹出：在名字后输入 `(` 1 秒后（IntelliJ 的 Autopopup 默认 1000 ms）光标仍在这次调用里就自动显示 | ✅ |
| 类名调用（Kotlin `Point(`、Java `new Base(`，包括匿名类 `new Base(…) {`）列出所有构造函数：Kotlin 主构造函数和 `constructor(…)`，Java 的 `Name(…)`；没写构造函数的类显示 `<no parameters>` | ✅ |
| `this(` 列出当前类的构造函数，`super(` 列出父类的（Java `extends X`；Kotlin 带括号的父类型 `: Base(x)`，没有主构造函数时取第一个父类型），Kotlin 次构造函数的 `: this(…)` / `: super(…)` 也一样 | ✅ |
| 注解参数：Kotlin `annotation class` 按主构造函数；Java `@interface` 每个元素一行（IntelliJ 写法 `String value() default ""`），按 `name = ` 或不写名字时的 `value` 加粗 | ✅ |
| 按已写实参选中重载：参数个数和字面量类型（字符串、数字、`L` / `f` 后缀、布尔、`null`、字符、lambda）都对得上的第一个重载加底色，命名实参按名字 | ✅ |
| 按变量的类型选重载：实参是变量名时，取调用前离它最近的声明（Kotlin `val x: T`、参数 `x: T`、`val x = 3` / `= Point(…)`；Java `T x =` / `T x;`、参数 `T x`、`var x = …`），类型对得上才算（同一类型含装箱、Java 基本类型的放宽转换、`Any` / `Object` / 泛型 `T`、`String` → `CharSequence`、数字 → `Number`）；几个都对得上时优先类型完全一样的那个 | ✅ |
| 按任意表达式的推断类型选重载：实参是方法调用、字段 / 属性读取时取其声明的类型（同 Introduce Variable 的推断），再按父类和接口（Java `extends` / `implements`，Kotlin 父类型，逐层在项目和外部库源码里找）判断哪个重载能接收，几个都能时取最具体的（类型完全一样 > 最近的父类型）；父类型有找不到源码的就不排除任何类 | ✅（Linux 实测：Java `show(user.getDog())` 在 `Car` / `Animal` / `Pet` / `String` 四个重载里选中 `Pet p`；Kotlin `show(owner.pet())` 选中 `p: Pet`） |
| Parameter Info 里的文档注释：弹窗下方显示选中重载（只有一个时就是它，否则第一个参数个数对得上的）的 `/** … */` 第一句，以及当前参数的 `@param`（Kotlin 类的 `@property` 也算，对主构造函数）；`{@code x}`、`{@link A#b 标签}`、KDoc `[X]` 显示为文字，HTML 标签去掉，太长截到 100 字 | ✅（Linux 实测：Kotlin `Log.info("hi", "x")` 光标在第二个实参上按 Ctrl+P，弹窗下方显示 “Writes an info line to the log.” 和 “tag who is logging”） |
| 弹窗布局和不适用的重载（2026-12-09）：弹窗不超过编辑器宽度，长参数列表在参数之间换行（参数和它后面的逗号不拆开），从 `(` 所在行的上方往上长（左下角对着 `(`，不再按估算高度摆放）；写了某个重载没有的命名实参（`isSyncing = `）时，这个重载变灰，选文档时也跳过它 | ✅（Linux 实测（Xvfb，nowinandroid `ForYouScreen.kt` 里两个 `ForYouScreen` 重载）） |

Linux 实测（Xvfb）：Kotlin 两个 `greet` 重载，光标在 `greet("a", true)` 的第二个实参上按 Ctrl+P，弹出两行，`times: Int = 1` 和 `loud: Boolean` 加粗；按 End 离开调用后关闭；新输入 `greet(` 后约 1 秒自动弹出。Java 的 `Calc.add(2, 2)` 显示 `int a, int b`；`assertEquals(` 显示 JUnit 源码里的 12 个重载。2026-10-23：`super("a", 1)` 显示父类两个构造函数并给 `String name, int size` 加底色，`this()` 显示 `<no parameters>` 和 `int n`，`new Base(3)` 选中 `int size`，`@Route()` 显示两个元素、`value` 加粗。
2026-10-27：三个 `show` 重载（`Int` / `String` / `Boolean`），`show(title)`（`val title: String`）选中 `label: String`，`show(on)`（`val on = true`）选中 `flag: Boolean`，`show(n)`（`val n = 3`）选中 `count: Int`。

## 35. Alt+Enter：Import class 与意图操作（2026-10-16）

IntelliJ 的 Show Context Actions（Alt+Enter）在问题修复之外，补上了 Import class 和不需要类型信息的意图操作（Kotlin / Java）。代码：`src/usecase/import_class.rs`、`src/domain/intentions.rs`，弹窗 `src/ui/file_editor/fixes.rs`。

| 功能 | 状态 |
|---|---|
| Import class 'Item'：光标在文件看不到的类名上（不在同包、没有 import、不是隐式导入的 `java.lang` / `kotlin` 等、不是文件自己的声明或局部变量、不是 `x.Name` 成员），从项目和外部库找同名类；只有一个时直接导入，多个时弹出 IntelliJ 的 “Class to Import” 选择列表；import 按 IntelliJ 的位置和顺序插入，光标留在原处 | ✅ |
| Convert to block body / Convert to expression body（Kotlin）：`fun f(x: Int): Int = x * 2` ↔ `fun f(x: Int): Int {\n    return x * 2\n}`（`: Unit` 时不加 `return`）；没写返回类型时不提供转为块体（块体的类型会变成 Unit）；函数体有多条语句时不提供转为表达式体 | ✅ |
| Add braces to 'if' / 'else' / 'for' / 'while' statement、Remove braces from … statement（Kotlin / Java）：语句体在同一行或下一行；同一行的 `if (a) b() else c()` 只给 `if` 部分加；只有一条语句且不是声明时才能去掉括号 | ✅ |
| Put arguments / parameters on separate lines、Put arguments / parameters on one line（Kotlin）：至少两个实参或参数；每个一行，`)` 单独一行；字符串里的逗号不拆 | ✅ |
| Convert concatenation to template（Kotlin）：最左边是字符串字面量的 `+` 链（这样每个 `+` 都是字符串拼接，不用类型）变成模板：`"a" + x + "b"` → `"a${x}b"`，名字后面紧跟字母或数字时写成 `${x}`，整数 / 布尔 / null 和字符字面量直接写进字符串（`'"'`、`'$'` 转义），其他表达式写成 `${…}`；原始字符串 `"""` 不处理。代码：`src/index/intentions.rs` | ✅ |
| Convert template to concatenated string（Kotlin）：反过来，`"x=$x, n=${n.length}"` → `"x=" + x + ", n=" + n.length`，带运算的表达式加括号，模板以值开头时前面补 `"" +` | ✅ |
| Specify type explicitly / Specify return type explicitly（Kotlin）：`val p = Point(1, 2)` → `val p: Point = …`、`fun twice(x: Int) = x * 2` → `fun twice(x: Int): Int = …`；只在表达式能看出类型时提供（字面量、构造调用、字符串拼接、比较、算术，复用 Introduce Variable 的推断），`g()` 这种不提供 | ✅ |
| Add names to call arguments（Kotlin）：调用括号里的位置实参按被调函数的参数名写成 `price = 10.0, count = 3`；声明像 Parameter Info 一样经索引找到（重载按实参选），找到后才加进 Alt+Enter 列表；遇到 vararg、展开 `*`、已具名实参后面的位置实参、Java 方法（Kotlin 不能用具名实参调用）时不提供 | ✅ |
| Import function 'greet' / Import extension function 'String.shout'（Kotlin）：光标在文件解析不到的调用上（`greet(…)`、`x.shout()`、带尾随 lambda 的 `x.f { }`），从项目和外部库找同名的顶层函数；普通调用找普通函数（在类里时也找接收者是这个类的扩展函数），`x.f()` 找接收者类型和 `x` 的类型或其父类型相符的扩展函数（`T.` / `Any.` 都算，`x` 类型推断不出时不过滤）；文件已经能看到同名函数（同包、已导入、`.*`、Kotlin 默认导入）、名字是接收者或外围类的成员、局部变量或本文件的声明、正在声明的 `fun f(`、`::f` 时不提供；只有一个时直接导入，多个时弹出 Kotlin 的 “Imports” 选择列表。代码：`src/domain/import_function.rs`、`src/index/import_function.rs` | ✅ |
| Import static method（Java，IntelliJ 的 StaticImportMethodFix）：光标在文件解析不到的无限定调用上（`greet("a")`，不是本文件或父类的方法、局部变量，也没有 `import static` 过），从项目和外部库找同名的 static 方法（public，或同包里的包级可见方法），每个类一个；参数个数和实参类型（字面量、变量声明）对得上的优先，都对不上时全部列出；只有一个时标题是 “Import static method 'com.example.util.Text.greet'”，回车直接加 `import static …;`，多个时标题是 “Import static method...”，回车弹出 “Method to Import” 选择列表；`import static` 按 IntelliJ 默认布局放在普通 import 之后、空一行，彼此按名字排序 | ✅ |
| `object` 成员函数的导入（Kotlin）：普通调用 `info("a")` 也找声明在 `object`（包括嵌套的 `object Log.Tags`）里的同名函数，导入 `com.example.util.Log.info`；类的成员、`x.info()` 这种带接收者的调用不找；`import com.example.util.Log.*` 过时不提供 | ✅ |
| 自动导入提示（IntelliJ 的 ShowAutoImportPass，新 UI 写法）：输入或移动光标停下约 0.5 秒后，光标所在行上第一个文件看不到、但项目或外部库里有的类名上方弹出 “Import class... com.example.util.Nums?  Alt+Enter”（同名类有多个时加 “(multiple choices...)”）；Alt+Enter 或点链接直接导入，多个时弹出 “Class to Import”；Esc 关掉后同一个名字不再提示；光标离开这一行、名字改了或已经导入后提示消失；Kotlin 内置类型和默认导入的别名（`Set`、`List`、`Int`、`Pair`、`ArrayList`、`Exception`…）和 `java.lang` 的常用类不提示（2026-12-08，以前它们不在索引里，会提示导入某个库里同名的类，如 `javaslang.collection.Set`） | ✅ |
| Specify type explicitly / Specify return type explicitly（Kotlin）对方法调用、属性读取也提供：类型按调用的声明推断（同 Introduce Variable，沿接收者链找，Java 的 getter 当属性、Java 类型换成 Kotlin 的），需要时补 import（`val toy = owner.toy` → `val toy: Toy = owner.toy` 并 `import com.example.model.Toy`） | ✅（Linux 实测：上例 Alt+Enter 选中后得到带 import 的结果） |
| 意图设置页（Settings › Editor › Intentions）：按 Kotlin / Java 列出 Alt+Enter 的意图族（IntelliJ 的 family 名，`Add braces to 'if' statement` 等归为 Add braces to statement）和说明，取消勾选后 Alt+Enter 不再列出；存为 settings.conf 的 `disabled_intentions`；搜索框能按意图名找到这一页 | ✅（Linux 实测：Kotlin `fun twice(x: Int) = x * 2` 上 Alt+Enter 有 Specify return type explicitly，在设置页取消勾选按 OK 后不再出现，settings.conf 写入 `disabled_intentions=Kotlin/Specify return type explicitly`） |
| Iterate over 'List<String>'（Kotlin，IntelliJ 的 IterateExpressionIntention，2026-10-28）：光标在一条表达式语句的开头或结尾，表达式的类型（字面量、构造调用，或按调用和声明推断，同 Specify type explicitly）是 List / Set / Collection / Iterable / Sequence / Array / Map / 基本类型数组 / 区间 / String 时，Alt+Enter 把它变成 `for (name in names) {` 加空的循环体，光标在循环体里；循环变量按表达式的名字取单数（`names` → `name`、`categories` → `category`、`getUsers()` → `user`），否则按元素类型（`User` → `user`、`Int` → `i`、`Char` → `c`、`String` → `s`，Map 是 `entry`），都不行时用 `e`；没有 IntelliJ 的模板里改名和解构 `(key, value)` 的选择。意图设置页可关。Linux 实测：`names` 上 Alt+Enter 出现 “Iterate over 'List<String>'”，选中后得到 `for (name in names) {}`，光标在循环体里，直接输入 `println(name)` | ✅ |
| Add indices to 'for' loop / Remove indices in 'for' loop（Kotlin，IntelliJ 的 AddForLoopIndicesIntention / RemoveForLoopIndicesIntention，2026-10-28）：光标在 `for` 的头部（循环体之前）；`for (x in list)` → `for ((index, x) in list.withIndex())`，只在被遍历的表达式类型是集合、数组、序列、区间或字符串时提供（Map 没有 `withIndex()`，不提供），循环里已经有 `index` 时用 `index1`，表达式不是名字或调用时加括号，光标停在 `index` 后；反过来，循环体没用到下标（或下标是 `_`）时去掉下标和 `.withIndex()`。意图设置页可关。Linux 实测：`for (name in names)` 上 Alt+Enter 选 Add indices 得到 `for ((index, name) in names.withIndex())`，再 Alt+Enter 选 Remove indices 变回原样 | ✅ |
| Replace 'for each' loop with indexed 'for' loop（Java，IntelliJ 的 ReplaceForEachLoopWithIndexedForLoopIntention，2026-10-28）：光标在 for-each 的头部，被遍历的是变量或字段、声明类型是 `List`（含 ArrayList、LinkedList 等）或数组时，`for (String s : names) {` → `for (int i = 0; i < names.size(); i++) {`，循环体第一行加 `String s = names.get(i);`（数组用 `.length` 和 `names[i]`）；下标名取循环里没用到的 `i`、`j`、`k`…；循环体不是代码块时补上括号；其他 Iterable、调用表达式不提供（IntelliJ 会先引入变量）。意图设置页可关。Linux 实测：`List<String> names` 的 for-each 上 Alt+Enter 选中后得到上面的写法 | ✅ |
| Replace with enhanced 'for'（Java，IntelliJ 的 ForLoopReplaceableByForEach 的修复，2026-10-28）：光标在 `for (int i = 0; i < names.size(); i++)`（或 `< names.length`，`i++` / `++i` / `i += 1`）的头部，`names` 声明为 `List`（含 ArrayList 等）或数组，循环体里下标只出现在 `names.get(i)` / `names[i]` 里、也不对 `names` 调 add / remove / set / clear 时，换成 `for (String name : names)`：循环体第一句是 `String s = names.get(i);` 时用它的名字并删掉这一句，否则按集合名取单数（`names` → `name`、`ns` → `n`）或按元素类型取名，访问处都换成这个名字。和 Replace 'for each' loop with indexed 'for' loop 互为反向。意图设置页可关。Linux 实测：`for (int i = 0; i < names.size(); i++) { System.out.println(names.get(i)); }` 上 Alt+Enter 选中后得到 `for (String name : names) { System.out.println(name); }` | ✅ |
| 把长度和 0 比较换成 isEmpty（2026-10-28）：Kotlin 的 Replace size zero check with 'isEmpty()' / Replace size check with 'isNotEmpty()'（IntelliJ 的 ReplaceSizeZeroCheckWithIsEmpty、ReplaceSizeCheckWithIsNotEmpty 检查的修复）：`x.size == 0`、`0 == x.size`、`x.size < 1` → `x.isEmpty()`，`x.size != 0`、`x.size > 0`、`0 < x.size`、`x.size >= 1` → `x.isNotEmpty()`，`x` 声明为集合、Map 或数组（`size`）、String / CharSequence / StringBuilder（`length`），可空的 `x?.size` 不提供；Java 的 Replace with 'isEmpty()' / Replace with '!isEmpty()'（SizeReplaceableByIsEmpty 的修复）：集合和 Map 的 `size()`、String 的 `length()`，数组的 `.length` 不提供。光标在比较式里任意位置，Alt+Enter 列出；意图设置页可关（Java 两个标题算一项）。Linux 实测：Kotlin `if (names.size == 0) return` 上 Alt+Enter 选中后得到 `if (names.isEmpty()) return` | ✅ |
| Replace with a 'forEach' function call / Replace with a 'for' loop（Kotlin，IntelliJ 的 ConvertToForEachFunctionCallIntention / ConvertForEachToForLoopIntention，2026-10-28）：光标在 `for` 的头部，`for (x in xs) { … }` → `xs.forEach { x -> … }`，循环自己的 `continue`（包括带标签的 `continue@outer`）换成 `return@forEach`，循环里有跳出它的 `break` 时不提供，区间等表达式加括号（`(1..10).forEach`）；反过来，光标在作为语句的 `xs.forEach { … }` 调用上（不在 lambda 里），`xs` 的类型是集合、数组、序列、Map、区间或字符串时变回 `for` 循环，lambda 没写参数时循环变量是 `it`，`return@forEach` 换成 `continue`；两个参数的 `m.forEach { k, v -> }`（Java 的 BiConsumer）、`return@forEach` 在内层循环或 lambda 里时不提供。意图设置页可关。Linux 实测：`for (name in names) { if (name.isEmpty()) continue; println(name) }` 上 Alt+Enter 选 Replace with a 'forEach' function call 得到 `names.forEach { name -> … return@forEach … }`，在 `forEach` 上再 Alt+Enter 选 Replace with a 'for' loop 变回原样 | ✅ |
| Replace 'get' call with indexing operator / Replace 'set' call with indexing operator（Kotlin，IntelliJ 的 ReplaceGetOrSetInspection 的修复，2026-10-28）：光标在 `get` / `set` 上，`xs.get(i)` → `xs[i]`，作为语句的 `m.set(k, v)` → `m[k] = v`；接收者的类型（按声明或推断）是 List / Map / String / CharSequence / StringBuilder（只有 get）或 MutableList / ArrayList / MutableMap / HashMap / Array / 基本类型数组（get 和 set）时才提供，可空类型、`?.`、具名或展开实参、`set` 的结果被使用时不提供；意图设置页里两个标题算一项。Linux 实测：`MutableList<String>` 上的 `names.get(0)` 变成 `names[0]`，`names.set(0, "x")` 变成 `names[0] = "x"` | ✅ |
| Replace with '==' / '!=' / 'in' / '!in' / '+' / '-' / '*' / '/' / '%'（Kotlin，IntelliJ 的 ReplaceCallWithBinaryOperatorInspection 的修复，2026-10-28）：光标在方法名上，`a.equals(b)` → `a == b`（前面有 `!` 时 → `a != b`），`xs.contains(x)` → `x in xs`（`!xs.contains(x)` → `x !in xs`），`a.plus(b)` → `a + b`，`minus` / `times` / `div` / `rem` 同理；接收者的类型（按声明或推断）不可空，且有对应的运算符时才提供：`equals` 不用于 Double / Float（`==` 对 NaN 和 -0.0 不同），`contains` 用于集合、Map、数组、区间和字符串，算术用于数字，`plus` 还用于字符串、集合、Map，`minus` 用于集合和 Map；实参或结果需要时加括号（`n.plus(2).toString()` → `(n + 2).toString()`，`n.times(n - 1)` → `n * (n - 1)`）；意图设置页里算一项 Replace call with binary operator。Linux 实测：`if (!names.contains(name)) return` 上 Alt+Enter 选 Replace with '!in' 得到 `if (name !in names) return` | ✅ |
| Replace '==' with 'equals()' / Replace '!=' with '!equals()'、Replace with 'isEmpty()'（Java，IntelliJ 的 StringEqualityInspection、StringEqualsEmptyStringInspection 的修复，2026-10-28）：光标在比较式里，两边的类型（字面量、声明或推断）都是 String 时，`a == b` → `a.equals(b)`、`a != b` → `!a.equals(b)`，左边不是简单表达式时加括号（`!(a + "x").equals(b)`），有一边是 `null` 时不提供；String 类型的 `s.equals("")` → `s.isEmpty()`（`"".equals(s)` 能接受 null，不提供）。意图设置页可关（`==` / `!=` 两个标题算一项，isEmpty 和长度比较算一项）。Linux 实测：`if (a == b) return true;` 和 `return a.equals("");` 上 Alt+Enter 分别得到 `a.equals(b)` 和 `a.isEmpty()` | ✅ |
| Replace with 'orEmpty()'、Replace negated 'isEmpty' with 'isNotEmpty'（Kotlin，IntelliJ 的 Kotlin 检查的修复，2026-10-28）：光标在 elvis 表达式里，左边的类型（按声明或推断）是可空的 String / List / Set / Map / Sequence / Array，右边是对应的空值（`""`、`emptyList()`、`emptySet()`、`emptyMap()`、`emptySequence()`、`emptyArray()`）时，`s ?: ""` → `s.orEmpty()`；光标在 `!xs.isEmpty()` 里，`xs` 不可空且是集合、Map、数组或字符串时 → `xs.isNotEmpty()`，`!isNotEmpty()` → `isEmpty()`，字符串的 `!isBlank()` / `!isNotBlank()` 同理。意图设置页可关（四个取反标题算一项）。Linux 实测：`val shown = name ?: ""`（`name: String?`）变成 `name.orEmpty()`，`if (!names.isEmpty())` 变成 `if (names.isNotEmpty())` | ✅ |
| Merge call chain to 'first' 等（Kotlin，IntelliJ 的 SimplifiableCallChainInspection 的修复，2026-10-28）：光标在调用链上（不在 lambda 里），`xs.filter { … }.first()` → `xs.first { … }`，`firstOrNull` / `last` / `lastOrNull` / `single` / `singleOrNull` / `count` / `any` / `none` 同理，`filter { }.isNotEmpty()` → `any { }`、`filter { }.isEmpty()` → `none { }`，`map { }.filterNotNull()` → `mapNotNull { }`，`map { }.sum()` → `sumOf { }`，`map { }.joinToString()` → `joinToString { }`（2026-10-28 补），`sortedBy { }.first()` → `minBy { }`、`.last()` → `maxBy { }`（`…OrNull` 同理，`sortedByDescending` 反过来）；`xs` 的类型（按声明或推断）是集合、数组、序列或字符串时才提供（Map 的 filter 返回 Map，不提供），`?.` 链不提供；意图设置页里算一项 Merge call chain。Linux 实测：`names.filter { it.length > 3 }.first()` 上 Alt+Enter 得到 `names.first { it.length > 3 }`；光标在调用链最后的 `)` 后面也能用，`names.map { it.length }.sum()` 得到 `names.sumOf { it.length }` | ✅ |
| Remove redundant call（Kotlin，IntelliJ 的 RemoveRedundantCallsOfConversionMethodsInspection 的修复）/ Remove redundant 'toString()' call（Java，RedundantStringOperationInspection 的修复）（2026-10-28）：光标在方法名上，接收者的类型（按声明或推断）已经是转换的目标类型时去掉调用：Kotlin 的 String 上的 `toString()`、Int 上的 `toInt()`，`toLong` / `toShort` / `toByte` / `toDouble` / `toFloat` / `toChar` 同理；Java 的 String 上的 `toString()`。可空的接收者（`toString()` 会得到 "null"）、类型不同时（Long 的 `toInt()`）不提供。意图设置页可关。Linux 实测：`name.toString().length`（`name: String`）上 Alt+Enter 得到 `name.length` | ✅ |
| Replace with indices（Kotlin，IntelliJ 的 ReplaceManualRangeWithIndicesCalls 的修复，2026-10-28）：光标在区间里，`0 until xs.size`、`0..xs.size - 1` → `xs.indices`（字符串用 `length`）；`xs` 的类型（按声明或推断）是集合、数组或字符串时才提供，不从 0 开始、`0..xs.size - 2`、Map、可空类型不提供。意图设置页可关。Linux 实测：`for (i in 0 until names.size)` 上 Alt+Enter 得到 `for (i in names.indices)` | ✅ |
| Replace with 'isNullOrEmpty()'（Kotlin，2026-10-28）：`s == null || s.isEmpty()` → `s.isNullOrEmpty()`，`s != null && s.isNotEmpty()` → `!s.isNullOrEmpty()`，`isBlank` / `isNotBlank` 同理换成 `isNullOrBlank()`；`null == s` 也认，空值检查可以是更长的 `||` / `&&` 的最后一项（`a || s == null || s.isBlank()`）。只在 `s` 是可空的字符串、集合、Map 或数组时提供（Blank 只限字符串），两边不是同一个变量时不提供；Settings › Intentions 可关。Linux 实测：`if (s == null || s.isEmpty()) return`（`s: String?`）光标放在 `isEmpty` 上按 Alt+Enter，列出 Replace with 'isNullOrEmpty()'，选中后变成 `if (s.isNullOrEmpty()) return` | ✅ |
| Replace with 'lastIndex'（Kotlin，2026-10-28）：`xs.size - 1` → `xs.lastIndex`（`xs` 是 List / MutableList / ArrayList 或数组），`s.length - 1` → `s.lastIndex`（字符串）；Set、Map 这类没有 lastIndex 的不提供，可空的不提供；Settings › Intentions 可关。Linux 实测：`val i = xs.size - 1`（`xs: List<Int>`）按 Alt+Enter 出现 Replace with 'lastIndex'，选中后变成 `val i = xs.lastIndex` | ✅ |
| Remove redundant 'String.valueOf()' call（Java，2026-10-28，IntelliJ 的 UnnecessaryCallToStringValueOf）：参数本身就是 String 时 `String.valueOf(s)` → `s`；在和字符串相加的地方（`"n=" + String.valueOf(n)`）也去掉，参数是算式时保留括号（`"n=" + (n + m)`）；`char[]` 参数（转成的是字符内容）、单独的 `String.valueOf(n)`、`Integer.valueOf` 不提供；Settings › Intentions 可关。Linux 实测：`return "car " + String.valueOf(n);` 光标在 `valueOf` 上按 Alt+Enter，选 Remove redundant 'String.valueOf()' call 后变成 `return "car " + n;` | ✅ |
| Replace with 'maxOf' function 等（Kotlin，2026-10-28，IntelliJ 的 ReplaceJavaStaticMethodWithKotlinAnalogInspection）：光标在方法名上，`Math.max(a, b)` → `maxOf(a, b)`（`min` → `minOf`），`Integer.parseInt(s)` → `s.toInt()`（Long / Short / Byte / Double / Float 同理），`String.valueOf(x)`、`Integer.toString(x)` → `x.toString()`（算式加括号，`CharArray` 不提供），`System.out.println(x)` / `print(x)` → `println(x)` / `print(x)`；文件 import 了自己的同名类时不提供；Settings › Intentions 里是一项 Replace Java static method with Kotlin analog。Linux 实测：`val m = Math.max(a, b)` 光标在 `max` 上按 Alt+Enter，选 Replace with 'maxOf' function 后变成 `val m = maxOf(a, b)` | ✅ |
| Merge call chain 补充（2026-10-28）：`xs.sorted().first()` → `xs.min()`（`last` → `max`，`…OrNull` → `minOrNull` / `maxOrNull`，`sortedDescending()` 反过来），`listOf(a, b).filterNotNull()` → `listOfNotNull(a, b)`，`xs.map { … }.toMap()` → `xs.associate { … }`；`sorted()` 后接别的调用（`take` 等）不提供。Linux 实测：`val m = xs.sorted().first()` 按 Alt+Enter 出现 Merge call chain to 'min'，选中后变成 `val m = xs.min()` | ✅ |
| Replace 'substring' call with 'take' call / with 'dropLast' call（Kotlin，2026-10-28，IntelliJ 的 ReplaceSubstringWithTakeInspection、ReplaceSubstringWithDropLastInspection）：光标在 `substring` 上，`s.substring(0, n)` → `s.take(n)`，`s.substring(0, s.length - n)` → `s.dropLast(n)`；`s` 的类型（按声明或推断）是不可空的 String 时才提供，不从 0 开始、只有一个参数、`?.` 不提供；Settings › Intentions 里算一项。Linux 实测：`return s.substring(0, s.length - n)` 光标在 `substring` 上按 Alt+Enter，选 Replace 'substring' call with 'dropLast' call 后变成 `return s.dropLast(n)` | ✅ |
| Convert two comparisons to range check（Kotlin，2026-10-28，IntelliJ 的 ConvertTwoComparisonsToRangeCheckInspection）：光标在 `&&` 条件里，`x >= a && x <= b` → `x in a..b`，`x >= a && x < b` → `x in a until b`；两个比较的顺序和每个比较的左右都可以反过来（`10 >= x && 1 <= x`），边界不是名字、字面量或调用时加括号（`x in lo until (hi + 1)`）。`x` 的类型（按声明或推断）是不可空的 Int / Long / Short / Byte / Char / Double / Float 时才提供，Double / Float 不用 `until`，下界是 `>` 时不提供；Settings › Intentions 可关。Linux 实测：`return x >= 1 && x <= 10`（`x: Int`）按 Alt+Enter 出现 Convert two comparisons to range check，选中后变成 `return x in 1..10` | ✅ |
| Replace 'associate' with 'associateWith' / 'associateBy'（Kotlin，2026-10-28，IntelliJ 的 ReplaceAssociateFunctionInspection）：光标在调用上（不在 lambda 里），`xs.associate { it to f(it) }` → `xs.associateWith { f(it) }`，`xs.associate { f(it) to it }` → `xs.associateBy { f(it) }`，lambda 写了参数（`{ s -> s.length to s }`）时保留；`xs` 的类型（按声明或推断）是集合、数组或序列时才提供，Map、可空、`to` 两边都不是元素本身时不提供；Settings › Intentions 里算一项。Linux 实测：`return names.associate { it to it.length }`（`names: List<String>`）按 Alt+Enter 出现 Replace 'associate' with 'associateWith'，选中后变成 `return names.associateWith { it.length }` | ✅ |
| Replace 'indexOf()' with 'contains()'（Java，2026-10-28，IntelliJ 的 IndexOfReplaceableByContainsInspection）：光标在比较式里，`s.indexOf(x) != -1`（或 `>= 0`、`> -1`）→ `s.contains(x)`，`s.indexOf(x) == -1`（或 `< 0`）→ `!s.contains(x)`；`s` 的类型（按声明或推断）是 String 或 List / ArrayList / LinkedList 时才提供，String 的参数是 `char` / `int`（`contains` 不接受）时不提供，`> 0` 这类不等价的比较不提供；Settings › Intentions 可关。Linux 实测：`return s.indexOf("x") != -1;`（`s: String`）按 Alt+Enter 出现 Replace 'indexOf()' with 'contains()'，选中后变成 `return s.contains("x");` | ✅ |
| Replace 'substring' call with 'substringBefore' call（Kotlin，2026-10-28，IntelliJ 的 ReplaceSubstringWithSubstringBeforeInspection）：接着上面的 take / dropLast，`s.substring(0, s.indexOf(x))` → `s.substringBefore(x)`，`lastIndexOf` → `substringBeforeLast`；`indexOf` 必须是同一个字符串的（`s.substring(0, t.indexOf(x))` 仍然是 take）。Settings › Intentions 里这几个合成一项 Replace 'substring' call with a simpler call。Linux 实测：`return name.substring(0, name.lastIndexOf("."))` 按 Alt+Enter 选 Replace 'substring' call with 'substringBeforeLast' call 后变成 `return name.substringBeforeLast(".")` | ✅ |
| Replace with 'getOrDefault' method call（Java，2026-10-28，IntelliJ 的 Java8MapApiInspection）：光标在条件表达式里，`m.containsKey(k) ? m.get(k) : d`（或 `!m.containsKey(k) ? d : m.get(k)`）→ `m.getOrDefault(k, d)`；`get` 必须是同一个 Map、同一个键，`m` 的类型（按声明或推断）是 Map / HashMap / TreeMap 等时才提供；Settings › Intentions 可关。Linux 实测：`return m.containsKey(k) ? m.get(k) : 0;`（`Map<String, Integer> m`）按 Alt+Enter 出现 Replace with 'getOrDefault' method call，选中后变成 `return m.getOrDefault(k, 0);` | ✅ |
| Replace 'count' with 'size'（Kotlin，2026-10-28，IntelliJ 的 ReplaceCollectionCountWithSizeInspection）：光标在 `count` 上，`xs.count()` → `xs.size`（集合、Map、数组），`s.count()` → `s.length`（字符串）；Iterable、Sequence（`count()` 要遍历）、带 lambda 的 `count { }`、可空的不提供；Settings › Intentions 可关。Linux 实测：`return names.count()`（`names: List<String>`）按 Alt+Enter 出现 Replace 'count' with 'size'，选中后变成 `return names.size` | ✅ |
| Replace with chained 'append()' calls（Java，2026-10-28，IntelliJ 的 StringConcatenationInsideStringBufferAppendInspection）：光标在 `append` 上，`sb.append("a" + x + "b")` → `sb.append("a").append(x).append("b")`，带括号的部分去掉外层括号（`s + (a + b)` → `.append(s).append(a + b)`）；`sb` 的类型（按声明或推断）是 StringBuilder / StringBuffer、`+` 链的第一项是字符串（这样每个 `+` 都是拼接）时才提供，`a + b + s` 这种先做加法的不提供；Settings › Intentions 可关。Linux 实测：`sb.append("car " + n + "!");` 按 Alt+Enter 选中后变成 `sb.append("car ").append(n).append("!");` | ✅ |
| Replace deprecated call（Kotlin，2026-10-28，Kotlin 已废弃的转换函数的快速修复）：光标在方法名上，String 的 `toLowerCase()` / `toUpperCase()` → `lowercase()` / `uppercase()`，Char 的 → `lowercaseChar()` / `uppercaseChar()`，Char 的 `toInt()` → `code`；`?.` 保留；按接收者的类型（声明或推断）区分，Int 的 `toInt()` 这类没废弃的不提供；Settings › Intentions 里算一项。Linux 实测：`return name.toLowerCase()`（`name: String`）按 Alt+Enter 出现 Replace with 'lowercase()'，选中后变成 `return name.lowercase()` | ✅ |
| Replace with 'sort' function 等（Kotlin，2026-10-28，接着 Replace Java static method with Kotlin analog）：`Arrays.sort(a)` → `a.sort()`，`Arrays.fill(a, v)` → `a.fill(v)`，`Arrays.toString(a)` → `a.contentToString()`，`Arrays.hashCode` / `equals` → `contentHashCode` / `contentEquals`，`Arrays.copyOf(a, n)` → `a.copyOf(n)`，`Collections.sort` / `reverse` / `shuffle(xs)` → `xs.sort()` 等；`Arrays.asList` 不提供。顺带修了：文件 `import java.util.Arrays` / `java.lang.Math` 这类 JDK 的类时以前被当成“自己的同名类”而不提供，现在只有非 `java.` 的 import 才算。Linux 实测：`return Arrays.toString(a)`（有 `import java.util.Arrays`）按 Alt+Enter 选 Replace with 'contentToString' function 后变成 `return a.contentToString()` | ✅ |
| Replace 'if' expression with elvis expression / safe access expression（Kotlin，2026-10-29，IntelliJ 的 IfThenToElvisInspection、IfThenToSafeAccessInspection）：光标在 `if` 或条件上，`if (x != null) x else y` → `x ?: y`，`if (x != null) x.f() else null`（或没有 else）→ `x?.f()`，`x == null` 的写法把两个分支反过来，分支带 `{ }` 也行；`y` 是比较、`&&` / `||` 这类优先级比 `?:` 低的表达式时加括号。`x` 是名字、只有一层 `.f` / `.f(…)` 时才提供，`else` 不是 null 的 `x.f()`（`x?.f() ?: y` 在 `f()` 返回 null 时不等价）、`if (x != null) x else null` 不提供；Settings › Intentions 里是两项。Linux 实测：`val shown = if (name != null) name else "anonymous"` 光标在 `if` 上按 Alt+Enter，选 Replace 'if' expression with elvis expression 后变成 `val shown = name ?: "anonymous"` | ✅ |
| Lift return out of 'if' / 'when'、Lift assignment out of 'if' / 'when'（Kotlin，2026-10-29，IntelliJ 的 LiftReturnOrAssignmentOutOfInspection）：光标在 `if` / `when` 或条件上，每个分支最后一句都是带值的 return（或都是给同一个变量的同一种赋值 `=` / `+=` 等）时，`if (c) return a else return b` → `return if (c) a else b`，`if (c) x = a else x = b` → `x = if (c) a else b`；分支带 `{ }` 时只改最后一句，`throw` 分支原样保留；`when` 要有 else，`return@label`、不带值的 return、运算符不同的赋值、本身已在表达式里的 `if` 不提供；Settings › Intentions 里算一项。Linux 实测：`if (score >= 90) return "A" else return "B"` 按 Alt+Enter 选 Lift return out of 'if' 后变成 `return if (score >= 90) "A" else "B"` | ✅ |
| Remove curly braces、Insert curly braces around variable（Kotlin，2026-10-29，IntelliJ 的 RemoveCurlyBracesFromTemplateIntention 和反向的意图）：光标在字符串模板的 `${name}` 上（`${`、名字或 `}`），`"${name}"` → `"$name"`；光标在 `$name` 上反过来加上花括号。`}` 后紧跟字母、数字或 `_`（`"${x}_"`）、括号里不是单个名字（`${x.length}`）、反引号名字时不提供去掉；Settings › Intentions 里是两项。Linux 实测：`"Hello, ${name}!"` 光标在 `name` 上按 Alt+Enter，选 Remove curly braces 后变成 `"Hello, $name!"` | ✅ |
| Replace with 'putIfAbsent' / 'computeIfAbsent' method call（Java，2026-10-29，IntelliJ 的 Java8MapApiInspection）：光标在 `if` 或条件上，`if (!m.containsKey(k)) m.put(k, v);`（分支带不带 `{ }` 都行）→ `m.putIfAbsent(k, v);`；`v` 是 `new …`、数组创建或方法调用时 → `m.computeIfAbsent(k, k -> v);`，lambda 参数名避开方法里已用的名字（`k` → `key` → `mapKey`）。`put` 必须是同一个 Map、同一个键，`m` 的类型（按声明或推断）是 Map / HashMap / TreeMap 等时才提供，有 else、没取反的不提供；Settings › Intentions 里算一项。Linux 实测：`if (!byMake.containsKey(make)) { byMake.put(make, new ArrayList<>()); }`（`Map<String, List<String>> byMake`）在 `if` 上按 Alt+Enter 选 Replace with 'computeIfAbsent' method call 后变成 `byMake.computeIfAbsent(make, k -> new ArrayList<>());` | ✅ |
| Replace with lambda（Java，IntelliJ 的 AnonymousCanBeLambdaInspection，2026-11-08）：光标在 `new View.OnClickListener()` 上，匿名类只有一个方法、没有字段，类型是函数式接口时换成 lambda：`v -> show(v)`；方法体只有一个 `return x;` 或一条表达式语句时写成表达式 lambda，否则保留块并按 lambda 所在行缩进。函数式接口按索引里的声明判断（Java 接口只有一个抽象方法、不算 default / static 和 equals / hashCode / toString；Kotlin 要 `fun interface`；继承别的接口时说不清，不提供），没有源码时认 JDK / Android SDK 常见的 Runnable、Comparator、OnClickListener 等。用到 `this` / `super`、参数和外层方法的局部变量重名时不提供。代码：`src/index/lambdas.rs` | ✅ |
| Replace lambda with method reference（Java，IntelliJ 的 LambdaCanBeMethodReferenceInspection，2026-11-08）：`s -> System.out.println(s)` → `System.out::println`，`x -> foo(x)` → `this::foo`（foo 是本类的 static 方法时 `A::foo`，静态上下文里调实例方法不提供），`x -> new Item(x)` → `Item::new`，`(String s) -> s.trim()` → `String::trim`（参数写了类型时）；接收者里调用了方法或用到参数时不提供 | ✅ |
| Convert lambda to reference（Kotlin，IntelliJ 的 ConvertLambdaToReferenceIntention，2026-11-08）：`xs.map { it.name }` → `xs.map(User::name)`，元素类型按接收者的类型推断（集合、数组、序列的 map / filter / forEach / sortedBy 等 40 个函数）；`{ u: User -> u.name }` → `User::name`；`{ x -> show(x) }` → `::show`（本类成员是 `this::show`，只认本文件和本类里声明的函数）；尾随 lambda 移进括号（`f(a) { … }` → `f(a, ::g)`）。元素类型带泛型或可空时不提供 | ✅ |
| Convert reference to lambda（Kotlin，IntelliJ 的 ConvertReferenceToLambdaIntention，2026-11-08）：`User::name` → `{ it.name }`（`User` 里声明的是函数时写 `{ it.age() }`，有参数的成员函数写 `{ user, other -> user.greet(other) }`；找不到声明时按属性写，常用的标准库函数 `trim`、`toInt` 等按函数写）、`::show` / `this::show` → `{ show(it) }`（多个参数写 `{ a, b -> show(a, b) }`）、`::Item` → `{ Item(it) }`（按主构造函数的参数，有次构造函数时不提供）；作为最后一个实参时 lambda 移到括号外（`xs.map(User::name)` → `xs.map { it.name }`、`f(1, ::show)` → `f(1) { show(it) }`）。声明来自本文件、本类和索引。`obj::run` 这种绑定引用不提供。Linux 实测：`xs.map(User::name)` 上 Alt+Enter 选它得到 `xs.map { it.name }` | ✅ |
| Replace method reference with lambda（Java，IntelliJ 的 MethodRefCanBeReplacedWithLambdaInspection，2026-11-08）：`System.out::println` → `x -> System.out.println(x)`、`this::show` → `line -> show(line)`、`Item::new` → `name -> new Item(name)`、`Item::of` → `(name, n) -> Item.of(name, n)`、`String::trim` → `s -> s.trim()`、`Integer::parseInt` → `s -> Integer.parseInt(s)`（本类的静态方法不加类名）；参数名取方法声明里的（本文件或索引，JDK 常用方法内置），和所在方法里的名字重复时加数字（`s1`）；重载的参数个数不同、`b::run` 这种变量接收者不提供。Linux 实测：`xs.forEach(System.out::println)` 上 Alt+Enter 选它得到 `xs.forEach(x -> System.out.println(x))` | ✅ |
| Kotlin 作用域函数互转（2026-11-08，IntelliJ 的 ConvertScopeFunctionToReceiver / ConvertScopeFunctionToParameter，光标在函数名上）：Convert to 'run' / 'apply'：`u.let { it.greet(it.name) }` → `u.run { greet(name) }`、`u.also { it.age = 3 }` → `u.apply { age = 3 }`，单独的 `it` 和 `"$it"` 变成 `this`，显式参数 `{ user -> … }` 一起去掉，所在函数里有同名的局部变量或参数时保留 `this.name`；lambda 里已用 `this`、嵌套 lambda 用到参数、`it?.x` 时不提供。Convert to 'let' / 'also'：反过来，`this` 变 `it`，接收者类型的成员（来自类的声明：属性、函数、主构造函数的 `val` / `var`）前加 `it.`，字符串模板里 `"$name"` 写成 `"${it.name}"`，同名局部变量不加；接收者类型找不到、lambda 里已有 `it`、嵌套 lambda 用到接收者时不提供。两对返回值不变（let↔run、also↔apply）。设置里分 Convert scope function to receiver / to parameter 两项。Linux 实测：`u.let { it.greet(it.name) }` 上 Alt+Enter 选 Convert to 'run' 得到 `u.run { greet(name) }`；`u.apply { age = age + 1 }` 选 Convert to 'also' 得到 `u.also { it.age = it.age + 1 }` | ✅ |
| Kotlin `with` 和作用域函数互转（Convert to 'with' / 'run' / 'let'） | ✅（照 IntelliJ 的 runToWith / withToRun / letToWith / withToLet：`u.run { … }` ↔ `with(u) { … }`；`u.let { it.name }` 还可转成 `with(u) { name }`；`with(u) { name }` 转 `u.let { it.name }`（要知道 u 的类型）；`with(a + b)` 转成 `(a + b).run`；`u?.let` / `u?.run` 不转 `with`。Linux Xvfb 实测） |
| Kotlin 简化库函数调用（SimplifiableCallInspection 的修复） | ✅（`xs.filter { it is T }`、`xs.mapNotNull { it as? T }` → `xs.filterIsInstance<T>()`，`xs.filter { it != null }`（含 `null != it`、`!==`、具名参数）→ `xs.filterNotNull()`，`xs.flatMap { it }` → `xs.flatten()`（要知道元素是集合）；标题照 IntelliJ “Convert 'filter' call to 'filterIsInstance<String>()'”；Map 上的 filter、`!is` 不转。不做：IntelliJ 用类型判断 `is T` 与元素类型不相交 / 是父类型时不提示。Linux Xvfb 实测） |
| Kotlin Specify explicit lambda signature / Remove explicit lambda parameter types | ✅（光标在 lambda 的大括号或参数上；类型从 lambda 传给的调用推出：集合函数（forEach、map、filter、any、first、groupBy、sumOf… 取元素类型，forEachIndexed / mapIndexed 等是 `Int` 加元素类型）和 let / also / takeIf / takeUnless（取接收者类型，`?.` 去掉可空），`{ it.name }` → `{ it: User -> it.name }`，`{ (a, b) -> }` → `{ (a, b): Pair<…> -> }`；不做 IntelliJ 的返回类型和接收者类型、任意函数的参数类型。去掉类型是纯语法的。Linux Xvfb 实测） |
| Java Replace lambda with anonymous class | ✅（光标在 lambda 的参数或箭头上；函数式接口取自 lambda 赋给的声明类型（局部变量、字段、方法返回值）；方法签名来自常用 JDK 接口表（Runnable、Callable、Comparator、Supplier、Consumer、Function、Predicate、UnaryOperator、BinaryOperator、BiFunction 等、View.OnClickListener）或索引找到的项目接口声明，类型参数按声明里的类型实参替换（`? super T` 取 T）；表达式体变成 `return …;`（void 方法是语句），块体缩进对齐；用了 this / super 时不提供。不做：作为方法参数传入的 lambda（要解析重载）。Linux Xvfb 实测） |

Linux 实测（Xvfb，2026-10-24）：`util/Text.kt` 里有 `fun greet(name: String)` 和 `fun String.shout()`，`other/Greet.kt` 里还有一个 `greet`；Main.kt 里 `s.shout()`（`val s: String`）上 Alt+Enter 出现 “Import extension function 'String.shout'”，回车后插入 `import com.example.util.shout`；`greet("a")` 上出现 “Import function 'greet'”，回车弹出 “Imports” 两项，选 `com.example.util.greet` 后插入对应的 import；导入后再按 Alt+Enter 不再提供。

Linux 实测（Xvfb，2026-10-27）：Java 工程 `util/Text.java` 有 `static greet(String)` 和 `static twice(int)`，`util/Nums.java` 有 `static twice(long)`；Main.java 的 `greet("a")` 上 Alt+Enter 出现 “Import static method 'com.example.util.Text.greet'”，回车后在 `import java.util.List;` 下空一行插入 `import static com.example.util.Text.greet;`；`twice()`（没有实参，两个都对不上）回车弹出 “Method to Import” 两项，选 `Text.twice` 后插在上一条 static import 下面。

Linux 实测（Xvfb，2026-10-27）：`util/Log.kt` 里 `object Log { fun info(msg: String) }`，Main.kt 的 `info("hello")` 上 Alt+Enter 出现 “Import function 'info'”，回车后插入 `import com.example.util.Log.info`。

Linux 实测（Xvfb，2026-10-27）：Java 工程 Main.java 里输入 `Nums x = null;` 后，`Nums` 上方出现 “Import class... com.example.util.Nums?  Alt+Enter”，按 Alt+Enter 插入 `import com.example.util.Nums;`；输入 `Shape sh = null;` 出现提示，Esc 关掉后光标上下移动回来不再出现。

Linux 实测（Xvfb，`ip` 工程 Main.kt，2026-10-23）：`"total " + cart.total(1.0, 2) + "!"` 上 Alt+Enter → Convert concatenation to template 得到 `"total ${cart.total(1.0, 2)}!"`；`cart.total(10.0, 3)` 括号里 → Add names to call arguments 得到 `cart.total(price = 10.0, count = 3)`（`total` 声明在 Cart.kt）；`val cart = Cart(0.2)` 的 `cart` 上 → Specify type explicitly 得到 `val cart: Cart = Cart(0.2)`。

Linux 实测（Xvfb）：`com.example.a.Item` 和 `com.example.b.Item` 两个同名类，光标在 `Item()` 上 Alt+Enter 出现 “Import class 'Item'”，回车后弹出 “Class to Import” 两项，选第二个后插入 `import com.example.b.Item`；`if (n > 1) println(n)` 上 Alt+Enter → “Add braces to 'if' statement” 变为三行块；`fun price(n: Int): Int = n * 2` 上 → “Convert to block body” 变为 `return n * 2` 的块体。

## 36. Override / Implement Methods（2026-10-16）

IntelliJ 的 Code › Override Methods（Ctrl+O）和 Implement Methods（Ctrl+I，macOS 同为 ⌃O / ⌃I），Kotlin / Java；Generate（Alt+Insert）弹窗末尾也有 “Override Methods…” / “Implement Methods…”，Find Action 里也能找到。代码：`src/domain/overrides.rs`（类头的父类型和类型实参、成员能否覆盖 / 是否抽象、按 IntelliJ 模板生成）、`src/index/overrides.rs`（沿继承层级收集成员）、`src/ui/file_editor/overrides.rs`。

| 功能 | 状态 |
|---|---|
| 收集：从光标所在类的类头读父类型（Kotlin `:` 后、Java `extends` / `implements`），在项目和外部库源码里沿继承层级逐层找（近的优先，所以中间类已经覆盖的接口方法不再算抽象），类型参数换成实参（`Base<Int>` 里的 `accept(item: T)` 显示为 `accept(item: Int)`），最后加上 Kotlin `Any` / Java `Object` 的 equals、hashCode、toString（Java 还有 clone）；类里已有的同名成员不列 | ✅ |
| 规则：Kotlin 类成员默认 final，只有 `open` / `abstract` / `override` 和接口成员可覆盖，接口里没有函数体（或属性没有初始值）的是抽象的；Java 排除 `private` / `static` / `final`，接口里非 `default` 的是抽象的；Implement 只列抽象成员，Override 只列有实现的 | ✅ |
| 选择对话框：Kotlin “Implement Members” / “Override Members”，Java “Select Methods to Implement” / “Select Methods to Override”；每项显示签名（Kotlin `area(scale: Double): Double`、Java `compute(int, String):int`）和所属类，Implement 默认全选、Override 默认不选，Select All / Select None；没有可选时提示 “No members to implement have been found” 等 | ✅ |
| 生成（IntelliJ 默认模板）：Kotlin 抽象成员 `override fun …` 里写 `TODO("Not yet implemented")`，有实现的写 `return super.f(…)`（Unit 不写 `return`，vararg 传 `*xs`），属性生成 `override val x: T` + `get() = …`（var 还有 `set(value)`），去掉参数默认值，保留 `suspend` / `operator` / `protected` 等修饰；Java 加 `@Override`，接口方法为 `public`，抽象的返回默认值（`return 0;` / `false` / `null`，void 为空），有实现的 `return super.f(…);`，保留 `throws`；插在光标所在成员之后，一次可撤销的编辑 | ✅ |
| 重载区分：已有成员按名字和参数类型比较（`a.b.C` 与 `C` 视为同一类型，参数名不算），类里已覆盖 `f(x: Int)` 时 `f(s: String)` 仍在列表里 | ✅ |
| Kotlin `super<Interface>` 限定：类有多个直接超类型时，调用直接超类型的成员写成 `super<Base>.f(s)` / `super<Greeter>.hello()`（同名成员来自多个超类型时不写会编译不过） | ✅ |
| Java 的 Insert @Override 选项（对话框列表下方，默认勾选） | ✅ |
| 顺带修正：超类型同名时（如两个文件里都有 `Base`），以前取索引里的第一个，可能列出别人的成员；现在依次优先同一文件、同一目录（同包），父类的父类从声明它的文件出发找 | ✅ |
| 签名里类型的 import：生成的签名用到的类（参数、返回值、`throws`）按超类型所在文件的 import 或它的包找到全名，当前文件看不到的（不同包、没导入、不是 `.*` 或默认导入）就在同一次编辑里加上 import；类型参数换成的实参来自当前类，不另外导入。代码：`ov::type_names`、`index::overrides::qualified_name` | ✅ |
| Copy JavaDoc 选项（Kotlin / Java 对话框都有，默认不勾）：勾上后把超类型成员上方的 `/** … */` 文档注释（跳过注解）复制到生成的成员前面 | ✅ |
| 按类分组：对话框按所属类分组，每组一个带类图标的标题行，成员缩进列在下面，近的类在前 | ✅ |
| Java 接口默认方法的 `Shape.super.f()` 写法：覆盖从直接实现（或 `extends`）的接口来的默认方法时调用写成 `Shape.super.name()`（Java 里 `super.f()` 只指父类）；经另一个接口继承来的写成那个直接接口 `Round.super.name()`；经父类继承来的仍写 `super.name()` | ✅ |
| 对话框工具栏的 Sort Alphabetically / Show Classes 开关（IntelliJ MemberChooser）：排序时按名字排（分组时组内排），关掉 Show Classes 时去掉类标题行、所有成员平铺；两个开关记住上次的状态（这次运行内），默认不排序、显示类 | ✅ |

Linux 实测（Xvfb，2026-10-27）：Java `interface Shape { default String name() … }`，`class Circle implements Shape` 里 Ctrl+O 勾 `name():String` 和 `toString():String`，生成 `return Shape.super.name();` 和 `return super.toString();`。

Linux 实测（Xvfb，2026-10-27）：Ctrl+O 对话框点 Sort Alphabetically 后 Object 组内变成 clone、equals、hashCode、toString；再关掉 Show Classes，五个方法平铺按名字排列；Esc 关掉再按 Ctrl+O，仍是排序、平铺。

Linux 实测（Xvfb，2026-10-25）：`lib/Shape.kt`（import 了 `com.example.model.Item`，`area` 上有多行 KDoc，`accept(item: Item)` 上有单行 KDoc）、`app/Circle.kt` 里 `class Circle : Shape`；Ctrl+I 弹出 “Implement Members”，列表按类分组（标题行 Shape，下面两项缩进），勾上 Copy JavaDoc 确定后，两段文档注释和成员一起生成，同时插入 `import com.example.model.Item`。Java `DiskStore implements Store`（`Item load(String key) throws IOException`）上 Ctrl+I，下方有 Copy JavaDoc 和 Insert @Override，确定后加上 `com.example.model.Item` 和 `java.io.IOException` 两个 import；Ctrl+Z 一次全部撤销。

Linux 实测（Xvfb）：接口 `Shape`（`val label`、`fun area(scale: Double = 1.0)`、有默认实现的 `describe()`）、抽象类 `Base<T> : Shape`（`abstract fun accept(item: T)`、`open fun reset()`）、`class Circle : Base<Int>()`；在 Circle 里 Ctrl+I 列出 `accept(item: Int) Base`、`label: String Shape`、`area(scale: Double): Double Shape` 且全选，确定后生成三段 `TODO("Not yet implemented")`；Ctrl+O 列出 `reset()`、`describe()`、`equals`、`hashCode`、`toString`，选 describe 和 toString 后生成 `return super.describe()` / `return super.toString()`。

## 37. 语言服务器：语义 Rename 与 Alt+Enter 代码操作（2026-10-16）

装了语言服务器的语言（Kotlin 的 JetBrains `kotlin-lsp`、Java 的 `jdtls`、Rust 的 `rust-analyzer` 等，按 Settings 里的 Language Servers 配置，默认在 PATH 上找到就用；可关闭或改命令）在跳转 / Find Usages / 悬停之外，补上了需要类型信息的两项。代码：`src/index/lsp.rs`（rename、codeAction、codeAction/resolve、executeCommand、workspace/applyEdit、publishDiagnostics）、`src/index/service.rs`（`server_references`、`code_actions`）、`src/ui/file_editor/fixes.rs`。

| 功能 | 状态 |
|---|---|
| Rename（Shift+F6）语义化：有语言服务器时，对话框里的代码出现位置改用服务器的 `textDocument/references`（只列这个符号，不再整词匹配同名的其他符号），注释和字符串里的仍由索引给出供勾选；服务器还在索引时最多等 20 秒；没有服务器时照旧按索引整词匹配 | ✅ |
| Alt+Enter 加入服务器的代码操作：先显示编辑器自己的修复和意图，服务器的 `textDocument/codeAction`（快速修复、重构）返回后追加到列表（原本没有项时直接弹出）；服务器标记的首选修复和 quickfix 排在前面；请求带上服务器发布的该行诊断 | ✅ |
| 应用：操作自带的编辑、`codeAction/resolve` 后的编辑、或执行其命令时服务器通过 `workspace/applyEdit` 发来的编辑；当前文件作为一次可撤销的编辑（光标随之移动），其他文件写盘后重新加载、重新索引 | ✅ |
| 服务器诊断显示在编辑器和 Problems 里：打开文件时把文本发给该语言的服务器（第一次用时在后台启动），之后每次编辑都同步（`didOpen` / `didChange`）；服务器任何时候发来的 `publishDiagnostics`（索引完成后、保存后的构建检查）都会更新编辑器的波浪线和悬停提示，以及 Problems 的 File 页；只显示错误和警告（信息和提示 IntelliJ 不标），UTF-16 列换算成字符列；服务器为这个文件发布过诊断后，就用它代替 tree-sitter 的语法错误，避免重复。代码：`index::lsp::parse_diagnostics` / `published_diagnostics`、`CodeIndex::server_diagnostics`、`domain::diagnostics::from_server`、`ui/file_editor/problems.rs` 的 `watch_server` | ✅ |
| 补全改用服务器（2026-10-25）：有该语言的服务器在运行时，自动弹出和 Ctrl+Space 的候选来自 `textDocument/completion`（`x.` 后按 `.` 触发），1.5 秒内没回答、服务器还没启动或没装时照旧用索引；照 IntelliJ 的匹配规则过滤（驼峰），匹配程度相同时按服务器的 sortText（局部变量、成员在前，需要 import 的在后），标签和过滤文本不同的派生项（rust-analyzer 的 `iter().le`）放最后，同名同签名的重复项（`Vec` 和 slice 的 `len`）只留一个；函数插入 `name()` 光标在括号里（后面已有 `(` 时只补名字），服务器发来的 snippet 去掉占位符、光标放在第一个占位处；右侧显示类型或模块；条目自带的 `additionalTextEdits`（pyright 的 `from typing import …`）随插入一起应用，没带的在选中后 `completionItem/resolve` 再补上（rust-analyzer 的 `use std::collections::HashMap;`）；live template 照旧排在其中。代码：`index::lsp::parse_completions` / `LspClient::completion` / `resolve_completion`、`CodeIndex::server_completions`、`domain::completion::order_server` / `plain_snippet`、`ui/completion.rs` 的 `server_items` | ✅ |
| Code › Optimize Imports（Ctrl+Alt+O）走服务器（2026-10-26）：Java / Kotlin 照旧用内置的（第 25 节，不需要服务器）；其他语言向该语言的服务器要整个文件的 `source.organizeImports` 代码操作（服务器还没启动时最多等 10 秒），把它对当前文件的编辑作为一次可撤销的编辑应用，提示 “Imports optimized”；服务器能整理但没给出操作（已经整理好）时提示 “Unused imports not found”；服务器在 initialize 里列出的 codeActionKinds 不含它时（rust-analyzer、pyright）提示 “The language server can't optimize imports”。代码：`LspClient::organize_imports` / `offers`、`CodeIndex::organize_imports`、`ui/file_editor/fixes.rs` 的 `server_optimize_imports` | ✅ |
| Problems 的 Project Errors 列出服务器的诊断（2026-10-27）：运行中的语言服务器为项目里任何文件（打开的或没打开的，如 gopls 对同一个包里其他文件、rust-analyzer 保存后的 cargo check）发布的错误和警告，跟最近构建 / 编译的问题一起列出；每秒看一次服务器的诊断计数，变了就在后台重新读（列号按磁盘上的文本换算），文件修好后服务器发来空列表时随之消失；同一文件同一行同样消息的编译器问题和服务器问题只列一次；项目外的文件不列。代码：`LspClient::all_published`、`LspManager::diagnostics_revision` / `all_diagnostics`、`CodeIndex::read_server_problems`（`IndexEvent::ServerProblems`）、`CompileService::set_server_problems`、`domain::diagnostics::merge_files` | ✅ |
| 服务器的 workspace edit 新建 / 重命名 / 删除文件（2026-10-27）：客户端声明 `resourceOperations: create / rename / delete`，Alt+Enter 的服务器操作（及其命令经 `workspace/applyEdit` 发来的编辑）按服务器给的顺序执行：新建文件（需要时建目录）、重命名（目标已存在时按 overwrite / ignoreIfExists 处理，否则报错并停下）、删除，以及之后对新文件的编辑；被重命名的文件打开着时标签页跟到新路径（保留未保存的内容和光标），其他文件重新加载并重新索引。代码：`index::lsp::FileOp` / `apply_file_op`、`parse_workspace_edit`、`ui/file_editor/fixes.rs` 的 `apply_server_action`、`FileEditorEvent::FilesMoved` | ✅ |
| Project 窗口对目录 Optimize Imports（Ctrl+Alt+O）走服务器（2026-10-27）：确认框改问 “Optimize imports in the source files in …?”；Java / Kotlin 文件照旧内置整理，其余配置了语言服务器的文件（Go、Rust、TypeScript、Python…）逐个向服务器要 `source.organizeImports`，打开着的文件改在编辑器里（可撤销），其余写盘，只在文本没被改过时才应用；某种语言的服务器不能整理或没启动时，第一个文件之后跳过这种语言，另弹一条 “Go files skipped: …” 提示；最后照旧提示改了几个文件。代码：`usecase::clean_up_files::targets` 的 `by_server`、`ui/workspace/files.rs` 的 `clean_up_files` | ✅ |
| Java / Kotlin 以外的文件里 Extract Function（Ctrl+Alt+M）、Introduce Variable（Ctrl+Alt+V）/ Constant（Ctrl+Alt+C）、Inline（Ctrl+Alt+N）走服务器（2026-10-27）：向该语言的服务器要选区（没有选区时光标处）的代码操作，按 kind（`refactor.extract.function` / `.variable` / `.constant`、`refactor.inline`）或标题（rust-analyzer 的 “Extract into function”、“Inline call”）挑出对应的那种；只有一个时直接应用，多个时在光标处弹出列表选；服务器没有时提示 “Cannot perform refactoring. The language server offers none here”，没装服务器时提示 “No language server for this file”。提取后不像 IntelliJ 那样先弹名字对话框，而是把光标放到服务器起的名字上（替换选区的那处编辑里新出现的名字，没有新名字时取它的第一个名字），直接打开 Rename 对话框改名（语义 Rename，见上）。顺带修了局部变量解析：`let area = area(w)` 里初始值中的 `area` 不再算作这个变量（Rename 不再把函数调用列进变量的出现处）。代码：`index::lsp::ServerRefactor`、`ui/file_editor/fixes.rs` 的 `server_refactor` / `introduced_name`、`index/locals.rs` 的 `in_own_value` | ✅ |

Kotlin 说明：Junction 默认不常驻 Kotlin 语言服务（省 1–2 GB 内存）；要语义 Rename 和类型相关的快速修复，安装 JetBrains 的 kotlin-lsp（github.com/Kotlin/kotlin-lsp，或 VS Code / Open VSX 上 “Kotlin by JetBrains” 扩展的 server-bundle.json 里给出的 kotlin-server 压缩包）并让 `kotlin-lsp` 或新版的启动器 `intellij-server`（压缩包里的 `bin/intellij-server`，`kotlin-lsp.sh` 已标为弃用）在 PATH 上，或在 Settings 的 Language Servers 里填它的启动命令。kotlin-lsp 先用 Gradle 导入工程（首次约 40 秒，要能下载 Gradle 和插件），导入前只认得当前文件，Rename 和快速修复会不完整；导入失败（如 AGP 插件下载不到）时文件不在任何模块里，没有诊断也没有 Import 修复。

Linux 实测（Xvfb，kotlin-server 263.6379.0）：Kotlin/JVM Gradle 工程里 `val item = Item()`（`demo.a.Item` 和 `demo.b.Item` 两个同名类）上 Alt+Enter，在编辑器自己的 “Import class 'Item'” 之后列出服务器的 “Remove invocation”、“Import class 'Item' → demo.a.Item” / “→ demo.b.Item”、“Extract to local variable”、“Organize imports”，选 demo.b 后文件加上 `import demo.b.Item`；Shift+F6 重命名 `Shop.price` 为 `cost`，对话框列出 3 处（声明、`price(n)`、`Shop().price(3)`），`Other` 里的同名方法 `price()` 及其调用不在其中（整词匹配会列出 5 处），应用后只改这 3 处。

Linux 实测（Xvfb，rust-analyzer 1.97）：Rust 项目里 Shift+F6 重命名函数 `compute`，对话框列出 main.rs 两处和 util.rs 的 `super::compute(x)`，而 util.rs 里另一个函数的同名参数 `compute` 没有列入（整词匹配会列入）；`BTreeMap::new()` 上 Alt+Enter 出现服务器的 “Import `std::collections::BTreeMap`” / “Qualify as …”，回车后文件顶部加上 `use std::collections::BTreeMap;`；`compute(2)` 的 `2` 上出现 “Extract into variable” 等重构，选中后（经 codeAction/resolve）生成 `let x = 2;` 并替换。

Linux 实测（Xvfb，文件操作，rust-analyzer，2026-10-27）：`main.rs` 里 `mod shapes { pub fn area… }` 的 `shapes` 上 Alt+Enter 选 “Extract module to file”，生成 `src/shapes.rs`（内容是原来的函数），main.rs 里变成 `mod shapes;`；打开 `util.rs` 全选后 Alt+Enter 选 “Convert util.rs to util/mod.rs”，文件移到 `src/util/mod.rs`，标签页随之变成 mod.rs，项目树里出现 util 目录。

Linux 实测（Xvfb，Project Errors，gopls，2026-10-27）：Go 模块里只打开 `main.go`（调用 `double(2)`），没打开的 `util.go` 里 `return n * "2"`；几秒后 Problems 的 Project Errors 显示 1，列出 util.go 的 “invalid operation: n * "2" (mismatched types int and untyped string) :4”，双击打开 util.go 并跳到第 4 行；改成 `n * 2` 保存后该项消失，显示 “No errors found by the latest build”。

Linux 实测（Xvfb，Optimize Imports，gopls，2026-10-26）：`main.go` 的 `import ( "strings" "fmt" "os" )` 里 `os` 没用，Ctrl+Alt+O 后变成 `"fmt"`、`"strings"` 两行，提示 “Imports optimized”，一次 Ctrl+Z 恢复原样；整理后再按提示 “Unused imports not found”；Rust 文件（rust-analyzer）上提示 “The language server can't optimize imports”。

Linux 实测（Xvfb，服务器重构，rust-analyzer，2026-10-27）：`let area = width * width + 1;` 选中 `width * width + 1` 按 Ctrl+Alt+M，生成 `fn area(width: i32) -> i32`、原处变成 `area(width)`，随即弹出 “Rename Function 'area'”，列出调用和声明两处，改成 `compute_area` 后两处一起改名；在新函数里选中 `width * width` 按 Ctrl+Alt+V，生成 `let var_name = width * width;`，弹出 “Rename Variable 'var_name'”，改成 `squared`；光标在 `squared` 上按 Ctrl+Alt+N 内联回 `width * width + 1`；光标在调用 `compute_area(width)` 上按 Ctrl+Alt+N 把函数体内联到调用处。`println!` 里用到的变量 rust-analyzer 不给内联，提示 “The language server offers none here”。

Linux 实测（Xvfb，对目录 Optimize Imports，gopls + rust-analyzer，2026-10-27）：工程里 `pkg/a.go`（没打开，`os` 没用、顺序乱）、`pkg/b.go`（打开着，`io` 没用）、`pkg/c.go`（已整理好）和 `src/main.rs`；选中工程根按 Ctrl+Alt+O，确认框问 “Optimize imports in the source files in the project?”，Run 后 a.go 在磁盘上变成 `"fmt"`、`"strings"`，b.go 在编辑器里删掉 `"io"`（未保存），c.go 不动；提示 “2 files changed” 和 “Rust files skipped: The language server can't optimize imports”。

Linux 实测（Xvfb，补全，2026-10-25）：pyright 下 `print(os.)` 里 Ctrl+Space 列出 `os` 模块的成员，输入 `ge` 后是 `get_blocking()`、`getcwd()` 等，选 `getcwd` 得到 `os.getcwd()` 且光标在括号里；空行输入 `OrderedD` 选 `OrderedDict`（typing）后文件第二行加上 `from typing import OrderedDict`；输入 `pr` 时局部变量 `price` 排在 `print()`、`property` 之前。rust-analyzer 下 `let m = HashM` 选 `HashMap` 后文件顶部加上 `use std::collections::HashMap;`；`v.le`（`v` 是 `Vec`）列出 `le()`、`leak()`、`len()`，`iter().le`、`iter().len` 在最后，`len()` 只出现一次。

Linux 实测（Xvfb，pyright-langserver，2026-10-25）：打开 main.py 后几秒内，`print(greet(42))` 的 `42` 和 `print(undefined_name)` 的 `undefined_name` 出现红色波浪线，Problems 的 File 页列出 “Argument of type "Literal[42]" cannot be assigned to parameter "name" …” 和 “"undefined_name" is not defined” 两项；把 `42` 改成 `"x"` 后第一项的波浪线随即消失。

## 38. Debugger：Evaluate Expression 对话框与 Breakpoints 对话框（2026-10-16）

照 IntelliJ 的 `XDebuggerEvaluationDialog` 和 `BreakpointsDialog`。代码：`src/ui/evaluate_dialog.rs`、`src/ui/breakpoints_dialog.rs`、`src/domain/expression.rs`（`expression_at`）、`src/ui/debug_service.rs`（`evaluate_task`、`children_task`、`all_breakpoints`、`remove_breakpoint`、`show_source`）；变量树的行由 `debug_view::var_row` 共用。

| 功能 | 状态 |
|---|---|
| Evaluate（Alt+F8，暂停时在编辑器里；或 Debug 工具栏的计算器按钮，带上求值输入框里的内容）：表达式框预填选中文本，没有选中时取光标处的表达式（IntelliJ 的 `getExpressionRangeAtOffset`：`point.x` 在 `x` 上取整个限定引用，`list.get(i)` 在 `get` 上取整个调用连同参数，`a[2].length`、`user?.name` 同理；关键字和数字上不预填） | ✅ |
| Evaluate（Enter 或按钮）在当前帧求值，对话框保持打开；Result 里是 `result = {ArrayList@445} size = 3` 这样的树，对象 / 数组 / 集合可逐层展开，错误显示为红字（“Cannot find local variable 'nope'”）；未暂停时提示 “The debugger is not paused” | ✅ |
| 历史（时钟按钮）：本次运行求值过的表达式，最新的在前，最多 20 条，点选填回；Add to Watches 把表达式加进 Debug 窗口的 Watches | ✅ |
| Breakpoints（Ctrl+Shift+F8 / ⇧⌘F8，Run › View Breakpoints…，或断点弹窗里的 “More (Ctrl+Shift+F8)”，后者选中该断点）：左边按语言分组（Java / Kotlin Line Breakpoints）列出所有行断点，每项有启用复选框、和编辑器 gutter 一致的图标（红 / 黄日志断点、禁用空心、已验证打勾）、`CalcTest.java:34` 和该行源码 | ✅ |
| 右边是选中断点的属性：Enabled、Suspend execution、Condition、Log（“Breakpoint hit” message、Stack trace、Evaluate and log），勾选立即生效，文本在离开输入框或回车时生效，运行中的调试会话同步更新；工具栏 − 删除（选中下一个）；View Source 或双击打开该行 | ✅ |
| Java Exception Breakpoints（2026-10-16）：Breakpoints 对话框里的 “Java Exception Breakpoints” 组，固定有 IntelliJ 默认关闭的 “Any exception”；+ 输入异常类全名添加（如 `java.lang.IllegalStateException`，含其子类）；属性 Enabled 和 Notifications（Caught exception / Uncaught exception）；存到 `exception-breakpoints.json`，运行中的会话同步。JDWP 用 `EventRequest.Set`（EXCEPTION，`ExceptionOnly` 修饰符）；类还没加载时等它的 ClassPrepare 再设。停下时 Debug 窗口标题旁显示 “Exception 'java.lang.IllegalStateException' occurred”（未被捕获时 “was not caught”），控制台也记一行；照 IntelliJ 的 `JavaStackFrame.createExceptionNodes`，顶层帧的 Variables 第一项是抛出的异常 `Exception = {IllegalStateException@408} "java.lang.IllegalStateException: boom"`，可展开 | ✅ |
| 断点跟随编辑（2026-10-16）：增删行的编辑按前后文本的逐行 diff（`debugger::follow_lines`）移动断点：不变的行保持，被改或删的行移到改动起点，移走后在别处原样出现的行跟过去（Extract Method 后断点随代码进新方法，Ctrl+Z 后回原处），同一行重复的只留一个。实测：CalcTest 第 34 行断点在提取后到第 39 行（新方法里同一句），撤销后回到第 34 行 | ✅ |
| 表达式框的代码补全和多行代码片段（2026-10-29）：表达式框是代码编辑器，语言随暂停的文件；补全把表达式当作写在暂停行开头（`FragmentCompletion`），所以列出那里可见的局部变量、字段和成员（`calc.` 列出 `add()` / `getTotal()` / `total`，后面才声明的局部变量不列）；Enter 求值，Shift+Enter 换行，框随行数长高（最多 6 行）。Linux 实测：CalcTest 第 11 行暂停，`calc.` 弹出三项，Enter 选 `getTotal()` 不会同时求值，再 Enter 得 `result = 3`；Shift+Enter 换行后输入 `first` 时补全列出它 | ✅ |
| Remove once hit（2026-10-29）：Breakpoints 对话框里 Suspend execution 下面的勾选框，存在 `breakpoints.json`；第一次算数的命中（条件成立、没静音）把断点从会话和列表里去掉，照常停下或记日志。断点弹窗的 Done 现在保留弹窗里没有的设置（Remove once hit、方法断点 / 字段监视点的选项），以前会被重置。Linux 实测：CalcTest 第 11 行勾上后 Debug，停在第 11 行，gutter 上的断点和 `breakpoints.json` 里的那项都没了 | ✅ |
| 依赖断点（2026-10-29）：Breakpoints 对话框里 “Disable until hitting the following breakpoint:” 下拉框（<None> 和其他断点），选了之后出现 “After hit: Disable again / Leave enabled”；这个断点在选中的断点命中（条件成立）之前不停、不记日志，命中后才生效，Disable again 时自己停过一次后又要等下一次；存在 `breakpoints.json` 的 `master`、`leave_enabled`，改行跟随编辑时跟着移动，删掉被依赖的断点时解除依赖。Linux 实测：Calc.java:7 依赖 CalcTest.java:11，调试 CalcTest.adds 时直接停在 adds:11（`first = 3`，add 已经跑过），Calc.java:7 没停 | ✅ |
| 异常断点的条件和类过滤（2026-10-29）：Breakpoints 对话框里异常断点的属性多了 Condition（照 IntelliJ，异常对象就是 `this`，可写 `getMessage().contains("x")`）和 Class filters（抛出位置所在的类，`com.example.*` 包含，`-com.example.Internal` 排除，`*` 可在任意位置），存在 `exception-breakpoints.json`。条件不成立或类不匹配时继续运行，不显示 “Exception … occurred”；条件出错时照 IntelliJ 停下并说明原因。Linux 实测：`Integer.parseInt("x" + first)` 抛 NumberFormatException，过滤 `com.example.*` 时不停（抛在 java.lang.Integer 里），换成条件 `getMessage().contains("x3")` 后停在 `parseInt:662`，Variables 第一项是这个异常 | ✅ |
| Catch class filters（2026-10-29）：异常断点属性里的 “Catch class filters”，和 Class filters 一样的写法，按捕获它的类（JDWP Exception 事件的 catchLocation）过滤，未捕获的异常不受它限制；存为 exception-breakpoints.json 的 `catch_filters`。Linux 实测：CalcTest 里 `try { throw new IllegalStateException("x"); } catch (…) { }`，IllegalStateException 断点的 Catch class filters 填 `com.other.*` 时不停、直接停在后面的行断点；改成 `com.example.*` 后停在 throw 那一行，标题旁显示 “Exception 'java.lang.IllegalStateException' occurred” | ✅ |
| Instance filters（2026-11-05）：Breakpoints 对话框里行断点（含方法断点、字段监视点）和异常断点都有 “Instance filters”，填对象的 id（变量里 `{Calc@445}` 的 `@445`，空格或逗号分隔，`@` 可省）；只有命中处的 `this`（异常断点是抛出处的 `this`）是其中之一时才停、才记日志，静态方法里不停；运行中的会话立即生效，存在 `breakpoints.json` / `exception-breakpoints.json` 的 `instances`。对象 id 只在一次运行里有效（IntelliJ 也是），所以通常是暂停时把当前对象填进去再继续。Linux 实测：CalcTest 里 `calc.add(1, 2)`、`other.add(5, 6)`、`calc.add(7, 8)`，Calc.add 里的断点第一次停在 `this = {Calc@445}`，填 `@445` 后按 F9，跳过 `other` 的调用，停在 `a = 7` 那次 | ✅ |
| 异常断点参与依赖（2026-11-09）：异常断点的属性里也有 “Disable until hitting the following breakpoint” 和 After hit（Disable again / Leave enabled），下拉框列出所有行断点和异常断点；行断点的下拉框里也能选异常断点。异常断点命中（类过滤、实例过滤、条件都通过）才算一次命中，才让依赖它的断点生效；被依赖的断点删掉时解除依赖，行断点随编辑移动时依赖它的异常断点跟着改。存为 `exception-breakpoints.json` 的 `master`、`leave_enabled`，`master` 指向异常断点时写 `{"exception": "类名"}`（Any exception 为空串）。Linux 实测：JUnit 测试里循环三次 `throw new IllegalStateException("boom " + i)`，`i == 1` 时打印一行，在打印行设断点，Any exception 依赖它：先停在打印行（`i = 1`），F9 后停在 throw，`i = 2`、Exception 为 “boom 2”，前两次抛出和 JVM 启动时的异常都没停 | ✅ |
| Group by File（2026-11-16）：Breakpoints 对话框工具栏 + / − 右边的 Group by File 开关（照 IntelliJ 的 XBreakpointFileGroupingRule），打开后每个类型组里按文件再分一层，文件节点显示文件图标、文件名和所在目录，断点缩进在下面；异常断点和通配方法断点没有源码位置，照 IntelliJ 不分组。开关存在设置里，默认关。同一个文件的断点现在总是排在一起（以前两个同名文件的会交错）。Linux 实测：Cart.java 两个行断点、Main.java 一个、Shop.java 的方法断点和一个通配方法断点，打开开关后 Java Line Breakpoints 下是 Cart.java（两项）和 Main.java 两个文件节点，Java Method Breakpoints 下通配断点不缩进、Shop.java 节点下是 buy()，Any exception 不变；设置文件里记下 `breakpoints_group_by_file=true` | ✅ |

Linux 实测（Xvfb，calc 示例的 JUnit 测试）：Breakpoints 对话框 + 添加 `java.lang.IllegalStateException`，调试 `throwsError` 停在第 22 行的 `throw`，标题旁显示 “Exception 'java.lang.IllegalStateException' occurred”。暂停在 `sum += items.get(i);`，光标放在 `get` 上按 Alt+F8，表达式框预填 `items.get(i)`，回车得到 `result = {Integer@447} 3`；求值 `items` 后展开得到 `[0] = {Integer@448} 1` 等三项；`items.get(1) * 10 + sum` 得 20；`nope + 1` 显示红字错误；历史列出三条；Add to Watches 后 Debug 窗口的 Watches 多了 `items.get(i)`。Breakpoints 对话框里列出 Calc.java:4（Shift+点行号加的黄色日志断点）和 CalcTest.java:34；给 CalcTest.java:34 填条件 `i == 2` 后切到另一项即保存到 breakpoints.json，再调试时停在 `i = 2`；列表里取消 Calc.java:4 的勾，gutter 立即变成空心；删除 Calc.java:4 后只剩一项；双击 CalcTest.java:34 打开该文件并跳到第 34 行。

## 39. Shape / Selector / Layer List 等 drawable 预览（2026-10-16）

第 32 节的 vector 预览扩展到 Android Studio 能预览的其他 drawable XML，同样是 Code / Split / Design 三种视图，编辑时重画；代码里和布局里引用它们的行（`@drawable/bg_button`、`R.drawable.badge`）在 gutter 显示缩略图。代码：`src/domain/drawable.rs`（按 `GradientDrawable`、`StateListDrawable`、`LayerDrawable` 的规则转成 SVG），`src/ui/file_editor/vector_preview.rs`、`src/ui/file_editor/previews.rs`。

| 功能 | 状态 |
|---|---|
| `<shape>`：rectangle（`<corners>` 的统一圆角或四角各自的半径，按 `min(w, h) / 2` 截断）、oval、line（只画描边，横穿中线）、ring（`innerRadius` / `thickness` 或按宽度的 `innerRadiusRatio` 9、`thicknessRatio` 3）；`<solid>` 或 `<gradient>`（linear 按 `angle` 的 45° 倍数，radial 带 `centerX/Y` 和 `gradientRadius`（dp 或 `50%`），sweep 以 `centerX/Y` 为中心从 3 点钟方向顺时针一圈（2026-11-10，照 `SweepGradient`；SVG 没有锥形渐变，用 180 个细扇形拼成的 `<pattern>` 画，扇形略微重叠避免缝隙），`centerColor`）；`<stroke>`（宽度、颜色、`dashWidth` / `dashGap` 虚线），和 GradientDrawable 一样把形状内缩半个描边宽；`<size>` 为固有尺寸，没有时按 100 × 100 dp 画 | ✅ |
| `<selector>`：画默认状态下会选中的那一项（View 默认是 enabled + window_focused，其他状态为 false，取第一个匹配项），预览下面列出每一项的缩略图和状态（“pressed”、“not enabled”、“default”）；`<level-list>` 同样取匹配项 | ✅ |
| `<layer-list>`、`<ripple>`（不画 `@android:id/mask` 那一层）、`<transition>`：各层按 `left` / `top` / `right` / `bottom` 内缩，带 `width` / `height` 的层按 `gravity` 摆放（没写 gravity 的方向靠左 / 靠上，照 `LayerDrawable`；2026-11-10 以前误按居中）；`<inset>`（`inset` 和四边）；`<color>` | ✅ |
| 引用：`android:drawable="@drawable/…"` 读取并画出所引用的 drawable XML（vector 经第 32 节的转换嵌入，id 改成唯一的），`@color/…` 和 `@dimen/…` 从项目资源解析；互相引用成环时报错 | ✅ |
| `<animated-vector>`（画 `android:drawable` 或内联 `aapt:attr` 的初始帧）、`<animated-selector>` 和 `<animation-list>`（按 selector 画各项）、`<rotate>`（fromDegrees 和 pivot）、`<clip>` / `<scale>`（按 level 0 画，即不显示，尺寸取子项） | ✅ |
| 位图（2026-11-10，照 `BitmapDrawable` / `NinePatchDrawable`）：`<layer-list>`、`<selector>`、`<inset>` 等引用的图片文件（`@drawable/photo` 指向 png / jpg / webp / gif / `.9.png`，同名多密度时取最高密度）和 `<bitmap android:src>`、`<nine-patch android:src>` 都嵌进预览的 SVG 画出；尺寸按所在目录的密度换算成 dp（`drawable-xhdpi` 的 96 × 48 px 是 48 × 24 dp，没有密度的目录按 mdpi）；引用的位图铺满所在的层，`<bitmap>` 按 `gravity`（默认 fill，`center`、`left` / `right` / `top` / `bottom`、`fill_horizontal` / `fill_vertical`）摆放，`tileMode` 重复平铺（mirror / clamp 也按 repeat 画），`alpha` 半透明；`.9.png` 去掉 1 像素的标记边后整体拉伸。`<bitmap>` / `<nine-patch>` 文件本身也能预览（Split / Design 和 gutter 缩略图）。Linux 实测：layer-list 里深色底、内缩 8dp 的 `drawable-xhdpi/photo.png`（96 × 48 px 渐变）和右下角 24 × 12 dp 的 `frame.9.png`，预览为 64 × 40 dp，渐变图和橙色边框的九宫格都画出来，gutter 缩略图同样；`tileMode="repeat"` 的 `<bitmap>` 预览为 8 × 8 dp 的蓝点 | ✅ |
| `.9.png` 按标记分段拉伸（2026-11-10，照 `NinePatch`）：读顶边和左边的不透明黑色标记，得到可拉伸的列和行；不可拉伸的部分按密度保持原尺寸，可拉伸的部分按各自的像素数分掉剩下的空间，目标比固定部分还小时固定部分按比例缩小（`domain::nine_patch`）。图片在 SVG 里只嵌一次，各块用 `<use>` 裁出来摆好。PNG 用已有的 flate2 解压、自己还原五种行过滤，支持 8 位非隔行的灰度 / RGB / 调色板 / 带透明的格式；解不了（16 位、隔行）时退回去掉标记边后整体拉伸。Linux 实测：22 × 12 px、四周 1 像素橙色边的 `frame.9.png` 放进 160 × 40 dp 的 layer-list 项，边框保持 1 dp 细线，中间浅色区域拉满（以前整体拉伸，边框被放大成 8 倍粗） | ✅ |
| `<bitmap>` / `<nine-patch>` 的 `tint` 和 `tintMode`（2026-11-10，照 `BitmapDrawable`）：用 SVG 滤镜着色，默认 `src_in`（保留图片的透明度、颜色换成 tint），`src_atop`、`src_over`、`multiply`、`screen`、`add` 按 PorterDuff 的算法；tint 可以是 `#AARRGGBB` 或 `@color/…`。Linux 实测：渐变 photo.png 加 `#C0E91E63` 变成半透明粉色块，`multiply` 的 `#3F51B5` 与渐变相乘，九宫格加 `#4CAF50` 整块变绿 | ✅ |
| 内容边距（2026-11-16，照 `LayerDrawable` / `Drawable.getPadding` 的源码）：`.9.png` 读底边和右边的标记作为内容边距，没有标记时照 aapt 用第一段可拉伸的列 / 行；`<shape>` 的 `<padding>`；`<inset>` 是插入量加子项的边距；selector 取各项里最大的（`DrawableContainer` 的 constant padding）。`<layer-list>` / `<transition>` 默认 `paddingMode="nest"`，每一层都缩进到前面各层边距之和里，固有尺寸也加上它；`paddingMode="stack"` 和 `<ripple>`（默认 stack）不缩进。Linux 实测：120 × 60 dp 的蓝色 shape（`<padding>` 左右 12dp、上下 8dp）、`@drawable/frame`（22 × 12 px 的 .9.png，没有边距标记，可拉伸区算出左右 4、上下 2）和黄色 `<color>` 三层，预览里 frame 离边 12 / 8 dp，黄色再往里缩 4 / 2 dp | ✅ |
| `<bitmap>` 的 `android:filter`（2026-12-01，照 `BitmapDrawable` 的 `Paint.setFilterBitmap`）：`filter="false"` 时图片放大缩小不做双线性过滤，像素保持成方块（SVG 的 `image-rendering="optimizeSpeed"`）；默认 true 照旧平滑。`antialias` 只影响旋转后图片边缘的锯齿、`mipMap` 只影响大幅缩小时的采样，预览里看不出差别，不单独处理。Linux 实测：4×4 的棋盘格 PNG 放到 120dp，`filter="false"` 的是清楚的 4×4 色块，旁边默认的是模糊渐变 | ✅ |
| 库主题里的属性值（2026-12-02，照 `Resources.Theme` 沿 parent 查找）：应用主题的 parent 链走出工程后，接着在工程依赖的 AAR 的 `res/values/values.xml` 里找样式（`Theme.MaterialComponents.Light` → `Base.Theme.MaterialComponents.Light` → `Base.V14.Theme.MaterialComponents.Light` …），得到的 `@color/…`、`@dimen/…` 先查工程资源，再查库的 values（库之间按工程列出的顺序，先到先得，引用接着解析）。Linux 实测：用 material 1.12.0 源码里的 themes.xml、themes_base.xml、colors.xml 打成的 AAR，`Theme.App` 的 parent 是 `Theme.MaterialComponents.Light`，`<solid android:color="?attr/colorPrimary"/>` 画成 #6200EE，`?attr/colorError` 的描边画成 #B00020 | ✅ |
| 库里的颜色状态列表（2026-12-02，照 `ColorStateList.getDefaultColor`）：主题属性解析到库 AAR 里 `res/color/` 的选择器（如 Material 3 的 `android:textColorSecondary` → `@color/m3_default_color_secondary_text`）时，取第一个没有 `state_*` 的项（都有就取第一项）的颜色，乘上它的 `android:alpha`（可以是 `@dimen/…` 引用）。Material 3 的 `colorPrimary` 等是 values 里的 `m3_sys_color_*`，上一行已经能解析。Linux 实测：用 material 1.12.0 源码（含 tokens.xml 和这个选择器）打的 AAR，主题 parent 是 `Theme.Material3.Light`，`?attr/colorPrimary` 画成 #6750A4，`?android:attr/textColorSecondary` 的描边画成 #49454F | ✅ |
| 框架主题里的属性值（2026-12-02）：主题的 parent 链走到 `@android:style/Theme.Material.Light`（或库主题最后的 `android:Theme.Light`）时，接着在 SDK 平台 `data/res` 的 values 里找（compileSdk 的平台，没有就取最新的，和 `android.R` 跳转用的同一张表）。框架样式里的名字是框架自己的，读出来时加上 `android:` 前缀：parent、item 名（`colorAccent` → `android:colorAccent`）和值（`@color/…` → `@android:color/…`，`?attr/…` → `?android:attr/…`），`@android:color/…` 在框架表里解析并跟随引用。Linux 实测：用 AOSP android14 的 themes_material.xml、themes.xml、colors_material.xml、colors.xml 放成 `platforms/android-34/data/res`，`Theme.App` 的 parent 是 `@android:style/Theme.Material.Light`，`?android:attr/colorAccent` 画成 #008577，`?android:attr/colorPrimary` 的描边画成 #F5F5F5 | ✅ |
| 选择器里颜色是 `?attr/…` 的项；框架 `res/color/` 的颜色状态列表 | ✅（颜色状态列表取默认项（第一个无状态的项，否则第一项），它的 `android:color` / `android:alpha` 再经主题、项目、库和 SDK 平台解析，项目、库、框架三处的 `res/color/` 都行；`?attr/colorControlNormal`、`?android:attr/textColorPrimary` 能画出框架列表的颜色和透明度。Linux 实测） |

Linux 实测（Xvfb，trans 示例）：`bg_button.xml`（pressed 引用渐变 shape、not enabled 是内联灰色 shape、默认引用 `@color/accent` 填充加 2dp 绿色描边的圆角 shape）的 Split 视图画出默认状态的 120 × 48 dp 圆角按钮，下面三个缩略图依次为橙黄渐变、灰色、默认；`badge.xml`（径向渐变圆、内缩 16dp 的 `@drawable/ic_star` vector、带虚线描边的 ring）画成 64 × 64 dp 的徽章；`layout/main.xml` 里 `android:background="@drawable/bg_button"` 和 `android:foreground="@drawable/badge"` 两行的 gutter 显示这两个 drawable 的缩略图。修正过一处：嵌入 vector 时 `preserveAspectRatio` 重复导致整张 SVG 无法解析，测试现在检查每张输出都是合法 XML。

## 40. Extract Method / Extract Function（Ctrl+Alt+M，2026-10-16）

照 IntelliJ 的 `ExtractMethodProcessor`（Java）和 Kotlin 的 Extract Function：选中的语句或表达式变成紧跟在所在方法之后的新私有方法，原处换成调用。代码：`src/index/extract_method.rs`（tree-sitter 分析）、`src/domain/extract_method.rs`（生成代码）、`src/ui/extract_method_dialog.rs`；编辑器右键 Refactor 菜单里也有。

| 功能 | 状态 |
|---|---|
| 选区：同一代码块里的若干完整语句（前后空白不计），或一个完整表达式；只选了半条语句时提示 “Selected block should represent a set of statements or an expression” | ✅ |
| 参数：选区里读到的、在选区之前声明的局部变量和参数，按首次出现的顺序；类型取声明处写的（Kotlin `n: Int`、Java `java.util.List<Integer> items`），Kotlin 未写类型时按初始化表达式推断（字面量、比较 / 逻辑运算为 Boolean、`Point(…)` 构造、算术里已知类型的变量、`for (i in 0..n)` 为 Int），推断不出时留空让用户在对话框填 | ✅ |
| 结果：选区里声明、选区之后还用到的变量（调用处 `val b = extracted(n)` / `long b = extracted(n);`，新方法末尾 `return b`），或选区之前声明、在选区里赋值且之后还用到的变量（`s = add(s)`；Kotlin 参数是 val，新函数开头先 `var s = s`）；超过一个时提示 “There are multiple output values for the selected code fragment” | ✅ |
| 跳转：选区以方法的最后一条 `return` 结束时调用处改成 `return extracted(…)`，新方法返回原方法的类型；中途的 return、目标循环在选区外的 break / continue 拒绝（lambda / 局部函数里的不算） | ✅ |
| 表达式：Kotlin 生成表达式体 `private fun extracted(x: Int) = x * 3 + 1`（类型由编译器推断），Java 生成 `return …;`，类型看不出时对话框要求填 Return type | ✅ |
| 对话框：Name（默认 “extracted”，被占用时 extracted1…）、Visibility（Kotlin private / internal / protected / public，Java 另有 package-private）、Java 的 Declare static（所在方法是 static 时固定勾选）、参数的名字和类型可改（改名会同步改新方法体里的用法）、Signature Preview；名字非法、参数重名或缺类型时显示原因且不能确定 | ✅ |
| 一次编辑完成，Ctrl+Z 一步撤销；完成后选中新方法名 | ✅ |
| 重复代码片段（2026-10-29，照 IntelliJ 的 DuplicatesFinder）：Refactor 后在同一文件里找语法相同的代码（参数位置可以是任意表达式，同一参数每处要相同；写到的参数和字符串模板里的只能是变量），只找同一个类里能调用新方法的方法（Java 非 static 时跳过 static 方法），代码里声明、后面还读到的变量只能是结果；找到时提示 “Junction found N code fragments in this file that can be replaced with a call to the extracted method”，列出行号，Replace 一并换成调用（`int sum = accumulate(x, 7);`，赋值结果写回那处的变量），Skip 只换选区；整次一步撤销。选区以 return 结束时不找。Linux 实测：Calc.java 里选中 `add` 的 `int sum = a + b; total += sum;` 提取成 `accumulate`，提示列出 `addSeven` 的第 13 行，Replace 后变成 `int sum = accumulate(x, 7);`，Ctrl+Z 一步回到原样 | ✅ |
| 参数顺序（2026-10-29）：对话框 Parameters 一栏右边的 Move Up / Move Down 调整选中参数的位置，签名预览、新方法和调用（包括重复片段的调用）都按这个顺序。Linux 实测：Calc.java 里提取 `a + b`，把 a 移到 b 后面，Refactor 后是 `int sum = extracted(b, a);` 和 `private int extracted(int b, int a) { return a + b; }` | ✅ |
| Java 表达式的类型（2026-10-29）：变量取声明的类型，算术按 Java 的数值提升（int + long 是 long，short * 2 是 int，有 String 的 + 是 String），移位、取负、条件表达式两边相同时也看得出，Return type 不用手填。Linux 实测：Calc.java 里提取 `a + b`，对话框没有 Return type 一栏，签名预览是 `private int extracted(int a, int b)` | ✅ |
| 泛型参数和 Kotlin 扩展函数的 receiver（2026-11-09）：代码或参数、结果的类型用到所在函数的类型参数时，新函数也声明它们（只带用到的，边界里引到的一并带上；Kotlin 的 `where` 约束跟着走，`reified` 时新函数加 `inline`；Java 写在 `static` 后、返回类型前）。所在函数是 Kotlin 扩展函数、代码用到 `this`、`this@函数名` 或不是本地变量也不是文件里声明的名字（看作 receiver 的成员）时，新函数是同一 receiver 的扩展，调用不变；重复片段只在同一 receiver 的扩展函数里找。Linux 实测：`fun <T : Comparable<T>> List<T>.largest(n: Int): T` 里提取前两条语句，预览和结果都是 `private fun <T : Comparable<T>> List<T>.highest(n: Int): T`，原处 `var best = highest(n)` | ✅ |
| `this@函数名`（2026-11-16）：提取的代码里用 `this@原函数名` 指所在扩展函数的 receiver 时，新函数里改成 `this@新函数名`（新函数是同一 receiver 的扩展，原来的标签在那里不存在，编译不过）；lambda 自己的 `this` 不动。Linux 实测：`fun String.shout(n: Int)` 里的 `val t: String = with(n) { this@shout.repeat(this) }` 和 `println(t)` 提取成 `twice`，结果是 `private fun String.twice(n: Int)`，里面是 `this@twice.repeat(this)` | ✅ |
| 不传某个参数（2026-11-16，照 IntelliJ 的 `ExtractMethodProcessor` 和 Kotlin 的 `KotlinFirExtractFunctionDialog`）：对话框 Parameters 每一行前面有勾选框，默认都勾上。取消勾选的参数不出现在签名、签名预览和调用里。Java 在新方法开头写 `int b = ;`，等用户自己填值，和 IntelliJ 一样；Kotlin 只把它从签名和调用里去掉，代码里的用法不变。有参数没勾选时不找重复片段。Linux 实测：Sum.java 的 `int c = a + b;` 提取时取消勾选 b，预览是 `private int extracted(int a)`，结果是 `int c = extracted(a);`，新方法第一行是 `int b = ;` | ✅ |
| Extract Parameter / Change Signature、按语言服务器取类型（receiver 的成员现在靠名字猜，调用标准库顶层函数以外的未知函数也会被当成 receiver 的） | ⬜ |
| 其他文件里的重复片段 | ✅ 和 IntelliJ 一样不找（2026-12-02 查源码：Java 的 `DuplicatesMethodExtractor.findDuplicates` 只在新方法所在的类里找，Kotlin K2 的 `findDuplicates` 只在 `getOccurrenceContainer()` 里找，都不出当前文件） |

Linux 实测（Xvfb）：calc 的 `CalcTest.totals()` 选中 `int sum = 0;` 到循环结束，Ctrl+Alt+M 弹出 Extract Method：参数 `items`（`java.util.List<Integer>`），预览 `private int extracted(java.util.List<Integer> items)`；改名 `sumOf` 后原处变成 `int sum = sumOf(items);`，后面是带 `return sum;` 的新方法；Ctrl+Z 一步还原。ktjvm 示例 `Shop.check` 的两条语句提取为 `private fun report(n: Int)`，原处是 `report(n)`。

## 41. Merged Manifest（2026-10-16）

照 Android Studio 的清单编辑器：`AndroidManifest.xml` 下方有 “Text | Merged Manifest” 两个标签，Merged Manifest 是只读的合并结果，每一行按来源文件着色，右边是 “Manifest Sources”（来源文件和颜色）和 “Merging Errors”；随编辑实时重算（当前文件用编辑中的文本，其他读磁盘）。合并规则照 Gradle 插件的 ManifestMerger2。代码：`src/domain/manifest_merge.rs`（合并、注入、打印）、`src/usecase/merged_manifest.rs`（找来源、读 build 文件）、`src/ui/file_editor/merged_manifest.rs`。

| 功能 | 状态 |
|---|---|
| 来源和优先级：构建类型的覆盖清单 `src/debug/AndroidManifest.xml`（打开的是其他源集时用那个）高于 `src/main`，再低是 build 文件里 `project(":lib")` 依赖的库模块的清单（逐层传递，去重）；以 main 的结构为底，覆盖清单并入，库新增的元素追加在后 | ✅ |
| 元素按标签 + `android:name` 匹配（intent-filter 按内容），属性高优先级的赢；值不同且没有 `tools:replace` 时报 AS 原文格式的冲突 “Attribute application@android:theme value=(…) from … is also present at … value=(…). Suggestion: add 'tools:replace=…'”；`tools:node="remove" / "removeAll" / "replace"`、`tools:remove`；输出去掉 `tools:` 属性 | ✅ |
| build 文件注入（Kotlin DSL 和 Groovy）：`applicationId`（或 `namespace`）为 `package`，`versionCode` / `versionName`，`minSdk` / `targetSdk` 写进（必要时新建的）`<uses-sdk>`；`manifestPlaceholders`（`["k"] = "v"`、`mapOf("k" to "v")`、`[k: "v"]`）和 `${applicationId}` 替换 | ✅ |
| 打印成 AS 合并视图的样式：四空格缩进，多个属性时每个属性一行 | ✅ |
| 双击合并视图的一行打开它的来源文件并跳到对应行（元素和属性各自记住在来源里的行；build 文件注入的行打开 build 文件）。实测：双击 lib 颜色的 ScanActivity 行，打开 `lib/src/main/AndroidManifest.xml` 第 7 行 | ✅ |
| 按 Build Variants 当前所选变体合并（2026-10-29）：变体自己的、build type 的、各 flavor 的覆盖清单都并入，优先级照 Gradle：`src/freeDebug` > `src/debug` > `src/free` > `src/main`；别的变体的清单不进来；打开的是不属于当前变体的源集清单时仍以它为覆盖；换变体后合并结果跟着变。Linux 实测：app 有 debug / release / free / paid 四个覆盖清单各加一个权限，选 paidRelease 时 Manifest Sources 依次是 release、paid、main、build.gradle.kts，合并结果只有 perm.paid 和 perm.release | ✅ |
| 远程依赖（AAR）的清单（2026-10-29）：External Libraries 里 Gradle 缓存的 `…@aar` 库，从 `.aar` 读出 `AndroidManifest.xml`，排在库模块之后并入（优先级最低），Manifest Sources 以 `group:artifact:version` 标出；取的是整个工程的远程依赖，不按模块分；双击 AAR 来的行不跳转。Linux 实测：app 依赖 `com.example:widget:1.0`（AAR 清单有 INTERNET 权限和 WidgetActivity），合并结果多出这两项，来源列出 com.example:widget:1.0 | ✅ |
| 库的 SDK 级别（2026-10-29）：库（库模块按它 build 文件的 minSdk / targetSdk / namespace，AAR 按它清单的 `<uses-sdk>` 和 `package`）的 minSdk 高于 app 时在 Merging Errors 报 AGP 原文 “uses-sdk:minSdkVersion 24 cannot be smaller than version 30 declared in library […]… or use tools:overrideLibrary="…" to force usage”，app 的 `<uses-sdk tools:overrideLibrary="a, b">` 列出的包不报；库的 `<uses-sdk>` 不并入；老库的隐式权限照 AGP 补上（库 targetSdk < 4：WRITE_EXTERNAL_STORAGE、READ_PHONE_STATE；< 16：有 READ / WRITE_CONTACTS 时补 READ / WRITE_CALL_LOG，有写存储时补 READ_EXTERNAL_STORAGE），颜色记在那个库上。Linux 实测：AAR 声明 minSdk 30、app minSdk 24 时报错，main 清单加 `tools:overrideLibrary="com.example.widget"` 后错误消失 | ✅ |
| `tools:selector`（2026-11-09）：`tools:node`（remove / removeAll / replace）带 `tools:selector="<package>"` 时只作用于 package（或 namespace）是这个值的库合进来的元素，别的库的同名元素照常合并进来，和 Gradle 插件一样。Linux 实测：app 里 `<provider android:name="shared.Init" tools:node="remove" tools:selector="com.one"/>`，库 one、two 都声明了 shared.Init，合并视图里只剩 two 的那个（`authorities="com.example.app.two"`，颜色标为 two 的清单） | ✅ |
| 合并日志（Merging Log）里每个元素的来源说明 | ✅（单击合并结果的一行，右边栏 Merging Log 列出 ADDED / MERGED / INJECTED / IMPLIED from 哪个文件哪一行，点击打开那一行；远程 AAR 的不可点。Linux 实测） |

Linux 实测（Xvfb，示例工程 app + lib）：app 的 main 清单有 INTERNET 权限、MainActivity、`${mapsKey}` 的 meta-data 和标 `tools:node="remove"` 的 lib provider，debug 覆盖清单改 label（带 `tools:replace`）并加 `usesCleartextTraffic`，lib 有 CAMERA 权限、ScanActivity、provider 和自己的主题。Merged Manifest 依次显示：build.gradle.kts 着色的 `package="com.example.shop"`、versionCode 12 / versionName 2.1 和 `<uses-sdk minSdkVersion="24" targetSdkVersion="35">`，main 的 INTERNET 和 application（其中 `android:label="Shop (debug)"` 和 `usesCleartextTraffic` 两行是 debug 的颜色），`android:value="AIza-demo"`，lib 颜色的 ScanActivity、CAMERA 和 uses-feature，provider 已被移除；Merging Errors 列出 application 的 theme 在 app 和 lib 之间冲突。

## 42. Introduce Parameter（Ctrl+Alt+P，2026-10-16）

照 IntelliJ 的 Refactor › Introduce Parameter（Kotlin 的 `KotlinIntroduceParameterHandler`、Java 的 `IntroduceParameterHandler`）：选中函数里的一个表达式（不选时取光标处最内层的表达式），它变成函数新的最后一个参数，函数里的这处（或全部相同的几处）换成参数名，项目里对这个函数的调用都补上实参。代码：`src/domain/introduce_parameter.rs`（编辑和每个调用的实参）、`src/index/introduce_parameter.rs`（语法树分析、找调用）、`src/ui/introduce_parameter_dialog.rs`。

| 功能 | 状态 |
|---|---|
| 分析：表达式所在的函数、它的参数；表达式里用到的函数参数和类成员（字段、方法）；用到函数里的局部变量时拒绝（“Cannot introduce parameter: the expression uses local variable '…'”）；不在函数里时提示 | ✅ |
| 对话框：Name（按表达式建议，下拉可选其他建议，和已有参数 / 局部变量重名时报错）、Type（看得出时预填，否则要填）、“Replace all N occurrences”（函数里有多处相同表达式时）、Kotlin 的 “Introduce default value”；底部说明会改几处调用 | ✅ |
| 调用处：实参是表达式本身，其中用到的参数换成这次调用传的实参（复杂实参加括号），类成员前加上调用的接收者（`cart.total(10.0, 3)` → `cart.total(10.0, 3, 10.0 * cart.rate)`）；用了命名实参或省略了默认参数的 Kotlin 调用补命名实参 `amount = …` | ✅ |
| Kotlin 默认值：参数写成 `amount: Double = price * rate`，调用处都不改 | ✅ |
| 范围：当前文件（编辑器里一步撤销）和项目里其他含 `name(` 的 .kt / .java 文件（直接写盘并刷新） | ✅ |
| 表达式里的 `this`（2026-11-09）：所在函数自己的 `this`（Java / Kotlin 类成员里的 `this.rate`，Kotlin 扩展函数的 receiver `this.length`、`this`）在带接收者的调用处换成接收者（`name.shout(2, name.uppercase())`），没有接收者的调用原样；Kotlin lambda、匿名函数、object、匿名类 / 局部类里的 `this` 不换；接收者不是简单名字时加括号（成员前缀同样加）。Linux 实测：`fun String.shout(n: Int)` 里对 `this.uppercase()` 做 Introduce Parameter，`main` 里的 `name.shout(2)` 变成 `name.shout(2, name.uppercase())` | ✅ |
| Java 的 Declare final 和 Delegate via overloading method（2026-11-10）：Java 文件的对话框多两个勾选框，照 IntelliJ 记住上次的选择（本次运行内）。Declare final 把新参数写成 `final int amount`；Delegate via overloading method 照 `IntroduceParameterProcessor.generateDelegate` 在方法前面加一个原签名的重载，方法体是 `return total(price, price * rate + 1);`（void 方法不写 return，构造方法用 `this(…)`），注解（含 `@Override`）跟着重载走，原方法的 `@Override` 去掉，工程里的调用都不改，对话框提示 “The calls of total() stay as they are”。Linux 实测：Cart 继承 Base、覆盖 `total(int price)`，选中 `price * rate + 1` 后勾上两项，Refactor 后 Cart.java 是带 `@Override` 的 `total(int price) { return total(price, price * rate + 1); }` 和 `total(int price, final int amount) { return amount; }`，Main.java 的 `new Cart().total(5)` 没变 | ✅ |
| Java 的 Replace fields used in expressions with their getters（2026-11-10）：表达式用到本类有 getter 的字段（`rate`、`this.rate`；getter 是本类里无参的 `getRate()`，boolean 字段也认 `isReady()`）时，对话框多一组单选：Do not replace（默认，照 IntelliJ）、Replace fields inaccessible in usage context、Replace all fields，记住上次的选择（本次运行内）；委托重载时不显示。调用处的新实参里，按选择把字段换成 getter（`cart.getRate()`，没有接收者时 `getRate()`）。“inaccessible” 指私有字段在声明它的顶层类外面、包内可见（或 protected）的字段在别的包里。Linux 实测：包 `a` 的 Cart 有 `private int rate`、包内可见的 `int base` 和两个 getter，对 `price * rate + base` 选 inaccessible：同类里的 `total(1)` 变成 `total(1, 1 * rate + base)`，同包 Main 里是 `(new Cart()).getRate() + (new Cart()).base`，包 `b` 的 Shop 里是 `cart.getRate() + cart.getBase()` | ✅ |
| 父类里的字段和 getter（2026-11-10，照 IntelliJ 从字段所在类找 getter）：表达式用到的字段不在本类时，沿 `extends` 往上（最多 8 层，按工程索引找到父类的文件）找非 private 的同名字段和它所在类里的 getter，本类和近的父类优先；protected 字段按包访问算（另一个包里的调用处算访问不到）。Linux 实测：`Cart extends Base`，Base 里 `protected int rate` 和 `getRate()`，在 Cart 里对 `price * rate` 做 Introduce Parameter，选 Replace fields inaccessible in usage context，另一个包的 Shop 得到 `cart.total(7, 7 * cart.getRate())`，同包的 Main 是 `(new Cart()).rate`。父类字段的类型不会自动填进 Type | ✅ |
| 同名函数的调用按解析区分（2026-10-29，同 Change Signature）：项目里的调用经 `OurCalls::keep` 按索引筛掉别的类里同名函数的调用，和 Change Signature、Inline Function 用的是同一套；Java 的 Change Signature 见第 48 节。这一行以前一直标 ⬜，2026-11-16 核对代码后改正 | ✅ |

Linux 实测（Xvfb）：Kotlin 工程里 `Cart.total(price: Double, count: Int)` 的 `return price * rate * count + price * rate`，选中第一处 `price * rate` 按 Ctrl+Alt+P，对话框显示 “Replace all 2 occurrences”、“3 calls of total() get the new argument”；名字 amount、类型 Double，Refactor 后签名是 `total(price: Double, count: Int, amount: Double)`，函数体是 `return amount * count + amount`，同文件的 `total(1.0, 2)` 变成 `total(1.0, 2, 1.0 * rate)`，Main.kt 的 `cart.total(10.0, 3)` 和 `cart.total(count = 1, price = 2.0)` 分别变成 `cart.total(10.0, 3, 10.0 * cart.rate)` 和 `cart.total(count = 1, price = 2.0, amount = 2.0 * cart.rate)`。

## 43. 方法断点（2026-10-16）

照 IntelliJ 的 Java Method Breakpoint / Kotlin Function Breakpoint（默认的 emulated 方式，`JavaMethodBreakpoint` 不用很慢的 MethodEntry 事件，而是在方法的第一条代码上设断点）：在方法声明行点行号（或按 Ctrl+F8），如果这一行上没有方法体的代码，就设方法断点而不是行断点，gutter 上画成菱形。代码：`src/index/method_breakpoint.rs`（哪一行声明了哪个方法）、`domain::debugger::method_entries`、`usecase::debug_session` 的 `LineBreakpoint.method`。

| 功能 | 状态 |
|---|---|
| 声明行判断：Kotlin `fun` / Java 方法、构造方法（`<init>`）的名字在这一行，方法体是 `{…}` 块且第一条代码在后面的行；表达式体 `fun f() = …` 和单行方法 `{ return a + b; }` 仍是行断点 | ✅ |
| 设在哪：类加载后，类里同名方法中代码落在声明范围内的那个（区分重载、跳过 Kotlin 的 `name$default` 桥方法，认 internal 函数的 `name$module`），断点设在它第一条代码上；条件、Suspend、日志选项和行断点一样 | ✅ |
| 图标：菱形，已验证带勾、禁用为空心、不挂起为黄色（IntelliJ 的 breakpointMethod 系列）；Breakpoints 对话框分为 “Java Method Breakpoints” / “Kotlin Function Breakpoints”，标题如 “CalcTest.java:30 totals()”；持久化在 breakpoints.json 的 `method` 字段 | ✅ |
| Method exit（2026-10-20）：Breakpoints 对话框里方法断点的 Watch 选项 “Method entry”（默认开）/ “Method exit”（默认关），照 IntelliJ；退出用 JDWP 的 MethodExit 事件（`ClassOnly` 过滤到该类，事件来自别的方法时直接继续），停在方法返回处（`return` 那一行，局部变量还在）；JVM 和 ART 都支持。存为 breakpoints.json 的 `method_entry` / `method_exit`，改动后在运行中的会话里重设 | ✅ |
| 接口 / 抽象方法上的断点（2026-10-29）：没有方法体的方法（接口方法、`abstract`，不含 `native` / `external`）的声明行也设方法断点；调试时按它的 Method Hierarchy 找到工程里所有实现（子类型里定义了它的方法），在每个实现的第一条代码上停（Method exit 同样），条件、日志、Remove once hit 都算在接口的断点上；实现所在的包一起监视类加载。Linux 实测：`interface Adder { int add(int a, int b); }`，`Calc implements Adder`，在 Adder.java 的 `add` 行设菱形断点，Debug 'CalcTest.adds' 停在 `Calc.add` 第 7 行，Variables 里 `a = 1`、`b = 2` | ✅ |
| 按类名 + 方法名的通配方法断点（2026-11-10，照 IntelliJ 的 `WildcardMethodBreakpoint`）：Breakpoints 对话框的 + 现在是菜单（Java Method Breakpoints / Java Exception Breakpoints），选前者后填 “类名模式.方法名”（最后一个点之后是方法名，两边都可以用 `*`，如 `com.example.*Service.save`），不需要源码行；调试时在所有类名匹配的类（按类名，不看源文件）里同名方法的第一条代码上停，以后加载的类也算。列在 “Java Method Breakpoints” 下，标题如 `a.Bo*.set()`；条件、日志、Remove once hit、依赖、Method entry / exit 和普通方法断点一样；存为 breakpoints.json 的 `class_pattern`（`file` 是 “模式.方法名”）。模式里 `*` 只在一端时用 JDWP 的类加载过滤，否则监视所有类的加载。Linux 实测：加 `a.Bo*.set`，调试 BoxTest.boxes 停在 `Box.set:7`（`v = 1`）；库里的类没有单独实测 | ✅ |
| 接口方法断点停在 lambda 实现里（2026-11-16，照 IntelliJ 找函数式表达式）：除了 Method Hierarchy 里的实现，还从工程的 .java / .kt 里找实现这个接口的 lambda。按语法认这些写法：赋给这个类型的变量 / 字段、强转成它、从返回它的方法里 return、Kotlin 的 SAM 构造 `Adder { … }`、传给参数是这个类型的方法（工程里所有声明了这种参数的函数和构造方法，按名字和参数位置认，Kotlin 尾随 lambda 也算）。调试时停在编译器为 lambda 生成的方法的第一条代码上：javac 的 `lambda$viaJava$0`、Kotlin 2.x 的 `lambdas$lambda$0`、Kotlin 1.x lambda 类里的同名方法；同几行里 lambda 嵌套时只停最外层。Linux 实测：Java 接口 `Adder.add` 上的菱形断点，`JCalc.apply(x, (a, b) -> a + b * 10)` 停在 `lambda$viaJava$0:10`（`a = 2`、`b = 1`），F9 后 Kotlin 测试里 `JCalc.apply(5) { a, b -> a * b }` 停在 `lambdas$lambda$0:11`（`a = 5`、`b = 1`） | ✅ |
| 接口 / 抽象方法断点在库里的实现；方法引用（`Calc::add`）、变量类型靠推断的 lambda | ⬜（IntelliJ 的 `MethodBreakpoint.createRequestForPreparedClassEmulated` 读 lambda 代理类的字节码（`MethodBytecodeUtil.getLambdaMethod`）找到它调用的方法，所以方法引用也会停在被引用方法的入口，且只在经接口调用时停；这里要做到同样的效果需要识别代理类，2026-12-02 查过源码，未做） |

Method exit 实测（Xvfb，JUnit 4 示例）：`Calc.add` 上的方法断点只勾 Method exit，Debug 'CalcTest.adds' 后停在 `add:6`（`return sum + 10;`），Variables 显示 `a = 1`、`b = 2`、`sum = 3`；F9 后第二次调用再停一次（帧 `adds:10`），再 F9 测试结束。

Linux 实测（Xvfb，calc 示例）：在 `CalcTest.java` 第 30 行 `public void totals() {` 按 Ctrl+F8，gutter 出现菱形；Debug 'totals'（Ctrl+Shift+F9）后菱形带勾，程序停在 `totals:31`（方法第一行代码）；Ctrl+Shift+F8 的 Breakpoints 对话框列在 “Java Method Breakpoints” 下。

## 44. 字段监视点（Field Watchpoint，2026-10-16）

照 IntelliJ 的 Java Field Watchpoint（`FieldBreakpoint`，JDWP 的 FieldModification / FieldAccess 事件加 FieldOnly 过滤）：在字段声明行点行号（或 Ctrl+F8）设字段监视点，gutter 上是眼睛图标；字段被写（默认）或被读时停在写 / 读它的那行。代码：`index::method_breakpoint::field_at`、`domain::debugger::FieldWatch`、`infra::jdwp_client` 的 `set_field_watch`、`usecase::debug_session`。

| 功能 | 状态 |
|---|---|
| 声明行判断：Java 的字段（`field_declaration`），Kotlin 类体或文件顶层的属性（它的 backing field 同名，顶层属性在 `FileKt` 类里）；函数里的局部变量不算 | ✅ |
| 类加载后按名字找到这个类自己的字段，设修改监视和 / 或读取监视；静态初始化里的赋值也会停（`<clinit>`），和 IntelliJ 一样 | ✅ |
| Breakpoints 对话框：“Java Field Watchpoints” / “Kotlin Field Watchpoints” 分组，标题如 “Calc.java:4 calls”，属性里多出 Watch: Field access / Field modification（会话中改动会重新设置）；条件、Suspend、日志选项照常；持久化在 breakpoints.json 的 `field`、`field_access`、`field_modification` | ✅ |
| 图标：IntelliJ 的 breakpointField 系列（已验证带勾、禁用、不挂起为黄色） | ✅ |
| 命中时在控制台写出当前值 → 新值（2026-10-29）：勾选 Log “Breakpoint hit” message 时，写字段打印 “Field watchpoint reached at com.example.Calc.add(Calc.java:8): 'total' changes from 0 to 3”，读字段打印 “… 'total' is read (0)”；字符串加引号，对象用 `toString()`。Linux 实测：Calc.total 上设不挂起、勾 Field access 和日志的监视点，调试 CalcTest.adds，控制台依次打印读和 0 → 3 两行，测试跑完 | ✅ |
| 只监视某个对象（2026-11-09）：调试暂停时，Variables 里右键对象的字段 → Add Field Watchpoint（照 IntelliJ），在字段的声明行（按对象的类名找工程里的 `.java` / `.kt`）设字段监视点，Instance filters 填上这个对象；那里已有监视点时把对象加进它的 Instance filters 并启用；找不到声明时在 Debug 控制台说明。数组元素、局部变量没有这一项。Linux 实测：`Box first`、`Box second` 两个对象，暂停后展开 `first = {Box@446}`，右键 `value` → Add Field Watchpoint，Box.java 第 4 行出现眼睛、breakpoints.json 写入 `"instances": [446]`；F9 后跳过 `second.set(1)`，停在 `set:7`（`this = {Box@446}`、`v = 2`），再 F9 停在 `v = 4` | ✅ |
| 没有 backing field 的 Kotlin 属性（2026-11-10，照 IntelliJ 的 `KotlinFieldBreakpoint`）：类里找不到同名字段（`val size: Int get() = items.size` 这种只有自定义 getter 的属性）时，监视点改成停在访问器入口：Field access 停在 getter（`getSize`，`isReady` 属性是 `isReady`），Field modification 停在 setter（`setSize`）；停下和日志都按普通断点（“Breakpoint reached at …”，没有旧值 / 新值）。只对 `.kt` 源文件这样做，Java 字段找不到时照旧不设。Linux 实测：Box.kt 的 `val size: Int get() = items.size` 上设字段监视点、勾 Field access，调试 BoxTest.counts，停在 `getSize:6`，调用栈下一帧是 `counts:11`，gutter 的眼睛图标带勾 | ✅ |
| 热替换后访问器上的监视点重新设置（2026-11-10）：Apply HotSwap 重新加载了属性所在的类时，停在 getter / setter 的监视点从旧方法上清掉、在新方法上重设（JVM 重定义类会清掉旧方法里的断点）；有 backing field 的字段监视点按字段 id 设，重定义后仍然有效，不动。Linux 实测：Kotlin 工程里 `val size: Int get() = items.size` 的 Field access 监视点，测试停在 `box.add(3)` 时把 getter 改成 `items.size + 0`、保存、Apply HotSwap（“Code has been reloaded”），继续运行停在 `getSize:6`。实例过滤见第 38 节 Instance filters | ✅ |

Linux 实测（Xvfb，calc 示例临时加 `static int calls = 0;` 和 `add` 里的 `calls++`）：在 `Calc.java` 第 4 行按 Ctrl+F8 出现眼睛图标；调试 `CalcTest.adds` 后图标带勾，先停在 `<clinit>:4`（静态初始化赋值），F9 后停在 `add:5`，Variables 显示 `a = 2`、`b = 2`；Breakpoints 对话框列在 “Java Field Watchpoints” 下，Field modification 默认勾选。

## 45. Mute Breakpoints（2026-10-16）

照 IntelliJ Debug 工具栏的 Mute Breakpoints（`XDebugSession.setBreakpointMuted`）：开关打开后，所有断点（行、方法、字段监视点、异常断点）都保留，但命中时不停也不打日志，程序直接继续；Run to Cursor 和单步照常。代码：`DebugSession::set_muted`（会话里命中的事件直接 resume）、`DebugService::toggle_mute`、Debug 工具栏的按钮。

| 功能 | 状态 |
|---|---|
| Debug 工具栏的 Mute Breakpoints 开关（按下状态），调试中切换立即生效，之后新开的调试会话沿用 | ✅ |
| 静音时 gutter 上启用的断点画成灰色（IntelliJ 的 breakpointMuted / breakpointMethodMuted / breakpointFieldMuted），行不再加红底；禁用的仍是空心 | ✅ |
| Run 菜单里的 Mute Breakpoints 勾选项（和工具栏按钮同步）；静音状态跨重启保留（设置目录下的 `breakpoints-muted`；断点本身是全局保存的，静音也跟着全局，不按项目分） | ✅ |

Linux 实测（Xvfb，calc 示例）：在 `totals()` 循环体第 34 行设断点，调试后在 `i = 0` 停下；点 Mute Breakpoints，断点变灰，按 F9 后剩下两次循环不再停，测试直接跑完通过。

## 46. 控制台：Build Output / Run / Debug Console（2026-10-16）

照 IntelliJ 的 `ConsoleViewImpl`：控制台是一个只读编辑器，而不是一行行独立的文字。代码：`src/ui/console_view.rs`（控制台组件）、`src/domain/console_links.rs`（超链接识别，对应 IntelliJ 的 `UrlFilter` 和文件路径过滤器）。

| 功能 | 状态 |
|---|---|
| 鼠标拖动跨行连续选中（和编辑器一样，行与行之间没有间隔），双击选词，Ctrl+A 全选、Ctrl+C 复制，Ctrl+F 在输出里查找 | ✅ |
| 超链接：网址（`https://docs.gradle.org/…`，点击用浏览器打开）；源码路径带行列（`/src/Foo.kt:12:5`、Windows 的 `file:///C:/…/Foo.kt:12:5`、`Foo.kt: (12, 5)`、javac 的 `Foo.java:7: error`，以及 html / txt 报告），点击打开文件并跳到对应行；拖选时不算点击 | ✅ |
| 颜色：Gradle 的失败行（`FAILURE`、`e: `、`: error:`、`FAILED`）为红色，Run 控制台的命令为灰色、错误为红色 | ✅ |
| 跟随末尾（照 `ConsoleViewImpl.isStickingToEnd`）：视图在最底部时新输出自动跟随；往上滚了就停在原处，滚回最底部或点 Scroll to the End 恢复跟随；Logcat 从开头丢弃旧行时视图停在同样的行上 | ✅ |
| 用在 Build Output 的右侧、Run 的 app 控制台、Debug 的 Console 标签 | ✅ |
| Logcat 的日志也在这种控制台里（Android Studio 的 Logcat 同样是编辑器）：拖选跨行复制、Ctrl+F 查找；列和以前一样（时间、pid-tid、按哈希着色的 tag、包名、带底色的等级标签、按等级着色的消息），网址和堆栈帧的 `Foo.kt:42` 是链接（点击打开项目里的源文件并跳到那一行）；新日志追加在末尾，缓冲区满时从开头丢弃旧行，而不是整体重绘；改过滤器、Standard / Compact、Clear 时整体重建；Soft-Wrap、Scroll to the End 按钮照常 | ✅ |
| 控制台左侧的竖工具条（照 AS 的 Run / Build 控制台）：Soft-Wrap（开关）、Scroll to the End、Clear All（Build Output 清掉输出文字、问题列表保留；Run 清掉 app 控制台）；Debug 的 Console 只有前两个 | ✅ |
| ANSI 转义码（照 `AnsiEscapeDecoder`）：SGR 的 16 色（Darcula / Light 两套配色）、256 色、24 位真彩色，粗体、暗淡、斜体、下划线、反色，样式跨行延续；其他控制序列（光标移动、清行、OSC 标题）去掉；`\r` 回车覆盖本行（进度条只留最后一次）。代码：`src/domain/ansi.rs` | ✅ |
| 输出上限（照 IntelliJ 的 cycle buffer，`idea.cycle.buffer.size` 默认 1024 KB）：Build / Run / Debug 控制台超过 1 MB 时从开头丢弃最旧的行（Logcat 有自己的缓冲区） | ✅ |
| 可设置的缓冲区大小（2026-10-29）：照 IntelliJ 的 Settings › Editor › General › Console › “Override console cycle buffer size (1024 KB)”，勾上后填 KB 数，Build / Run / Debug 控制台超过它时从开头丢弃旧行；不勾时仍是 1024 KB。存为 settings.conf 的 `console_buffer_kb`（0 为不覆盖）。Linux 实测：设置里搜 “cycle buffer” 定位到这一项，勾上填 1，OK 后 settings.conf 写入 `console_buffer_kb=1`；丢弃旧行沿用原来按 1 MB 截断的代码，只是上限换成设置值（dbg 工程的构建输出不到 1 KB，没能在界面上看到截断） | ✅ |
| OSC 8 超链接（2026-10-29）：程序输出里的 `ESC ] 8 ; ; URI ST 文字 ESC ] 8 ; ; ST`（`ls --hyperlink`、新版 gcc / cargo 等会输出）在 Build / Run / Debug 控制台里显示成带下划线的链接文字，网址点击用浏览器打开，`file://` 打开文件（主机名去掉、`%20` 等解码）；和文本里认出的网址重叠时以 OSC 8 的为准。代码：`ansi::decode_links`、`console_links::hyperlink`。Linux 实测：dbg 的 build.gradle.kts 里让 help 任务打印一个网址链接和一个 `file://host…/Calc.java` 链接，Ctrl+F9 后 Build Output 显示 “Docs: the guide and Calc source end”，两段带下划线，点 “Calc source” 打开 Calc.java | ✅ |
| Print | ⬜ |

同时修复：未同步过的 Gradle 工程，根目录 `build.gradle(.kts)` 里写了 `alias(libs.plugins.android.application) apply false`（只声明插件、不应用），会被误判成 Application 模块。运行配置因此变成以根工程命名（如 “mytv-android”），构建任务成了 `:assembleDebug`，Gradle 报 “Cannot locate tasks that match ':assembleDebug'”。现在判断模块类型时会忽略带 `apply false` / `apply(false)` 的行，运行配置是 `app`，任务是 `:app:assembleDebug`。

Linux 实测（Xvfb，calc 示例，故意删掉一个分号）：Ctrl+F9 后 Build Output 右侧显示 Gradle 输出，失败行为红色，`Calc.java:4` 路径和 `file:///…/problems-report.html` 带下划线；点击 `Calc.java:4` 链接打开 `Calc.java` 并定位到第 4 行；跨 4 行拖选后 Ctrl+C，粘贴到 Commit Message 得到完整的多行文本。（Xvfb 没有窗口管理器，窗口不会被激活，编辑器不画选区高亮，这一点只能在桌面上看。）calc 构建成功后，Build Output 控制台左侧有 Soft-Wrap / Scroll to the End / Clear All 三个按钮，点 Clear All 输出清空，左边的构建状态保留。

## 47. 没有源码的库：反编译存根（2026-10-16）

照 IntelliJ 打开没有源码的库时的 “Decompiled .class file”：Gradle 缓存里某个依赖没有 `-sources.jar` 时，读取它的 class 文件（`.aar` 里的 `classes.jar`，或者 `.jar`），生成方法体为 `{ /* compiled code */ }` 的存根源码，和源码一样建索引，Ctrl+点击、Go to Class、Find Usages 都能走到它（只读）。代码：`src/domain/class_stub.rs`（class 文件解析和存根生成）、`index::libraries::decompile_stubs`（按归档的大小和修改时间缓存到 `decompiled/` 下）。

| 功能 | 状态 |
|---|---|
| 解析 class 文件：常量池、类名、父类和接口、public / protected 的字段和方法（跳过 synthetic、bridge 和 Kotlin 生成的 `$default`、`access$` 方法） | ✅ |
| Kotlin 编译的类（带 `kotlin.Metadata`）生成 `.kt` 存根：文件门面类 `BoxKt` 变成顶层函数，`getX()` / `isX()` 变成 `val` / `var` 属性，带 `INSTANCE` 的类是 `object`，`$Companion` 是 `companion object`，以及 interface / enum class / annotation class / abstract / open；类型映射成 Kotlin 名字（`Int`、`String`、`IntArray`、`Array<T>`、`Function1<*>`） | ✅ |
| 其他类生成 `.java` 存根：修饰符、extends / implements、字段、构造方法、方法（varargs 为 `T...`），嵌套类写在外层类里 | ✅ |
| 读 Kotlin 元数据（2026-10-29）：Kotlin 编译的类按 `kotlin.Metadata`（`d1` 的 protobuf 和字符串表）写存根，和源码里声明的一样：真实参数名、可空类型、泛型和类型参数界限（`<T : Comparable<T>>`、`out` / `in`、`reified`）、扩展接收者、默认值（`= COMPILED_CODE`，同 IntelliJ）、`vararg`、`suspend` / `inline` / `operator` / `infix`、函数类型（`(T) -> R`、`suspend CoroutineScope.() -> T`），`data` / `value` / `fun interface` / `sealed`、`companion object Key`；`@InlineOnly` 函数（如 `println`）也在；多文件门面（`CollectionsKt`）合并各部分的声明；`DefaultImpls` 等编译器生成的嵌套类不显示。没有元数据或读不出时照旧按字节码写。实测：kotlin-stdlib 2.0.21 的 950 个、kotlinx-coroutines 1.6.4 的 844 个带元数据的类全部解出；Linux 上依赖 coroutines（Gradle 缓存里只有 jar）时，`runBlocking(` 的 Parameter Info 显示 `context: CoroutineContext = COMPILED_CODE, block: suspend CoroutineScope.() -> T` | ✅ |
| Java 类没有参数名（编译时没加 `-parameters`），参数仍写成 `p0`、`p1`…（IntelliJ 同样如此） | ⬜ |
| 编辑器顶部的提示条 “Decompiled .class file: no sources were found for group:artifact:version” 和 **Download Sources**：依次从 Google Maven、Maven Central 下载 `-sources.jar`，存进 Gradle 缓存里这个版本的目录，重新扫描库，源码解压出来后打开这个类的源码并关掉存根标签页（同 IntelliJ 用源码替换反编译视图）；下载失败时在提示条上写出原因 | ✅ |
| Java 泛型（2026-10-29）：类、方法、字段的 `Signature` 属性写进 Java 存根：类型参数和界限（`<T extends Comparable<? super T>>`）、父类和接口的类型实参、通配符（`? extends E`、`?`）、嵌套类（`Map.Entry<K, V>`）、泛型数组和 varargs（`T...`）；参数个数和描述符对不上时（内部类、枚举的构造方法）退回描述符。实测：guava 33.4.6 的 9188 个签名全部解出；Linux 上依赖 guava（只有 jar）时打开 ImmutableList 显示 `public abstract class ImmutableList<E> extends ImmutableCollection<E> implements List<E>, RandomAccess`、`public static <E> ImmutableList<E> of(E p0)` | ✅ |
| Download Sources 后停在同一个成员上（2026-10-29）：打开的源码定位到存根里光标所在的声明（最内层的类 / 方法 / 字段，按名字和所在类匹配，重载按出现顺序对应），不在声明里时仍在文件开头（`symbols::same_member`）。Linux 实测：guava 的 ImmutableList 存根里光标放在三个参数的 `of(E p0, E p1, E p2)` 上点 Download Sources，从 Maven Central 下载后打开 `ImmutableList.java` 第 116 行 `of(E e1, E e2, E e3)` | ✅ |
| 一次下载所有库的源码（2026-10-29）：Build › Download Sources（同 Gradle 工具窗口的 Download Sources），把所有显示为反编译存根的库（`libraries::decompiled_coordinates`）的 `-sources.jar` 依次下载进 Gradle 缓存，然后重新扫描库；开始和结束各一个通知（“Downloaded the sources of N libraries”，找不到的列出原因，都有源码时 “Every library already has its sources”）。Linux 实测：依赖 guava 33.4.6-jre 且缓存里只有 jar，Build › Download Sources 后通知 “Downloaded the sources of 1 library”，源码 jar 出现在 Gradle 缓存里 | ✅ |

Linux 实测（Xvfb）：Kotlin 工程依赖 `com.google.code.gson:gson:2.11.0`（Gradle 缓存里只有 jar，没有源码包），`import com.google.gson.Gson` 后按住 Ctrl 点 `Gson()`，打开只读的 `Gson.java` 存根（面包屑显示 `Gradle: com.google.code.gson:gson:2.11.0`），光标停在构造方法 `public Gson() { /* compiled code */ }`，下面列出 `toJson(Object p0)` 等方法；顶部提示条点 Download Sources，`gson-2.11.0-sources.jar` 下载到 Gradle 缓存，约 20 秒后标签页换成带版权头和 import 的真正 `Gson.java`。

## 48. Change Signature（Ctrl+F6，2026-10-16）

照 IntelliJ 的 Refactor › Change Signature（Kotlin 的 `KotlinChangeSignatureHandler`、Java 的 `ChangeSignatureHandler`）：光标在函数名或函数体里按 Ctrl+F6（macOS ⌘F6），对话框里改名字、返回类型和参数（改名、改类型、增删、上下移动），函数声明、函数体里改名参数的用法以及项目里的调用一起改。代码：`src/domain/change_signature.rs`（声明、用法和每个调用的编辑）、`src/index/change_signature.rs`（语法树分析）、`src/ui/change_signature_dialog.rs`。

| 功能 | 状态 |
|---|---|
| 分析：光标所在的最内层函数（Kotlin `fun`、Java 方法和构造方法），每个参数原样的文本、修饰符（`vararg`、`final`、注解）、类型、Kotlin 默认值，以及它在函数体里的用法（按作用域，同名的局部变量不算） | ✅ |
| 对话框：Name、Return type（Kotlin 留空即去掉返回类型）、参数表（Name / Type / 新增参数的 Default value (for calls)），+ − ↑ ↓ 按钮，Signature Preview，将更新的调用数；名字非法、参数重名、缺类型、新参数缺默认值时显示原因（错误行始终占位，对话框不跳动）；新增参数时焦点放到新行 | ✅ |
| 声明：没改的参数保持原文（修饰符、默认值、注解都在），改了的按语言重写；参数原本每行一个时保持每行一个；返回类型增删改 | ✅ |
| 调用：按新顺序排列实参，删掉的参数去掉，新参数填默认值；Kotlin 调用里原本用命名实参、或者顺序变了又有命名实参、或者省略了有默认值的参数时，后面的实参写成命名实参；函数改名时调用处一起改；其他 .kt / .java 文件里的调用直接写盘并刷新 | ✅ |
| 只改这个函数的调用（2026-10-29）：同名同参数个数的调用按 Go to Declaration 的解析判断，解析到别的类的同名方法时不改（同 Rename 的语义匹配；父类 / 子类的同名方法算这个函数，解析不出的照旧算）；Inline Function、Introduce Parameter 同样。Linux 实测：`Cart.total` 和 `Till.total` 签名相同，对 `Cart.total` 改名 `sum`，对话框显示 “1 call will be updated”，`cart.total(10.0, 3)` 变成 `cart.sum(10.0, 3)`，`till.total(1.0, 2)` 不变 | ✅ |
| Java 构造方法的调用（2026-10-29）：`new A(…)`、`new A<>(…)`、`new p.A(…)`，本类的 `this(…)` 和子类的 `super(…)`（Introduce Parameter 同样适用） | ✅ |
| 同名类按包区分（2026-10-29，Go to Declaration、Rename、Find Usages 同样适用）：照编译器的顺序看 `p.A` 限定名、单类型 import、本文件的包、`import p.*`；Java 的 `new A(…)` 上 Ctrl+B 直接到构造方法 | ✅ |
| Kotlin 的尾随 lambda（2026-10-29）：`f(2) { … }` 和不带括号的 `f { … }` 算作最后一个参数的实参；lambda 参数仍是最后一个时留在括号外（需要时补上括号，`each { }` → `each(0) { }`），移到前面或后面再加参数时放进括号（`f({ … }, 2)`，原来有命名实参时写成 `block = { … }`）；Introduce Parameter 加在 lambda 后面时同样放进括号，Inline Function 把 lambda 当作实参 | ✅ |
| Kotlin 构造方法（2026-10-29）：光标在类头（主构造方法）或 `constructor(…)` 里按 Ctrl+F6；调用处包括 `A(…)`、子类的 `: A(…)`、次构造方法的 `: this(…)` / `: super(…)`；`val` / `var` 参数也是属性，在这里改名或删除时提示改用 Rename / Safe Delete；普通参数在属性初始值和 `init` 块里的用法跟着改名；预览写成 `constructor A(…)` | ✅ |
| 覆盖方法一起改（2026-10-29）：父类型 / 子类型里同名、同参数个数的方法（Kotlin `override fun`、Java 覆盖方法、接口里的声明）的声明和参数用法跟着改，它们没改的参数名、类型和返回类型保持自己的；同一个类里的重载和无关类的同名方法不动 | ✅ |
| 方法引用（2026-10-29）：改名时 Kotlin 的 `x::name`、`Type::name` 和 Java 的 `this::name`、`Type::name` 一起改名（`Type::new` 不算）；Inline Function 遇到引用时拒绝（"gross is used as a reference (::gross)"），Introduce Parameter 不给引用加实参 | ✅ |
| Visibility（2026-10-29）：对话框里的下拉框，Kotlin 是 public / internal / protected / private，Java 是 public / protected / package-private / private；改了就重写声明上的修饰符（public / package-private 写成不写，新加的放在注解之后、其他修饰符之前），预览一起显示；覆盖方法保留自己的可见性；Kotlin 主构造方法的不可改。Linux 实测：Calc.java 的 `add` 选 private 后变成 `private int add(int a, int b)` | ✅ |
| Delegate via overloading method（2026-10-29，Java）：勾上后旧签名的方法保留下来（注解、修饰符照旧），方法体只是调用新方法（`return add(a, b, 1);`，新参数填对话框里的默认值，void 不写 return，构造方法写 `this(…)`），新方法放在它后面；调用处都不改（对话框里写 “The calls keep the old signature”）。Linux 实测：Calc.java 的 `add(int a, int b)` 加参数 `scale`（默认 1）并勾上，得到委托的 `add(int a, int b)` 和新的 `add(int a, int b, int scale)`，CalcTest 里的 `calc.add(1, 2)` 不变 | ✅ |
| 异常列表（2026-10-29，Java）：对话框的 Exceptions 输入框（逗号分隔，初值是原来的 `throws`），改了就重写 `throws` 子句（原来没有时加在参数表之后，清空时连同前面的空格去掉），预览一起显示；覆盖方法保留自己的。Linux 实测：Calc.java 的 `add` 填 `java.io.IOException` 后变成 `public int add(int a, int b) throws java.io.IOException {` | ✅ |

Linux 实测（Xvfb）：Kotlin 工程里 `Cart.total(price: Double, count: Int): Double` 按 Ctrl+F6，改名 `sum`，把 `count` 上移，新增 `tax: Double`（调用处默认值 `0.0`），Refactor 后声明是 `fun sum(count: Int, price: Double, tax: Double): Double`，同文件的 `total(1.0, 2)` 变成 `sum(2, 1.0, 0.0)`，Main.kt 的 `cart.total(10.0, 3)` 和 `cart.total(count = 1, price = 2.0)` 变成 `cart.sum(3, 10.0, 0.0)` 和 `cart.sum(count = 1, price = 2.0, tax = 0.0)`。

Linux 实测（Xvfb，`si` Java 工程，2026-10-29）：`Box` 有 `Box(int size)` 和 `Box() { this(1); }`，另一个包里 `Crate extends Box` 的构造方法写 `super(2)`、方法里 `new Box(3)`；在 `Box(int size)` 上按 Ctrl+F6，对话框显示 "3 calls will be updated"，加参数 `label: String`（调用处 `"box"`），Refactor 后声明是 `Box(int size, String label)`，三处调用变成 `this(1, "box")`、`super(2, "box")`、`new Box(3, "box")`。再在 `com.example.model` 和 `com.example.util` 各放一个 `Box`，`Crate` 里 `import com.example.util.Box` 后写 `new Box(3)`：Ctrl+B 直接打开 util 的构造方法；在 model 的 `Box(int size)` 上按 Ctrl+F6 显示 "No calls found"。

Linux 实测（Xvfb，`pi2` Kotlin 工程，2026-10-29）：`fun repeatIt(times: Int, block: () -> Unit)`，调用 `repeatIt(2) { println("a") }` 和多行的 `repeatIt(times = 1) { … }`；Ctrl+F6 把 `block` 上移，Refactor 后是 `repeatIt({ println("a") }, 2)` 和 `repeatIt(block = { … }, times = 1)`。另一个文件 `open class Cart(private val rate: Double, count: Int)`，有 `constructor(label: String) : this(1.0, label.length)`、`val doubled = count * 2`、`class BigCart : Cart(2.0, 10)`、`Cart(3.0, 1)`：光标在类名上按 Ctrl+F6，显示 "3 calls will be updated"，`count` 改名 `items`、加 `tax: Double`（调用处 `0.0`）后，类头、`this(…)`、`: Cart(…)`、`Cart(…)` 和 `val doubled = items * 2` 都跟着改；把 `rate` 改名时对话框提示 "Property 'rate' can't be renamed here; use Rename (Shift+F6)"。再一个例子：`interface Shape { fun area(scale: Double): Double }`，`open class Square : Shape` 的 `override fun area(scale: Double)`，另一个文件里 `class Tile : Square()` 的 `override fun area(s: Double)`，无关的 `class Room` 也有 `fun area(scale: Double)`；在 `Shape.area` 上按 Ctrl+F6 加参数 `unit: String`（调用处 `"m"`），Refactor 后 Shape、Square、Tile（仍叫 `s`）的声明都加了 `unit: String`，`s.area(2.0, "m")` 改了，`Room.area` 和 `r.area(3.0)` 不动。`class Prices { fun withTax(price: Double) }`，`list.map(p::withTax) + p.withTax(1.0)`：Ctrl+F6 改名 `gross` 后两处都变成 `gross`；在 `gross` 上按 Ctrl+Alt+N 选 Inline All and Remove，提示 "Cannot perform refactoring. gross is used as a reference (::gross)"，文件不变。

## 49. 基本编辑操作：复制行、注释、移动行、扩大选区…（2026-10-17）

照 IntelliJ 默认键位（Default / macOS keymap）补上编辑器里最常用的一组操作，每个都是一次可撤销的修改。代码：`src/domain/line_edit.rs`（纯文本 + 选区的编辑）、`src/index/selection.rs`（按语法树扩大选区）、`src/ui/file_editor/editing.rs`。

| 操作 | 键 | 状态 |
|---|---|---|
| Duplicate Line or Selection：没选中时复制当前行到下方（光标跟到新行），选中时在后面复制一份并选中它 | Ctrl+D / ⌘D | ✅ |
| Comment with Line Comment：选中的各行（或当前行）在第一列加 `//`（Python、YAML、properties 用 `#`，SQL 用 `--`；XML 每行包成 `<!-- … -->`），全部已注释时去掉；没选中时光标移到下一行 | Ctrl+/ / ⌘/ | ✅ |
| Comment with Block Comment：选区包成 `/* … */`（XML `<!-- … -->`），已是块注释时去掉；没选中时插入空注释、光标在中间 | Ctrl+Shift+/ / ⌥⌘/ | ✅ |
| Move Line Up / Down：选中的行（或当前行）和上 / 下一行交换，选区跟着走 | Alt+Shift+↑/↓ | ✅ |
| Extend Selection：单词 → 外层语法节点逐级扩大，括号 / 花括号先选内部内容再选整体，最后是全文；没有语法时按行、全文 | Ctrl+W / ⌥↑ | ✅ |
| Shrink Selection：按扩大的步骤退回 | Ctrl+Shift+W / ⌥↓ | ✅ |
| Join Lines：下一行（或选中的行）接到当前行末尾，去掉缩进、用一个空格连接（括号边不加空格） | Ctrl+Shift+J | ✅ |
| Start New Line：在当前行下面开新行并缩进（行末是 `{` 时多缩进一级） | Shift+Enter | ✅ |
| Complete Current Statement（2026-12-06，照 IntelliJ smart enter 的测试用例）：Java / Kotlin 里补全光标所在行的语句：关上没关的括号、方括号和字符串，Java 加 `;`、`case 1` 加 `:`；`if` / `while` / `for` / `switch` / `when` / `catch` 补条件括号和代码块（条件为空时光标进括号），`else` / `try` / `finally` / `init` 补代码块，函数补 `()` 和函数体（`abstract`、接口里的、`= 表达式` 的不补，Java 的加 `;`），`class Foo` 补类体；行末已有 `{` 时在块里开新行，块没关时补 `}`。改了东西时光标停在语句末尾，没什么可补时在下一行开新行。其他语言等同 Start New Line。Kotlin `when` 块里的分支（`1`、`1, 2`、`is A`、`else`、`1 ->`）补 ` -> {` 和代码块（2026-12-06）。没做：跨多行的语句、`do … while` 的条件补全。Linux 实测 | Ctrl+Shift+Enter / ⇧⌘Enter | 🟡 |
| Toggle Case：选区（或光标处的单词）转大写，已全大写时转小写 | Ctrl+Shift+U / ⌘⇧U | ✅ |
| Move Statement Up / Down：光标所在行开始的整个语句 / 声明（多行的函数、类一起）和同一块里的上 / 下一个交换，中间的空行留在原处；到块的边上不动；没有语法的文件按行移动（`src/index/selection.rs::move_statement`） | Ctrl+Shift+↑/↓ / ⌘⇧↑/↓ | ✅ |
| Move Element Left / Right：光标所在的参数、实参、列表项和同一个逗号分隔列表里的前 / 后一个交换（Kotlin 参数连默认值一起），光标跟着走；嵌套时取最里层的列表（`src/index/selection.rs::move_element`） | Ctrl+Alt+Shift+←/→ / ⌥⌘⇧←/→ | ✅ |
| Code › Folding：Collapse（光标处最里层的可折叠区域，再按折外面一层，光标移到折叠的首行）/ Expand（光标处折起的区域）；Collapse All / Expand All（vendor 的编辑器补了 `fold_at_line` / `fold_all`，标 `Junction:`） | Ctrl+- / Ctrl+=，Ctrl+Shift+- / Ctrl+Shift+=（⌘ 同理） | ✅ |
| Code › Folding：Expand Recursively / Collapse Recursively（2026-12-10，照 IntelliJ 的 `BaseFoldingHandler.getFoldRegionsForCaret`：光标所在行开头的折叠区，没有时取包住光标、状态相反的最里层那个，连同里面所有的折叠区一起展开 / 折叠）；Expand to Level ▸ 1–5（光标处的折叠区，第 N 层折起、更浅的展开、更深的不动，照 `BaseExpandToLevelAction`）、Expand All to Level ▸ 1–5（整个文件）。也在编辑器右键 Folding 子菜单和 keymap 里（`src/domain/fold_levels.rs`，vendor 编辑器补了 `fold_regions` / `set_folds`）。Linux 实测（Xvfb，nowinandroid 的 OfflineFirstNewsRepository.kt：54 行 Ctrl+Alt+- 把类体折成 `{...}`，Ctrl+Alt+= 连同各方法一起展开；Expand All to Level ▸ 1 展开版权头、import 和类，方法折起） | Ctrl+Alt+- / Ctrl+Alt+=（macOS ⌘⌥- / ⌘⌥=），Expand to Level 1–5：Ctrl+NumPad * 后按数字，Expand All to Level：Ctrl+Shift+NumPad * 后按数字（Linux 上小键盘组合键原来带 Shift 的认不出，一并修了） | ✅ |
| 默认折叠（2026-12-04，IntelliJ 的 Code Folding › Fold by default）：打开文件时文件开头的块注释（版权头）和顶层 import 列表折起来；Settings › Editor › General › Code Folding › Fold by default 的 File header / Imports 可关，默认都开（同 `CodeFoldingSettings`）。光标被 Go to Line、Go to Declaration、搜索结果等移进折起的区域时自动展开；光标不动时点 gutter 箭头折起则保持折叠。Java 的 import（2026-12-04 补）：顶层连在一起的 `import_declaration`（中间可以有空行）合成一个折叠范围；后台解析的大文件等解析完再折。不做：连续 `//` 行组成的文件头、折起时显示成一行 `/* ... */`（vendor 编辑器的折叠保留首尾两行）。Linux Xvfb 实测 | — | ✅ |
| 折叠收成一行占位（2026-12-06，同 IntelliJ 的折叠占位）：折起来的区域连最后一行一起藏起来，在首行显示灰底占位：import 列表 `import ...`，Kotlin 块注释 `/ 第一行内容 .../`，KDoc / Javadoc `/** 第一行内容 ...*/`，Java 块注释 `/*...*/`，代码块 / 类体 / lambda `{...}`，多行参数 `(...)`、`[...]`，占位后面接着显示末行剩下的文字（如 `) : ViewModel() {`）；连着的折叠排在同一行：`class X constructor(...) : ViewModel() {...}`。类、函数前面有注解或多行参数时折的是 `{ }` 体（同 IntelliJ），不再从注解行折整个声明。点占位展开；←/→ 把占位当一个字符跨过，↑/↓ 落在占位前后，Home / End 到这一行显示出来的头尾，选区、当前行高亮跟着占位走。Kotlin 表达式体函数（`fun f(…) = …`）照 `KotlinFoldingBuilder.getRangeToFold` 从 body 前最近的换行处（参数表跨行时是它的 `(`）折到 body 末尾，显示成 `override fun getNewsResources {...}`，以前首行后面空着、末行 `.map { … }` 露在外面（2026-12-10）。折起的行里的 gutter 图标（实现 / 覆盖、书签、运行测试、Compose 预览、断点、覆盖率）不再画到折叠后面那一行（2026-12-10，同 IntelliJ）。其他折叠（XML 元素等）仍露出首尾两行。占位颜色取 New UI 配色的 FOLDED_TEXT_ATTRIBUTES（深色 #868991 / #393b40，浅色 #414d41 / #e9f5e6）。代码在 vendor 的 `display_map/fold_placeholder.rs`，改动处标 `Junction:` | | ✅（Linux 实测 nowinandroid 的 InterestsViewModel.kt；软换行的首行只按第一行画占位） |
| Move Statement 移进 / 移出块（2026-10-29）：函数体里的语句往下碰到 if / for / while / try / 带 lambda 的调用时移进它的 `{` 之后，往上碰到时移进它的 `}` 之前；在块的边上移出到所属语句的前 / 后，或者移进相邻的 `} else {` / `} catch (…) {` 块；行按新位置重新缩进，函数体的边上不动。Linux 实测：Calc.java 的 `int sum = a + b;` 下面是 `if (sum > 10) { total = 0; }`，Ctrl+Shift+↓ 后它成了 if 块的第一行（多缩进一级），Ctrl+Shift+↑ 又回到 if 前；`total += sum;` 上按 Ctrl+Shift+↑ 进到 `total = 0;` 后面 | Ctrl+Shift+↑/↓ | ✅ |
| 注释的位置按代码风格设置（2026-10-29）：Settings › Editor › Code Style 里 Java / Kotlin / Groovy 各有 “Code Generation › Comment Code”：Line comment at first column（默认勾，和以前一样加在第一列）、Add a space at line comment start（默认不勾）；不在第一列时 `//` 加在所选各行最小的缩进处（各行的 `//` 对齐），加空格时取消注释也把那个空格去掉。存为 `code_style_java_comments=false,true`（默认时不写）。Linux 实测：Java 改成不在第一列 + 加空格，Calc.java 的 `total += sum;` 上 Ctrl+/ 变成 `        // total += sum;`，选中两行再按两次回到原样 | Ctrl+/ | ✅ |
| 多光标（2026-11-05）：Alt+点击加光标；Add Selection for Next Occurrence（Alt+J，macOS ⌃G）：光标没选中时先选中所在的词（多个光标各选各的），再按把选中文本的下一处（从最新的选区往后，到底回到开头，跳过已选的）加一个选区并滚过去，选中的是整个词时只找整词，大小写敏感；Unselect Occurrence（Shift+Alt+J，⌃⇧G）去掉最新加的；Select All Occurrences（Ctrl+Alt+Shift+J，⌃⌘G）选中全部，光标所在那处为当前选区；Esc 收回到一个光标（补全弹窗开着时先关弹窗）；多个光标时输入、删除各处同时改（`domain::occurrences`，vendor 的 `selection_ranges` / `add_selection_range` / `remove_active_selection` / `set_selection_ranges`）。Linux 实测：`sum` 上按 3 次 Alt+J 选中三处、Shift+Alt+J 去掉最后一处，输入 `total2` 改了两处；`total` 上 Ctrl+Alt+Shift+J 改了三处（`total2` 不动） | Alt+J / Shift+Alt+J / Ctrl+Alt+Shift+J | ✅ |
| 多光标下的行操作（2026-11-05）：Duplicate Line（Ctrl+D）、Comment with Line / Block Comment、Toggle Case、Start New Line 在每个光标处各做一次（从后往前，同一行上的几个光标只做一次），光标跟着各自的结果，一次可撤销（`line_edit::each`）。Linux 实测：第 9、13 行各一个光标，Ctrl+D 两行都复制、光标到副本上，Ctrl+/ 两个副本都注释掉，Ctrl+Z 一次撤销 | | ✅ |
| 多光标下的 Move Line / Move Statement 和 Extend Selection（2026-11-05）：每个光标的行（语句）各移一行，相邻行上的光标作为一整块一起移，有一个光标已在顶 / 底时都不动，一次可撤销（`line_edit::each_move`）；Ctrl+W 让每个选区各扩大一步（多光标时没有 Shrink 的步骤）。Linux 实测：第 7、8 行各一个光标按 Alt+Shift+↑，两行一起移到 `public int add` 上面，Ctrl+Z 一次恢复；第 7、9 行的 `sum` 上各一个光标按 Ctrl+W 再输入 `W`，两处都换成 `W` | | ✅ |
| 多光标下的 Join Lines 和 Move Element Left / Right（2026-11-05）：每个光标各做一次（Join Lines 同一行上的光标只做一次），一次可撤销。Linux 实测：第 4、10 行（下面各是空行）各一个光标按 Ctrl+Shift+J，两处空行都并掉 | | ✅ |
| 多光标下的 Shrink Selection（2026-11-09）：多光标时 Extend Selection 记下每一步所有光标的选区，Shrink Selection 一起退回一步；扩大时合并成一个的选区退回时恢复成原来的几个。Linux 实测：第 2、3 行各一个光标在 `this` 上，Ctrl+W 三次扩大到整条声明和 `best = this[i]`，Ctrl+Shift+W 两次依次退回 `this[0]` / `this[i]` 和 `this` / `this` | | ✅ |

Linux 实测（Xvfb，Kotlin 文件）：光标在 `return price * rate …` 行，Ctrl+D 复制出第 6 行，Ctrl+/ 把它注释成 `//        return …` 并把光标移到 `}`，Alt+Shift+↑ 把 `}` 移到注释行上面；三次 Ctrl+Z 逐个撤销。Shapes.kt 里光标在 `class Tile : Square()` 上按 Ctrl+Shift+↑，它整个跳到四行的 `open class Square … { … }` 前面；再按两次 Ctrl+Shift+↓，依次越过 Square 和 `class Disc`。Main.kt 里光标在 `cart.total(count = 1, price = 2.0)` 的 `count` 上按 Ctrl+Alt+Shift+→，变成 `total(price = 2.0, count = 1)`。Cart.kt 光标在 `return` 行：Ctrl+- 折起 `total`，再按折起整个类，Ctrl+= 展开类（`total` 仍折着）；Ctrl+Shift+- 全部折起，Ctrl+Shift+= 全部展开。光标在 `rate` 上连按三次 Ctrl+W，选区依次是 `rate`、`price * rate`、`price * rate * count`。

## 50. Call Hierarchy（Ctrl+Alt+H，2026-10-17）

照 IntelliJ 的 Hierarchy 工具窗口（右侧）做调用层级：光标所在的函数作根，下面是调用它的函数（"Callers of Cart.total"），每层点开再查它的调用者。代码：`src/index/call_hierarchy.rs`（调用点所在的函数 / 类 / 文件）、`src/ui/hierarchy_view.rs`。

| 功能 | 状态 |
|---|---|
| Ctrl+Alt+H / Find Action Call Hierarchy：光标所在函数的调用者树（Kotlin、Java） | ✅ |
| 调用者按所在函数分组，显示为 `类.函数()`，多处调用显示 `(N usages)`；不在函数里的调用（字段初始化、顶层）归到类或文件 | ✅ |
| 逐层展开（按需查找），递归调用标 "recursive call" 不再展开；查不到调用者时去掉展开箭头 | ✅ |
| 双击打开调用位置（根节点打开声明） | ✅ |
| Callee Hierarchy：工具栏切换调用者 / 被调用者方向（图标同 IntelliJ，用 Supertypes / Subtypes）；被调用者是函数体里的调用（Kotlin 调用和构造、Java 方法调用和 `new`），解析到声明后按函数分组，同样逐层展开；双击打开被调用的声明；Ctrl+Alt+H 总是从调用者方向开始 | ✅ |
| 作用域过滤（2026-10-29）：工具栏的下拉框，All / Project Production Files / Project Test Files / This Class（按钮上显示短名），每一层的调用者 / 被调用者都按它过滤，切换时不重新查找；This Class 按 `类.函数` 的类名（顶层函数按文件）。Linux 实测：Calc.add 的调用者 `CalcTest.adds()` 在 Production 下消失、箭头也去掉，Test 下又出现 | ✅ |
| 找不到声明的调用（如没有索引的标准库）显示出来（2026-10-29）：Callee Hierarchy 里按名字归成一项，排在能解析的被调用者后面，标注 “(declaration not found)”，不能展开，双击打开第一处调用。Linux 实测：Calc.add 里调用 `System.out.println`、`Math.max` 和自己的 `log()`，Callee Hierarchy 列出 `Calc.log() (2 usages) (Calc.java)`、`println() (4 usages) (declaration not found)`、`max() (2 usages) (declaration not found)`，双击 println 跳到第 9 行 20 列 | ✅ |

Linux 实测（Xvfb，`ip` 工程）：光标在 `Cart.total` 上按 Ctrl+Alt+H，右侧显示 `Cart.total()` 下的 `Cart.use()` 和 `main() (2 usages) (Main.kt)`；展开 `Cart.use()` 没有调用者，箭头消失；双击 `main()` 打开 Main.kt 第 5 行 18 列的 `total`。在 Main.kt 的 `main` 上 Ctrl+Alt+H 再点 Callee Hierarchy，显示 `Cart() (Cart.kt)` 和 `Cart.total() (2 usages)`（第一次要等 kotlin-lsp 热身约 10 秒，之后不到 1 秒）；双击 Cart.total 打开 Cart.kt 第 4 行 9 列。

## 51. Type Hierarchy（Ctrl+H，2026-10-17）

和 Call Hierarchy 共用 Hierarchy 工具窗口，照 IntelliJ 的三种视图（工具栏切换，图标取自 intellij-community `expui/hierarchy`）。光标在类型名上（声明或引用）时用这个类型，否则用光标所在的类。代码：`src/index/hierarchy.rs`（`type_hierarchy`）、`src/index/call_hierarchy.rs`（`type_at`）、`src/ui/hierarchy_view.rs`。

| 功能 | 状态 |
|---|---|
| Ctrl+H / Find Action Type Hierarchy（编辑器输入框自己的 Ctrl+H 替换让给它，替换用 Ctrl+R） | ✅ |
| Type Hierarchy：父类链（跳过接口）从上到下排到当前类型，下面是它的全部子类型；打开时选中当前类型 | ✅ |
| Supertypes Hierarchy：当前类型继承 / 实现的全部类型，逐层向上；工程和库里找不到的类型灰色显示 | ✅ |
| Subtypes Hierarchy：继承当前类型的全部类型，逐层向下（工程的在前，库的在后） | ✅ |
| 类 / 抽象类 / 接口 / 枚举 / object 图标（Kotlin 带角标），名称后显示所在文件；双击打开声明，箭头折叠 / 展开 | ✅ |
| 类的父类链顶上是 `Any`（Kotlin）/ `Object`（Java），接口和枚举没有；库里索引到时可双击打开，否则灰色 | ✅ |
| 按包显示位置、作用域过滤（2026-10-29）：Kotlin / Java 类型名后显示包名 `(com.example.store)`（默认包不显示，其他语言仍是文件名）；工具栏和 Call Hierarchy 同一个作用域下拉框（All / Project Production Files / Project Test Files），工程外的类型和通往当前类型的那条链总是显示。Linux 实测：`Store` 的 Type Hierarchy 下有 `DiskStore (com.example.store)` 和测试目录里的 `FakeStore (com.example)`，Production 下只剩 DiskStore，Test 下只剩 FakeStore | ✅ |

Linux 实测（Xvfb，`ip` 工程里的 Shapes.kt：`Shape` ← `Base` ← `Square` ← `Tile`，`Disc : Base()`）：光标在 `Square` 类里按 Ctrl+H，显示 `Base › Square › Tile` 并选中 Square；Supertypes 显示 `Square › Base › Shape` 和灰色的 `Comparable`；Subtypes 显示 `Square › Tile`，双击 Tile 打开第 15 行。

## 52. Method Hierarchy（Ctrl+Shift+H，2026-10-17）

同一个 Hierarchy 工具窗口。光标所在方法的类往上找到最上层声明这个方法的类型（接口也算），从它开始列出全部子类型，每个类型前面照 IntelliJ 的图例标记（图标取自 intellij-community `hierarchy/`）：

| 标记 | 含义 |
|---|---|
| 绿色 + | 这个类型定义了该方法；双击打开这个方法 |
| 红色 − | 没有定义，从父类继承 |
| 红色 ! | 没有定义但应该定义：上层是接口或抽象方法、到这里还没有实现、而这个类不是抽象的 |

代码：`src/index/hierarchy.rs`（`method_hierarchy`）、`src/ui/hierarchy_view.rs`。Find Action 里也有 Method Hierarchy。

Linux 实测（Xvfb，Shapes.kt：`interface Shape { fun area() }`、`abstract class Base : Shape`、`Square : Base()` 实现 area、`Tile : Square()`、`Disc : Base()`）：光标在 `Square.area` 上按 Ctrl+Shift+H，显示 `+Shape › −Base › (!Disc, +Square › −Tile)`，选中 Square。

## 53. Recent Locations（Ctrl+Shift+E，2026-10-17）

照 IntelliJ 的 Recent Locations 弹窗：最近到过和改过的位置，新的在前，每项显示文件名、所在的函数或类（`Cart.total`）、位置前后几行代码（去掉公共缩进、带行号、语法着色）。代码：`src/ui/workspace/history.rs`（`RecentPlaces`）、`src/ui/recent_locations.rs`、`src/ui/workspace/navigation.rs`。

| 功能 | 状态 |
|---|---|
| 记录：跳转（Ctrl+B、Go to、Back / Forward、Ctrl+G）和切换文件时离开的位置，编辑时的位置（标 changed），打开弹窗时的当前位置；同一文件相距两行以内的合并成一个（保留 changed），最多 50 个 | ✅ |
| 弹窗：输入过滤（文件名、所在函数、代码）；↑/↓ 选择，Enter / 单击跳到该位置；默认选中当前位置的上一个 | ✅ |
| Show changed only 复选框，或在弹窗里再按 Ctrl+Shift+E 切换；标题随之变成 "Recently Changed Locations" | ✅ |
| Navigate 菜单项、Keymap 设置里的条目 | ✅ |
| Navigate › Last Edit Location（Ctrl+Shift+Backspace / ⌘⇧⌫）：跳到最近一次编辑的位置，在那里再按就往前一个编辑位置，到头提示 "No more edit locations" | ✅ |
| 重启后保留（随编辑器会话一起存，见 §56） | ✅ |
| 编辑时已记录位置的行号跟着移动：在它上面加了 / 删了几行，它就跟着下移 / 上移（按编辑前后的行数和光标所在行推算；IntelliJ 用 RangeMarker）；被删掉的行里的位置落到删除处 | ✅ |
| 删除某一项（2026-10-29）：弹窗里选中一项按 Delete（过滤框为空时；有字时 Delete 照常删字），这一项从列表和记录里去掉，重开弹窗、重启后也不再出现。Linux 实测：列表里 CalcTest.adds、Calc.add 两项，选中 Calc.add 按 Delete 只剩 CalcTest.adds，Esc 后再按 Ctrl+Shift+E 仍只有一项 | ✅ |
| 多光标或替换整段文本时精确跟踪（2026-11-09）：和断点一样按编辑前后文本的逐行 diff（`debugger::follow_lines`）移动，几个光标同时加删行、Reformat / 重构替换整段文本时位置都跟着它所在的行；被删掉的行里的位置落到删除处。Linux 实测：Big.kt 第 10 行记下位置，在第 3、18 行各放一个光标 Ctrl+D，Recent Locations 里这一项仍是 `line 10` 那一行（第 11 行） | ✅ |

Linux 实测（Xvfb，`ip` 工程）：在 Cart.kt 的 `use` 上 Ctrl+B 跳到 `total`，打开 Main.kt 在第 6 行末尾输入 ` // hi`，再打开 Shapes.kt；Ctrl+Shift+E 列出 Shapes.kt（Tile）、Main.kt（main，changed，三行代码含 `// hi`）、Cart.kt（Cart.total）、Cart.kt（Cart.use）；再按 Ctrl+Shift+E 只剩 Main.kt；输入 `cart` 过滤出含 cart 的三项；↓ Enter 打开 Cart.kt 第 4 行第 9 列。Last Edit Location：在 Cart.kt 第 8 行、Main.kt 第 6 行各改一处后切到 Shapes.kt，连按 Ctrl+Shift+Backspace 依次到 Main.kt 6:53、Cart.kt 8:35，第三次提示没有更多。

## 54. Inline Variable / Function（Ctrl+Alt+N，2026-10-17）

照 IntelliJ 的 Inline（局部变量）：光标在 Kotlin / Java 局部变量的声明或任一使用上按 Ctrl+Alt+N（右键 Refactor › Inline…），每个使用换成它的初始值，声明（独占的行整行）删掉，一次可撤销的修改，光标停在第一个被替换的位置。代码：`src/index/inline.rs`。

| 功能 | 状态 |
|---|---|
| 初始值是带运算符的表达式、而使用处外面还有运算时加括号（`(a - 1) * (a - 1)`）；作为参数、返回值、赋值右边时不加 | ✅ |
| Kotlin 字符串模板：`"$x"` 换成 `"${a + 1}"`（初始值只是一个名字时 `"$size"`） | ✅ |
| 拒绝并照 IntelliJ 的提示：不在变量名上、没有初始值、没有使用、声明后被赋值 / `++` | ✅ |
| 顺带修正：局部变量的解析（Ctrl+点击、Find Usages、Rename）现在认得 Kotlin 字符串模板里的 `$x`，以前 Rename 局部变量会漏改模板里的使用 | ✅ |
| Inline Function：光标在函数声明或本文件里的调用上（同一个 Ctrl+Alt+N，不是局部变量时）；函数体只有一个表达式（`= …` 或只有一条 `return …`）时，选 Inline All and Remove 后，工程里每个调用都换成函数体（参数换成实参，具名实参按名字对应；类成员加上调用方的接收者，`cart.total(…)` 里的 `rate` 变成 `cart.rate`；外面有运算时加括号），然后删掉声明。其他文件经 `usecase::update_calls` 改写。不内联：递归、调用省略了有默认值的参数（多条语句见下面） | ✅ |
| 对话框照 IntelliJ："Function total() has 3 usages."，Inline All and Remove（默认）；在调用上执行时多一个 Inline This Only，只换这一处、保留函数 | ✅ |
| Inline Property / Field（同一个 Ctrl+Alt+N，光标在类 / object / companion 的属性、顶层属性、`const val` 或 Java 字段的名字或本文件的引用上）：对话框 "Property MAX has 2 usages."，Inline All and Remove 把工程里每个引用换成初始值（需要时加括号，模板里写成 `${10}`）、删掉不再需要的 import、删掉声明；在引用上执行时多一个 Inline This Only。代码：`src/index/inline_field.rs`、`usecase::project_edits` | ✅ |
| 没有类型解析，只跟随不会认错的引用：本文件里的裸名字和 `this.x`，任何文件里的 `Owner.x`（companion 的也算），导入了它的文件里的裸名字；遇到 `other.x`、`::x` 就停下并指出位置，不去猜；初始值里有名字时只在本文件内联（换个文件同名的可能是别的东西）；被赋值的 `var` / 非 final 字段拒绝 | ✅ |
| 顺带修正：Inline Variable 以前把 Kotlin 类 / object 里的属性也当成局部变量，只改本文件，其他文件里的 `Limits.MAX` 会断掉；现在只接受函数体里的局部变量 | ✅ |
| 预览（2026-10-29）：Inline Function 和 Inline Property / Field 的对话框多了 Preview，在 Find 工具窗口开 Refactoring Preview，列出工程里每个调用 / 引用；Do Refactor 时全部保留就是 Inline All and Remove，排除了一些就只内联留下的、保留声明（照 IntelliJ）。Linux 实测：Calc.java 的 `twice(int x) { return x * 2; }` 在 CalcTest 有两处调用，Preview 列出第 12、13 行，排除第 13 行后 Do Refactor，第 12 行成了 `int t = 3 * 2;`，第 13 行和 `twice` 的声明都还在；`static final int LIMIT = 10` 的 Preview 列出 `Calc.LIMIT + Calc.LIMIT`，Do Refactor 后成了 `10 + 10`，声明删掉 | ✅ |
| 多条语句的函数体（2026-10-29，照 IntelliJ）：函数体不止一个表达式时，语句插到调用所在的语句前面（按那里的缩进），调用换成最后一条 `return` 返回的值；调用单独成一条语句时，返回值不是调用就丢掉。实参是名字或字面量时直接替换参数，否则（或函数体给参数赋值）先声明 `val count = n + 1` / `int b = x * 10;`；类成员按调用的接收者加限定。拒绝并提示：中途有 return、调用不在块里的语句中（循环条件、`&&` / `?:` 之后、if 分支没有花括号、表达式体函数）、局部变量和调用处的重名、同一函数里调用两次而函数体要声明变量、在别的对象上调用而函数体用了私有成员。Linux 实测：Calc.java 的 `addTen` 里 `int r = add(x, x * 10);` 上 Inline This Only，变成 `int b = x * 10; int sum = x + b; total += sum; int r = sum;`；Inline All and Remove 因为 CalcTest 的 `calc.add(1, 2)` 用到私有字段 `total` 而提示不能内联 | ✅ |
| 按类型解析 `other.x`（2026-11-05）：`other.x` 交给项目索引的 Go to Declaration（按接收者的类型选同名成员）判断，能去的声明都是这个字段时算作引用、一起内联，都是别的时不动，说不清时仍然停下指出位置；`::x` 照旧停下。Linux 实测：Calc.java 的 `int base = 5;`，CalcTest 里 `assertEquals(5, calc.base)`，以前提示 "the reference … can't be followed"，现在对话框 "Field base has 1 usages."，Inline All and Remove 后 CalcTest 成了 `assertEquals(5, 5)`，声明删掉 | ✅ |

Linux 实测（Xvfb，`ip` 工程 Main.kt）：光标在 `val cart = Cart(0.2)` 的 `cart` 上按 Ctrl+Alt+N，两处 `cart.total(…)` 变成 `Cart(0.2).total(…)`，声明行删除；再按一次弹出 "Cannot perform refactoring. Caret should be positioned at the name of element to be inlined."。Inline Function：Cart.kt 光标在 `total` 上按 Ctrl+Alt+N，确认 3 处后 `fun use() = 1.0 * rate * 2 + 1.0 * rate`，Main.kt 的两处变成 `10.0 * cart.rate * 3 + 10.0 * cart.rate` 和 `2.0 * cart.rate * 1 + 2.0 * cart.rate`（具名实参 `count = 1, price = 2.0` 对上了）。

## 55. Unwrap/Remove（Ctrl+Shift+Delete，2026-10-17）

照 IntelliJ 的 Code › Unwrap/Remove：光标处由内向外列出能拆的语句，弹窗标题 "Choose the statement to unwrap/remove"，选中后一次可撤销的修改，光标停在留下的第一条语句。代码：`src/index/unwrap.rs`，弹窗沿用 Alt+Enter 的列表。

| 选项 | 效果 | 状态 |
|---|---|---|
| Unwrap 'if...' | 光标在条件或 then 分支：then 分支的语句替换整个 `if`（去掉花括号、按原缩进） | ✅ |
| Unwrap 'else...' / Remove 'else...' | 光标在 else 分支：用 else 的语句替换 `if`，或只删掉 else 分支 | ✅ |
| Unwrap 'for...' / 'while...' / 'do...' | 循环体的语句替换循环 | ✅ |
| Unwrap 'try...' | try 块的语句替换 `try`，`finally` 的语句接在后面，catch 去掉 | ✅ |
| Kotlin 作为值的 `if`（`val x = if …`）不提供；Ctrl+Shift+Delete / Find Action Unwrap/Remove… | | ✅ |
| 选中某项时高亮会受影响的代码：整个语句，Remove 'else...' 只高亮要删的 else 部分 | | ✅ |
| Unwrap 'run {...}'（Kotlin 语句位置上只带一个 lambda 的调用：`run`、`apply`、`with` 外的 `x.let` 等）：lambda 体的语句替换调用 | lambda 的参数（`it`）不改写 | ✅ |
| Remove 'catch...' / Remove 'finally...'：光标在 catch / finally 里，只删掉这一段 | | ✅ |
| Unwrap 'when...' / 'switch...'：光标所在分支的语句替换整个 `when` / `switch`（Java 的 `case:` 分组去掉结尾的 `break`，`case ->` 取箭头后的语句或块） | | ✅ |
| Unwrap braces（Java 方法体里单独的 `{ … }` 块，块里的语句提出一层）；Remove 'when' branch / Remove 'case...'（光标所在的 when / switch 分支整段删掉；作为值的 `when` 只提供 Remove）（2026-10-29） | Linux 实测：Calc.java 里光标在 `case 1:` 下的 `total += 1;` 上按 Ctrl+Shift+Delete，列出 Unwrap 'switch...' 和 Remove 'case...'，选 Remove 后 `case 1:`、语句和 `break;` 三行删掉，只剩 `default:`；光标在单独块里的 `total += sum;` 上只有 Unwrap braces，选中后花括号去掉、两条语句少一级缩进 | ✅ |

Linux 实测（Xvfb，`ip` 工程 Flow.kt：`for` 里套 `if / else`）：光标在 else 分支的 `println("small $i")` 上按 Ctrl+Shift+Delete，弹出 Unwrap 'else...'、Remove 'else...'、Unwrap 'for...'；选 Remove 'else...' 后只剩 `if (i > 2) { println("big $i") }`；光标在 `for` 体末尾时只有 Unwrap 'for...'，选中后 `if / else` 提到函数体一层、缩进少一级。

## 56. 重新打开工程时恢复编辑器（2026-10-17）

照 IntelliJ 重新打开工程的样子：上次打开的标签页（按原顺序）、每个标签的光标位置、当时活动的标签，以及 Recent Locations 的位置列表，都在工程再打开时恢复。存于设置目录的 `editor-sessions.json`，按工程根目录分开。代码：`src/infra/editor_session_store.rs`、`src/ui/workspace/session.rs`。

| 功能 | 状态 |
|---|---|
| 保存时机：切换 / 打开 / 关闭标签、编辑后约 2 秒（合并连续的变化），以及退出（Exit）和关闭窗口时 | ✅ |
| 恢复：工程打开后一次；已删除的文件跳过；恢复不算一次访问，Recent Locations 的顺序不变 | ✅ |
| 固定（pin）的标签保持固定 | ✅ |
| 同一窗口里换到另一个工程（标题栏工程菜单的 Recent Projects）：先存好旧工程的会话、关掉它的标签，再恢复新工程的；以前旧工程的标签会留在新工程里 | ✅ |
| 启动时不带文件夹参数（开始菜单 / 快捷方式）：当前目录是仓库就开它（终端里运行），否则重新打开上一个工程，照 IntelliJ 默认的 Reopen projects on startup；以前会在欢迎页报 "Cannot open the folder … not inside a git repository" | ✅ |
| 开关：Settings › Appearance & Behavior › System Settings › Reopen projects on startup（默认开） | ✅ |
| System Settings › Confirm before exiting the IDE（默认开）：File › Exit 和关窗口时问 "Are you sure you want to exit Junction?"，勾 Do not ask again 会关掉这个设置；关窗口前先保存编辑器会话 | ✅ |
| System Settings › Sync external changes: When switching to the IDE window or opening an editor tab（默认开，2026-12-07）：切回窗口时重新读仓库状态（照 IntelliJ 的 frame activation 同步），别的程序改的文件、外面跑的 git 立即反映到 Commit 窗口、Git 窗口和打开的编辑器（没改过的编辑器从磁盘重读）；日志只在 refs 变了时重载。内置 Terminal 当作另一个程序：切进 Terminal 时保存所有文件（IntelliJ 的 “Save files when switching to a different application or a built-in terminal”），离开 Terminal 时同步，Terminal 里跑的 git、生成的文件随即出现在 Commit 窗口。没做：打开编辑器标签时单独同步那个文件、文件系统监听（窗口一直在前台时外部修改要切一下窗口或 Ctrl+Alt+Y）。Linux 实测 | ✅ |
| File › Close Project：存好会话、关掉标签，回到欢迎页（标题栏显示 No Project / No branch）；在欢迎页再点这个工程，标签恢复 | ✅（2026-12-07：关掉 Gradle 工程后标题栏不再留着 Make、设备、运行配置、Run / Debug、Sync 这些控件，重新打开后回来。Linux 实测） |
| 打开的工具窗口（2026-10-29）：每边打开的是哪个工具窗口随会话存在 `editor-sessions.json` 的 `tool_windows`，工程再打开时照原样打开（以前总是 Commit + Git）；Find、Run、Debug、Changes、Hierarchy、Coverage 这些只显示一次结果的不恢复；Hide All Tool Windows 隐藏着时存的是隐藏前的。工具窗口的位置、顺序和大小本来就存在全局设置里。Linux 实测：dbg 工程里 Alt+1 开 Project、Alt+F12 开 Terminal，结束进程再启动，左边是 Project、下面是 Terminal（新的 shell） | ✅ |
| 分屏（2026-10-29）：Split Right / Down 之后，第二组标签（各自的光标、活动标签、是否固定）、左右还是上下、哪一组有焦点都存在会话的 `split` 里，工程再打开时照原样分好；以前只存有焦点那一组，另一组的标签丢了。Linux 实测：CalcTest.java 标签 Split and Move Down 后结束进程再启动，上面是 Calc.java、下面是 CalcTest.java，焦点在下面 | ✅ |
| 不同 revision 的标签（2026-11-09）：Open Repository Version 等打开的某个 revision 的只读标签也存进会话（`tabs[].revision`、`active_revision`），工程再打开时和工作区文件的标签一起恢复：光标、固定、活动标签、分屏都照原样；工作区里已删掉的文件，它的 revision 标签照样恢复。Diff 标签不存。Linux 实测：Log 里 init 提交的 Gen.kt 右键 Open Repository Version，光标放在第 4 行，关掉重开后标签 `Gen.kt [fa097ffa]` 回来，光标 4:16 | ✅ |

Linux 实测（Xvfb，`ip` 工程）：打开 Cart.kt 并把光标放在第 8 行，再打开 Main.kt；等 3 秒后直接结束进程再启动，两个标签按原顺序回来、Main.kt 是活动标签，点 Cart.kt 光标在 8:14。从工程菜单换到 calc：ip 的标签关掉，calc 上次打开的 Calc.class 回来；再换回 ip，Cart.kt、Main.kt 回来。

## 57. Safe Delete（Alt+Delete，2026-10-17）

照 IntelliJ 的 Safe Delete：光标在类、函数 / 方法、属性 / 字段或局部变量的声明名上按 Alt+Delete（macOS ⌘⌫，右键 Refactor › Safe Delete…）。先在后台查找用处（Find Usages 同一套索引，不算声明本身和它内部的递归调用）：

| 情况 | 行为 | 状态 |
|---|---|---|
| 没有用处 | "Delete function 'use'?" → Delete：删掉声明的整行（连同紧挨在上面的文档注释），并处理空行：不留两个空行，也不在 `}` 前留空行；一次可撤销 | ✅ |
| 有用处 | "Usages Detected：Function 'total' has 3 usages that are not safe to delete."，列出 `文件:行`，View Usages（默认，打开 Find 工具窗口）或 Delete Anyway | ✅ |
| 参数（2026-10-29，Kotlin / Java）| 光标在函数（或构造方法）的参数名上：函数体或覆盖方法里用到它时弹出 Usages Detected 列出位置；没用到时 "Delete parameter 'unit'? Its argument goes from 2 calls."，Delete 后从声明、覆盖方法和工程里所有调用中去掉（走 Change Signature 的同一套，命名实参也对）；构造方法的 `val` / `var` 参数提示先删它的用处 | ✅ |
| 删掉文件里唯一的类（2026-10-29，Kotlin / Java）| 类（或 Kotlin `object`）删掉后文件只剩 package、import、文件注解和注释时，提示 "Delete class 'Unused'? Its file Unused.kt is deleted too."，Delete 后连文件一起删掉、关掉标签页（Git 显示为删除）；文件里还有别的声明时只删这个类。Linux 实测：只有 `class Unused` 的 Unused.kt 上按 Alt+Delete，确认后文件没了，Commit 窗口列出 Unused.kt 被删，索引从 9 个文件变 8 个 | ✅ |
| 搜索注释和字符串（2026-10-29）| 照 IntelliJ 默认勾选的 Search in comments and strings：代码里没用处、注释或字符串里提到这个名字时，不弹确认框，而是在 Find 工具窗口开 Refactoring Preview，列出 "Usages in comments and strings"，Do Refactor 删掉声明，提到的地方原样留下（Cancel 不删）。Linux 实测：Calc.java 里没人调用的 `reset()`，`"see reset"` 和 `// Call reset() before reuse.` 两处列在预览里，Do Refactor 后方法没了，两处注释和字符串还在 | ✅ |
| import 和字段赋值随声明一起删（2026-12-01，照 IntelliJ `JavaSafeDeleteProcessor` 的 safe usage：`isInNonStaticImport`、`SafeDeleteFieldWriteReference`）| 删类、函数 / 方法、字段时，别的文件里 `import a.Helper`、`import static a.Cart.total;`（Kotlin、Java；带 `as` 别名或 `*` 的不算）不算不安全的用处，Delete 时一起删掉那一行；Java 字段的简单赋值语句 `count = 0;`、`this.count = count;`（值是字面量、`this` 或变量，删掉不丢副作用）也一起删，`count = next();` 这种仍算用处。确认框写 "Delete field 'count'? 2 assignments go with it."；还有别的用处时 Usages Detected 只列不安全的，Delete Anyway 同样带走这些行。本文件的改动和删声明是一次撤销，别的文件直接写盘。Linux 实测：Helper.java 只被 Use.java import，删 Helper 提示 "1 import goes with it."，文件和 import 一起没了；Counter 的 `count` 字段删掉后构造方法里的 `this.count = count;` 和 `reset()` 里的 `count = 0;` 一起删，Ctrl+Z 一次全回来；删 Counter 类时只列 `new Counter(1)` 那一行 | ✅ |
| 只给被删字段赋值的构造方法参数（2026-12-01，照 IntelliJ `JavaSafeDeleteProcessor.findFieldUsages` 的 `createParameterCallHierarchyUsageInfo`）| 删 Java 字段时一起删掉的 `this.count = count;` 若是构造方法里这个参数唯一的用处，删完接着弹出 "Delete parameter 'count'? Its argument goes from 1 call."，Delete 后参数从构造方法和工程里所有 `new Counter(…)` 中去掉（走删参数的同一套）；Cancel 只留下删字段的结果。IntelliJ 用一个勾选方法的对话框，这里每次只问一个参数。Linux 实测：Counter 的 `count` 字段删掉后提示删参数，确认后构造方法变成 `Counter()`，Use.java 里的 `new Counter(1)` 变成 `new Counter()` | ✅ |
| 调用处、Kotlin 属性的赋值 | 和 IntelliJ 一样不删：Java 的 `JavaSafeDeleteProcessor` 只把调用当作不安全的用处；Kotlin 的 `KotlinFirSafeDeleteProcessor` 只有 import 算安全用处，属性赋值仍算用处（2026-12-01 查源码确认） | ✅ |

代码：`src/index/safe_delete.rs`（声明和要删的行）、`domain::line_edit::declaration_lines`（删声明时的空行规则，Inline Function 也用它）。

Linux 实测（Xvfb，`ip` 工程 Cart.kt）：在 `total` 上按 Alt+Delete 弹出 Usages Detected，列出 Cart.kt:8、Main.kt:5、Main.kt:6；在 `use` 上按 Alt+Delete 弹出 "Delete function 'use'?"，Delete 后 `fun use()` 和它上面的空行一起删掉，类的 `}` 紧接在 `total` 后面。

Linux 实测（Xvfb，`pi2` 工程，2026-10-29）：`interface Shape { fun area(scale: Double, unit: String) }`、`Square` 的 `override fun area(scale: Double, unit: String) = scale * scale`、调用 `s.area(2.0, "m")` 和 `Square().area(scale = 1.0, unit = "cm")`；在 `unit` 上按 Alt+Delete 显示 "Delete parameter 'unit'? Its argument goes from 2 calls."，Delete 后两个声明和两处调用都去掉了它（`area(scale = 1.0)`）；再在 `scale` 上按 Alt+Delete 弹出 "Parameter 'scale' has 2 usages in overriding methods that are not safe to delete." 并列出 Shapes.kt:8。

## 58. 构建环境和缺 DLL 诊断（2026-10-17）

为了排查用户在 Windows 上编 APK 时弹出的“找不到 api-ms-win-eventing-consumer-l1-1-0.dll”：junction.exe、aapt2（8.7 / 8.13）、platform-tools、Temurin 17 / 21、JBR 21、Gradle 8.11 自带的原生库都查过导入表，没有一个依赖它，所以改成让程序自己报出是谁。

| 功能 | 状态 |
|---|---|
| Build Output 第二行写出 Gradle 用的 JDK（来源、厂商、版本、路径），Windows 上还有系统版本（`RtlGetVersion`，如 `Windows 10.0.19045`） | ✅ |
| Windows 上启动时 `SetErrorMode(SEM_FAILCRITICALERRORS)`，子进程继承：构建里缺 DLL 的程序不再弹系统框，而以 0xC0000135 退出 | ✅（Windows 未实测） |
| 输出里出现 0xC0000135 / -1073741515 时追加一行，说明是哪个程序缺 DLL（取 Gradle 的 `Process 'command '…''`） | ✅ |
| Build 窗口左侧列出 Gradle 的 “What went wrong”（Android Studio 的失败节点）：不是编译错误的失败（签名文件不存在、任务配置错误）也能一眼看到原因 | ✅ |

Linux 实测（Xvfb，calc）：Make Project 的输出第二行是 `Gradle JDK: JAVA_HOME  Ubuntu version 21.0.12.1  /usr/lib/jvm/java-21-openjdk-amd64`。Windows 部分只单独交叉编译检查过。

## 59. Generate Signed Bundle / APK（2026-10-18）

照 Android Studio 的 Build › Generate Signed Bundle / APK…（`GenerateSignedApkAction`、`GradleSignStep`）：签名信息通过 `android.injected.signing.store.file / store.password / key.alias / key.password` 这几个 Gradle 属性交给构建，覆盖模块自己的 signingConfig。项目没带 `keystore.jks` 也能出签名包。

| 功能 | 状态 |
|---|---|
| Build 菜单项，对话框：App Bundle / APK、应用模块、构建变体（默认 release）、keystore 路径（Choose existing…）、keystore 密码、key 别名、key 密码（密码框可切换显示） | ✅ |
| 校验和 AS 的提示一致（Key store path is not specified 等），改动输入后提示消失 | ✅ |
| 每个模块记住 keystore 路径和别名（设置目录 `signing.json`），密码不保存 | ✅ |
| 构建 `:app:bundleRelease` / `:app:assembleRelease`，成功后弹 “APK(s) generated successfully…” 通知，Locate 打开输出目录 | ✅ |
| Windows 上直接运行 `gradlew.bat`（不再套 `cmd /C`），由 Rust 按 cmd 规则转义参数，密码里的 `&`、`^`、`%`、引号不会被 cmd 解释 | ✅（Windows 未实测） |
| Create new… 打开 New Key Store（AS 的 `NewKeyStoreDialog`）：keystore 路径和密码、key 别名（默认 key0）、密码、有效期（默认 25 年）、证书六项；校验与 AS 一致（密码至少 6 位、两次一致、证书至少填一项）；用 Gradle JDK 的 `keytool -genkeypair` 生成 RSA 2048 密钥，密码走环境变量（`-storepass:env`），不上命令行；成功后回填到签名对话框 | ✅ |
| Destination Folder（AS 的 `GradleSignStep`）：默认是模块目录，每个模块按 APK / Bundle 分别记住上次的目录；通过 `android.injected.apk.location` 交给 Gradle，包落在 `app/release/`（有风味时 `app/demo/release/`），通知的 Locate 打开这里；为空、不存在或不可写时给出 AS 的提示 | ✅ |
| Remember passwords（AS 的 `KeystoreStep`）：勾选后两个密码存进系统的密码库，键名同 AS（`KEY_STORE_PASSWORD__<路径>`、`KEY_PASSWORD__<路径>__<别名>`）；不勾选时删掉已存的；打开对话框或选了 keystore 后在后台读出密码，只填空着的密码框。也记住上次选的 App Bundle / APK | ✅ |
| 密码库：macOS 钥匙串；Linux 用 Secret Service（`secret-tool`），没有时退回设置目录的 `passwords.json`（仅本人可读）；Windows 用 `passwords.json`，内容用 DPAPI（`CryptProtectData`，当前 Windows 用户）加密 | ✅（Linux 实测文件退回；Windows、macOS 需真机验证） |

Linux 实测（Xvfb，假 Android 工程 `droid`）：对话框能列出 app / release；空字段提示正确；填入密码 `p&a^s% w"d` 后构建，Gradle 端 `providers.gradleProperty` 读到的密码和别名与输入完全一致，成功后弹出带 Locate 的通知。

2026-10-20 Linux 实测 Remember passwords 和 Destination Folder：不存在的目录给出 “The destination folder does not exist or is not writeable”；选 `/tmp/…/out` 构建，Gradle 收到 `android.injected.apk.location=/tmp/…/out`，假任务写出 `out/release/app-release.apk`；gnome-keyring 弹出新建钥匙环的框，之后两个密码以 AS 的键名存进 Secret Service；重开对话框时 APK、目标目录、两个密码都回来了；切到 App Bundle 目录变回模块目录；取消勾选再构建后钥匙环里的两条被删掉；`secret-tool` 不可用时写进 `passwords.json`，权限 0600。

## 60. HotSwap / Apply Code Changes（2026-10-20）

照 IntelliJ 的 HotSwap（`HotSwapManager`、`ReloadClassesWorker`、编辑器右上角的浮动工具条 `HotSwapFloatingToolbarProvider`）：调试会话中改了代码，把这次会话以来新编译出的类通过 JDWP `RedefineClasses` 换进正在运行的 VM，不用重启。代码：`src/domain/hotswap.rs`、`src/usecase/hot_swap.rs`、`DebugSession::hot_swap`、`src/infra/class_files.rs`（扫描类文件、d8）、`src/infra/jdwp_client.rs`（`CapabilitiesNew`、`RedefineClasses`）。

| 功能 | 状态 |
|---|---|
| 调试会话中保存 .kt / .java 后，编辑器右上角出现 “Code changed: [Apply HotSwap] ×”；进行中显示 “Reloading classes…”，成功后 “Code has been reloaded ✓”，Hide 只是收起，改动留到下次 | ✅ |
| Apply HotSwap：先用 Gradle 编译改过的源码所在模块（main 用 `classes` / `compileDebugJavaWithJavac`，测试源码用 `testClasses` / `compileDebugUnitTestJavaWithJavac`，变体跟随 Build Variants），再找出上次重载以来写出的类文件（Gradle 和 AGP 的 Java、Kotlin 输出目录），只换 VM 已加载的类 | ✅ |
| 结果用 IntelliJ 的文案：“1 class reloaded”、“Loaded classes are up to date. Nothing to reload.”；失败时 “HotSwap failed” 通知，原因按 JDI 的说法（如 “Operation not supported by VM: add method not implemented”）；编译失败时编译错误进 Problems；Debug 窗口的控制台也记一行 | ✅ |
| 重载后，断在这些类里的行断点重新下（旧代码上的断点随旧代码失效） | ✅ |
| Run 菜单：Apply Changes and Restart Activity（Ctrl+F10）、Apply Code Changes（Ctrl+Alt+F10）、Debugging Actions › Reload Changed Classes | ✅ |
| Android：调试中的应用（Debug 'app' 或 Attach debugger）走同一条路，类文件先用 SDK build-tools 里的 d8（`--file-per-class`，每个类一个 dex）转成 dex 再交给 ART | ✅（未在真机验证） |
| AS 不调试时也能 Apply Changes（靠它自己的部署代理 `installer` / `agent.so` 换代码）；Junction 没有这个代理，所以没挂调试器时 Apply Changes 提示后重新安装并重启应用；Restart Activity 也不做（调试中只换代码） | ⚠️ 差异 |

Linux 实测（Xvfb，Java + JUnit 4 工程）：在 `CalcTest.adds` 第 10 行断住（`first = 3` 已算出），把 `Calc.add` 改成 `a + b + 10` 并保存，浮条出现；点 Apply HotSwap 后显示 “Code has been reloaded”，控制台 “HotSwap: 1 class reloaded”；继续运行后测试输出 `first=3 second=13`。再给 `Calc` 加一个方法后 Apply，得到 “Operation not supported by VM: add method not implemented”，浮条回到 “Code changed:”。

## 61. Project Structure 对话框（2026-10-20）

代码：`src/domain/project_structure.rs`、`src/domain/dependencies.rs`（从构建脚本 / version catalog / `gradle-wrapper.properties` / `local.properties` 读值、按原写法写回）、`src/usecase/project_structure.rs`（读取一个构建、把改动写回各文件）、`src/ui/project_structure_dialog.rs`。

| 功能 | 状态 |
|---|---|
| File › Project Structure…（Ctrl+Alt+Shift+S，macOS ⌘;），左侧 SDK Location / Project / Modules / Dependencies / Build Variants 五页 | ✅ |
| SDK Location：Android SDK location（`local.properties` 的 `sdk.dir`，按 AS 的转义写 `C\:\\Users\\…`；清空则删除该行），“…” 选目录 | ✅ |
| Project：Android Gradle Plugin Version（根脚本的 `id("com.android.*") version`、`buildscript` 的 classpath、settings 脚本的 plugins、catalog 的 `[plugins]` 或其 `version.ref`，改动写到所有出现处）；Gradle Version（改 `distributionUrl` 里的版本） | ✅ |
| Modules：模块列表，右侧 Properties / Default Config / Signing Configs 三个标签（2026-10-21 起按 AS 分成标签）：Properties（Compile Sdk Version、Build Tools Version、NDK Version、Source / Target Compatibility）和 Default Config（Application ID、Min / Target SDK Version、Version Code、Version Name）；Kotlin DSL 和 Groovy 都支持（`x = v`、`x v`、`x(v)`） | ✅ |
| 写回保持原写法：数字、引号（单 / 双）、`JavaVersion.VERSION_1_8` 显示为 `1.8`；`libs.versions.minSdk.get().toInt()`（Groovy 的 `toInteger()`）显示 catalog 里的值，旁边标出 `libs.versions.minSdk`，改动写进 toml；其他表达式（`rootProject.ext.target`）灰显不可改；未写的属性显示 “Not set”，填了值就新增（见下） | ✅ |
| OK：校验（数字字段必须是整数，Java 版本只能是数字和点），出错时在对话框底部显示 “Version Code: 'x' is not a whole number.” 并保持打开；成功后写文件并自动 Sync | ✅ |
| Dependencies（2026-10-20）：左边模块，中间 Declared Dependencies（顶层 `dependencies { }` 里的每条声明：库显示解析后的 `g:a:v`，`libs.x` 经 catalog 解析，模块显示 `:lib`，`platform(…)`、`files(…)` 照写的显示），右边选中项的 Requested Version（写在脚本里就改脚本，`libs.x` 改 catalog 的版本或其 `version.ref` 指向的 `[versions]`）和 Configuration 下拉；“+” 加模块依赖，“−” 删除（连同 `{ exclude … }` 闭包），下方 Add Library Dependency 填 `group:artifact:version` 和配置后添加：项目有 catalog 时按 AS 的做法加到 catalog 里（`libs.okhttp`），否则写坐标；没有 `dependencies` 块时新建；Kotlin DSL 和 Groovy 写法各按原样 | ✅（加库不能在线搜索，要填完整坐标；`buildscript` 里的 classpath 不列出） |
| OK 时先写依赖的改动，再按新文本找回 Properties / Default Config 的位置写属性，两页同时改也不会错位 | ✅ |
| Build Variants（2026-10-20）：左边模块，Build Types / Flavors 两个标签，中间是脚本里声明的构建类型或产品风味（`release { }`、`getByName("debug") { }`、`create("free") { }`），右边按 AS 的行：构建类型有 Debuggable、Jni Debuggable、Minify Enabled、Shrink Resources、Multi Dex Enabled、Application Id Suffix、Version Name Suffix（Kotlin DSL 的 `isX` 和 Groovy 的 `x` 都认），风味有 Dimension、Application ID、Application Id Suffix、Min / Target SDK、Version Code / Name、Version Name Suffix；布尔值只接受 true / false。Default Config 的行现在只在 `defaultConfig { }` 里找，不会读到风味里的同名设置 | ✅ |
| Signing Configs（2026-10-21）：Modules 页的第三个标签，列出 `android { signingConfigs { … } }` 里的签名配置，右边 Store File（`file("keys/release.jks")` 显示和改引号里的路径）、Store Password、Key Alias、Key Password，密码显示成圆点。Build Types 加了 Signing Config 行：Kotlin DSL 的 `signingConfigs.getByName("release")` 和 Groovy 的 `signingConfigs.release` 都显示 `release`，可改 | ✅（Signing Config 是输入框，不是 AS 的下拉） |
| 新增 / 删除（2026-10-21）：Build Types、Flavors、Signing Configs 的名称列上方有名称输入框和 + / −，按 AS 的 + / − 新增或删除构建类型、产品风味、签名配置；新加的项右边的行可直接填。点 OK 时先写块（Kotlin DSL 的 debug / release 用 `getByName("x")`，其余 `create("x")`；Groovy 写 `x { }`；容器块不存在时加在 `android { }` 末尾），再写行；删除去掉整个块。名称必须是标识符且不能重名 | ✅ |
| 新增未写的属性（2026-10-21）：Properties、Default Config、构建类型、风味、签名配置里显示 “Not set” 的行，填值后 OK 会在对应块的末尾加一行，缩进跟块里已有的行，Kotlin DSL 写 `isDebuggable = true`、`minSdk = 24`、`storeFile = file("…")`，Groovy 写 `debuggable true`、`signingConfig signingConfigs.release`；Compile Sdk 等加到 `android { }`，Source / Target Compatibility 加到 `compileOptions { }`（没有这个块就不能加）；空块 `{}` 会展开成多行，单行块用 `;` 接在后面。字符串里的 `"`、`\`、`$` 会转义，读回时还原 | ✅ |
| Suggestions（2026-10-21）：左边 <All Modules> 和各模块（带条数），右边 Updates：每个声明了版本的库有更新的稳定版（预览版可升到更新的预览版，规则同 Gradle 文件里的 newer-version 提示）时一行 `group:artifact:当前版本`，下面写模块和 “Newer version available: x”，点 Update 改成新版本（写在 catalog 里的改 catalog），OK 时写回。版本在第一次打开这页时后台查（Google Maven / Maven Central，结果在磁盘缓存一天） | ✅（只有依赖更新这一类；AS 的其他提示如 AGP 升级不在这页） |

Linux 实测（Xvfb，两个模块的 Groovy 工程 + catalog）：2026-10-21 在 Signing Configs 标签给 release 填 Store Password（含 `"`）和 Key Password、release 构建类型填 Signing Config `release`、debug 填 Debuggable 和 Jni Debuggable、Properties 填 NDK Version 后 OK，`git diff` 正好是这六行新增，位置和缩进正确；重开对话框密码显示为圆点。Build Variants 页把 release 的 Minify Enabled 改 true、free 风味的 Min SDK 改 23 后 OK，只改了这两行，Modules 页的 Default Config 仍显示 24。Dependencies 页改 core-ktx 版本为 1.15.0、删 `:lib`、加 `com.squareup.okhttp3:okhttp:4.12.0` 后 OK，`app/build.gradle` 得到 `implementation libs.okhttp`，toml 加了 `okhttp` 的 `[versions]` 和新建的 `[libraries]` 段。其余三页显示正确（SDK `/opt/android-sdk`、AGP 8.5.0、Gradle 8.7，app 的 Min SDK 显示 24 和 `libs.versions.minSdk`，Target SDK 灰显 `rootProject.ext.target`）；lib 的 Compile Sdk 改 35、Gradle 改 8.9、app 的 Min SDK 改 26 后点 OK，`git diff` 只改了 `lib/build.gradle` 一处、`gradle-wrapper.properties` 的 URL 和 toml 的 `minSdk = "26"`；Version Code 填 `x` 时对话框不关闭并提示错误。

## 62. APK Analyzer（2026-10-21）

| 功能 | 状态 |
|---|---|
| Build › Analyze APK… 选 APK / AAB；Project 窗口双击 `.apk` / `.aab` 也直接打开；在编辑区开一个标签页 | ✅ |
| 顶部 “APK size: 31.7 MB, Download Size: 30.9 MB”；文件树列出 Raw File Size（解压后大小）、Download Size（按下载时的压缩估算：已压缩的条目取压缩后大小，未压缩的条目当场 deflate 估算）、% of Total Download Size；目录汇总子项，每层按大小从大到小 | ✅ |
| 选中 AndroidManifest.xml 或 res 下的二进制 XML：解码成带缩进的 XML，放在只读的 XML 高亮编辑器里；引用按 APK 里的 resources.arsc 写成 `@string/app_name`、`?attr/colorPrimary`（库包的写成 `pkg:type/name`），查不到的仍是 `@ref/0x…` | ✅（`0x01…` 框架资源不解析成 `@android:…`，那要读 SDK 的 android.jar） |
| AAB 里的 XML（`base/manifest/AndroidManifest.xml` 和 res 下的文件是 aapt2 的 protocol buffer `XmlNode`）：同样解码成带缩进的 XML，引用用其中保存的资源名写成 `@string/app_name` | ✅（容器里没有 aapt2 / bundletool，只按 Resources.proto 构造的数据验证过） |
| 选中 `classes*.dex`：“This dex file defines N classes with M methods, and references R methods.”，下面按包展开的类树，列出 Defined Methods / Referenced Methods；只被引用、不在本 dex 定义的包和类灰显 | ✅（没有 AS 的 Size 列，也不能多选几个 dex 合并查看） |
| 文本文件（.properties、.json、.version 等）直接显示内容；其他文件提示没有预览 | ✅ |
| 顶部 Compare with previous APK…：选旧 APK，标签页换成 APK Size Differ：“old.apk → new.apk: 30 MB → 32 MB (+2.0 MB)”，文件树合并两边，列出 Old Size / New Size / Diff Size（Raw 大小），每层按增长从多到少；Close Comparison 回到分析页 | ✅（没有 AS 的 Show only changed / file-by-file patch 大小） |

Linux 实测：termux-app 0.118.1 的 debug APK（33 MB，755 个条目，27 个 dex）后台算大小约 0.1 秒，`classes.dex`（9.3 MB）的汇总约 0.07 秒，Manifest 解码正确。resources.arsc 解析（2026-10-21 补）：同一 APK 的 3521 个资源名约 7 毫秒，Manifest 里的 `@string/application_name`、`@mipmap/ic_launcher` 等都换成了名字；和改过的旧版本对比，新增、删除、变大的文件都对上。

## 63. SDK Manager（2026-10-21）

| 功能 | 状态 |
|---|---|
| Tools › SDK Manager 打开 Settings › Languages & Frameworks › Android SDK；Android SDK Location 默认取项目 local.properties 的 sdk.dir、ANDROID_HOME、ANDROID_SDK_ROOT、默认安装目录；改路径回车后重新扫描 | ✅（路径不写回 local.properties） |
| 已安装的包：扫 SDK 目录下各包的 `package.xml`（最深 4 层，system-images 也能认） | ✅ |
| 可装的包：Google 的 `repository2-3.xml`，只取 stable 频道、每个 path 的最新版；下载失败时用上次缓存的列表并提示 | ✅（system-images、add-ons 等其他仓库的列表没拉） |
| SDK Platforms 标签：每个 API 一行（“Android 14.0 ("UpsideDownCake")”、API Level、Revision、Status）；Show Package Details 展开成 Platform、Sources 等单个包 | ✅ |
| SDK Tools 标签：Build-Tools、NDK、CMake 等多版本的工具合成一行显示最新版；Show Package Details 列出每个版本；Hide Obsolete Packages（已装的过时包仍显示） | ✅ |
| 勾选：未装的勾上=安装；已装的取消=删除；有更新的已装包再点一次=更新（Status 显示 Will be installed / updated / removed） | ✅（AS 是三态复选框，这里用 Status 文字区分） |
| Apply / OK：Confirm Change 列出要装和要删的包及下载大小 → License Agreement（未接受的许可证，接受后写 `licenses/<id>` 的 SHA-1，Gradle 也认）→ SDK Component Installer（逐个下载、SHA-1 校验、去掉 zip 根目录解压、写 package.xml，进度条和日志，可取消） | ✅ |
| `JUNCTION_SDK_REPO` 环境变量换成镜像地址 | ✅ |

容器连不上 dl.google.com，只用本地 HTTP 假仓库（12 个包）验证过：装 Platform 35 + Sources、更新 Platform 34、装 Build-Tools 35 / Platform-Tools、删 Build-Tools 34，许可证文件和 package.xml 都正确。

## 64. Layout Inspector（2026-10-21）

| 功能 | 状态 |
|---|---|
| View › Tool Windows / Tools › Layout Inspector：右侧工具窗口，设备下拉、窗口下拉（多个 Activity 时）、Refresh Layout、Live Updates（约 2.5 秒刷新一次）、Hide；打开时自动给第一台设备拍快照 | ✅ |
| 快照：默认读 `dumpsys activity top` 的 View Hierarchy（不占用 UI Automator，Maestro 在跑也能用），坐标按父 View 累加成屏幕坐标；勾 UI Automator 改用 `uiautomator dump`（能看到 Compose 节点和文字），被别的工具占用时提示原因 | ✅ |
| Component Tree：类名 + `@id/…` + 文字，可折叠；GONE / INVISIBLE 的 View 灰显 | ✅ |
| 中间是设备截图，每个可见 View 画框；悬停高亮、点击选中最里层的 View，树里同步展开并滚到它；刷新后保留选中 | ✅ |
| Attributes：layout / bounds、size、visibility、focusable、enabled、clickable、focused、selected、pressed 等，UI Automator 模式另有 text、content-desc、checked、scrollable 等 | ✅（AS 的完整属性和 Declared Attributes 需要设备端 agent，没做） |
| 3D（标题栏 3D 按钮）：每个可见 View 按层级深度拉开成一层，默认斜着看（AS 进入 3D 时的角度）；拖动左右 / 上下旋转，Layer Spacing − / + 调层间距，Reset View 复位；悬停和点击选中最上面那层的 View，与树同步 | ✅（层上没有贴截图，只画半透明的层和边框） |
| Compose 重组计数、改属性 | ❌ |

只用模拟 adb 验证过（假 `dumpsys activity top` 输出 + 540×1200 截图）：树、框选、属性、窗口切换和 UI Automator 失败提示都正确。

## 65. Profiler（2026-10-21）

| 功能 | 状态 |
|---|---|
| View › Tool Windows / Tools › Profiler：底部工具窗口，设备下拉、进程下拉（`ps -A` 里的应用进程，本项目的 applicationId 排在最前）、Start / Stop | ✅ |
| CPU 时间线：每秒读 `/proc/stat` 和 `/proc/<pid>/stat`，算应用占整机 CPU 的百分比，显示当前值和线程数；保留最近 2 分钟 | ✅ |
| Memory 时间线：每秒读 `dumpsys meminfo <pid>` 的 App Summary，按 Java / Native / Graphics / Stack / Code / Others 堆叠，图例显示 Total 和各项当前值（AS 的配色和顺序） | ✅ |
| 进程退出后自动停止并提示 | ✅ |
| Capture heap dump：`am dumpheap` 后拉回电脑，存到 `~/.cache/Junction/captures/<进程>_<时间>.hprof`（AS 的 File › Open 也能打开）；解析成类列表：Class Name、Allocations、Shallow Size、Retained Size（从 GC Root 建支配树，每个对象的保留大小按类相加；`Reference.referent` 不算持有，和 AS 一样），默认按 Retained Size 从大到小排，按堆（app / image / zygote）切换，可搜索 | ✅（JVM 导出的 78 MB hprof、约 120 万对象解析约 1.2 秒，峰值内存约 290 MB） |
| 点一个类：右侧 Instance List（Instance `HashMap@0x…`、Depth、Shallow Size、Retained Size，可达的按 Retained 从大到小，不可达的灰显）；点一个实例：下方 References 树，每行“字段 in 引用者”（`next`、`[3]`、`static sInstance`），按 Depth 从小到大，可一层层展开到 GC root（标 “GC root”，环不再展开，每层最多 200 个） | ✅（没有 Fields 标签页、Jump to Source 和按包分组） |
| Record（CPU 方法追踪）：录制方式下拉 Java/Kotlin Method Sample（`am profile start --sampling 1000`）/ Java/Kotlin Method Trace（不带 `--sampling`，记录每次调用），Stop recording 后 `am profile stop` 并拉回 `.trace`，存到 `~/.cache/Junction/captures/<进程>_<时间>.trace` | ✅ |
| 解析 ART 追踪文件（文本头 + `SLOW` 二进制记录，版本 1–3，单时钟和双时钟），每个线程建调用树；录制开始前已在运行的方法从第一条记录算起，结束时还没返回的算到最后一条 | ✅ |
| Call Chart（默认标签页）：按时间画出每次调用，调用者在上、被调用者在下，颜色同 Flame Chart；Ctrl + 滚轮缩放、Shift + 滚轮（或横向滚轮）平移、Zoom In / Zoom Out / Reset Zoom，点一个调用放大到它，悬停显示方法、耗时和起止时间 | ✅ |
| 追踪视图：线程下拉（按耗时排序）、Wall Clock Time / Thread Time 切换；Top Down（Name、Total、Self、Children 及各自占线程的 %，默认沿最耗时的路径展开）、Bottom Up（每个方法的总耗时，展开看调用者；递归不重复计算）、Flame Chart（相同调用栈合并，宽度按耗时，绿色是本项目代码，橙色是系统代码，蓝色是其他库，悬停显示耗时） | ✅（没有框选时间段、Summary、Jump to Source 和搜索） |
| 系统跟踪（Perfetto）：见第 69 节 | ✅ |
| C/C++ 采样（simpleperf）、分配跟踪、Energy | ❌ |

只用模拟 adb 验证过（假 `/proc`、`dumpsys meminfo` 输出和一个 120 万字节的 Android 格式 hprof）：曲线、图例、进程切换、堆转储列表、堆切换和搜索都正确。方法追踪只用脚本按 ART 格式生成的追踪文件（4 个线程、约 1.8 万条记录）验证过，没有真机录制过。

## 66. App Inspection：Database Inspector（2026-10-21）

| 功能 | 状态 |
|---|---|
| View › Tool Windows / Tools › App Inspection：底部工具窗口，设备下拉、应用下拉（正在运行的应用，`:remote` 这类子进程合并到包名，本项目的 applicationId 排在最前，运行中时自动选中） | ✅ |
| 选中应用后用 `run-as <包名>` 列出并读取 `databases/` 下的所有数据库（带上 `-wal` 文件里已提交的页，Room 默认 WAL 模式也能看到最新数据）；左侧数据库 → 表的树 | ✅ |
| 点表显示行：列名来自 CREATE TABLE，`INTEGER PRIMARY KEY` 列填 rowid，NULL 斜体，BLOB 显示 `X'..'`，长文本（溢出页）和 UTF-16 编码库都能读；最多读 5000 行，网格可横向滚动 | ✅ |
| Refresh：重新从设备读取，保留当前表 | ✅ |
| 应用不可调试（`run-as` 拒绝）时显示原因 | ✅ |
| 查询栏：选数据库，输入 SELECT 回车或点 Run，结果显示在网格里（Refresh / Live updates 时重新执行）。支持多表 `JOIN … ON` / `USING`、`LEFT JOIN`、`CROSS JOIN` 和逗号连接（等值条件走哈希连接），表别名和 `表.列`、`表.*`；表达式（四则运算、`%`、`||`、比较、`LIKE`、`IN`、`BETWEEN`、`IS [NOT] NULL`、`CASE`、`CAST`，列与字面量比较时按列的类型转换）；函数 `lower` / `upper` / `length` / `substr` / `trim` / `replace` / `instr` / `round` / `abs` / `coalesce` / `ifnull` / `nullif` / `iif` / `typeof` / `hex` 等；聚合 `COUNT` / `SUM` / `AVG` / `MIN` / `MAX` / `TOTAL` / `GROUP_CONCAT`（可带 `DISTINCT`）、`GROUP BY`、`HAVING`、`SELECT DISTINCT`、`ORDER BY`（列、表达式、别名、序号）、`LIMIT` / `OFFSET`、`AS` 别名；不支持的写法（子查询、`UNION`、`WITH`、窗口函数、未知函数）报出原因；INSERT / UPDATE / DELETE 等会说明数据库是副本、改不了应用的数据 | ✅（自己写的求值，不是 SQLite；结果和 Python sqlite3 对比过） |
| Live updates：每 3 秒从设备重新读取数据库，保留当前表或查询 | ✅（AS 是表变化时才推送；这里是定时整库重读，大库会慢） |
| `WITHOUT ROWID` 表：按主键 B 树读出（主键列在前，再按声明顺序还原列），行按主键排序，查询也能用 | ✅（2026-10-21） |
| 导出：网格上方 Export to CSV…（当前表或查询的全部行，不受 5000 行限制；NULL 为空、BLOB 为十六进制、按 RFC 4180 加引号）、Export Database…（整个数据库文件，WAL 里已提交的页写进去，单独就能打开） | ✅（2026-10-21；AS 还能导出成 SQL，这里没有） |
| 编辑单元格 | ❌（会写应用的数据库，暂不做） |
| Network Inspector | 🟡 见第 68 节 |
| Background Task Inspector | ✅ 见第 67 节 |

数据库是自己写的只读 SQLite 解析（`src/domain/sqlite_file.rs`），不依赖 sqlite 库，也不需要在设备上装 agent。只用模拟 adb 验证过（`sqlite3` 生成的普通库和带 WAL 的库）。

## 67. App Inspection：Background Task Inspector（2026-10-21）

| 功能 | 状态 |
|---|---|
| App Inspection 顶部切换 Database Inspector / Background Task Inspector，两者共用设备和应用下拉、Refresh、Live updates（每 3 秒重读） | ✅ |
| 一张表按 Workers / Jobs / Alarms / WakeLocks 分组（可折叠），列为 Class Name、Status、Start、Result；Worker 状态按 AS 着色（Running 蓝、Succeeded 绿、Failed 红） | ✅ |
| Workers：`run-as` 读取应用的 `androidx.work.workdb`（WorkSpec、WorkTag、WorkName、Dependency 表），解码输入输出 `Data`（WorkManager 2.9 起的格式和旧版 Java 序列化格式都支持） | ✅ |
| Worker 详情：类名、标签、唯一名、UUID、约束、One Time / Periodic 频率、状态、初始延迟、加急、前后依赖（可点击跳转）、开始时间、重试次数、输入和输出数据 | ✅ |
| 按标签过滤 Workers | ✅ |
| Jobs：`dumpsys jobscheduler <包名>`，显示 Running / Ready / Waiting、所需和未满足的约束、周期、入队时间、运行时间窗口，标出 WorkManager 调度的 job | ✅ |
| Alarms：`dumpsys alarm` 里本应用的闹钟（类型、tag、多久后触发、窗口、重复间隔、PendingIntent） | ✅ |
| WakeLocks：`dumpsys power` 里本应用 uid（`pm list packages -U`）持有的 wake lock | ✅ |
| 取消 Worker、已结束的 job / alarm 历史、Worker 链的图形视图、跳到入队代码 | ❌（AS 靠应用内 agent 实时上报；这里只读设备当前状态） |

解析在 `src/domain/background_tasks.rs`，只用模拟 adb 和 `sqlite3` + Java 生成的 WorkManager 库验证过，没在真机上看过 dumpsys 的实际输出。

## 68. App Inspection：Network Inspector（2026-10-21）

| 功能 | 状态 |
|---|---|
| App Inspection 顶部第三个标签 Network Inspector：选中应用后每秒从设备的 `/proc/net/tcp`、`tcp6`、`udp`、`udp6` 读取该应用 uid（`pm list packages -U`）的套接字；只在工具窗口显示且在这个标签时读取 | ✅ |
| 连接表：协议、远端地址（IPv4 映射的 IPv6 显示为 IPv4）、本地地址、状态（ESTABLISHED、TIME_WAIT 等）、打开时间、持续时长；按套接字 inode 跨次读取追踪，关掉的连接留在表里标 Closed，Clear 清掉已关闭的 | ✅ |
| 默认只列有远端的连接，勾选后也显示监听和未连接的套接字 | ✅ |
| AS 的 HTTP 请求列表（URL、状态码、请求 / 响应头和正文、时间线）、流量曲线、主机名 | ❌（AS 靠应用内 agent 拦截 OkHttp / HttpURLConnection；不装 agent 拿不到） |

解析在 `src/domain/network_connections.rs`，只用模拟 adb 验证过。部分设备可能不让 adb shell 读 `/proc/net`，这时显示设备返回的错误。

## 69. Profiler：System Trace（2026-10-21）

| 功能 | 状态 |
|---|---|
| Record 的录制方式下拉多了 System Trace：在设备上用 `perfetto --background` 录制（配置从标准输入传入：`sched_switch`、`sched_waking`、`task_newtask`、`task_rename`、`cpu_frequency`、`ftrace/print`，atrace 的 am / dalvik / gfx / input / view / wm 类别和本应用的 `Trace.beginSection`，开始时扫描所有进程和线程名；64 MB 环形缓冲，最长 10 分钟）；Stop recording 时 `kill -TERM` 让 perfetto 写出并拉回，存到 `~/.cache/Junction/captures/<进程>_<时间>.pftrace`（Perfetto UI 也能打开） | ✅ |
| 解析 Perfetto 的 protobuf trace（自己写的读取，不依赖 protobuf 库）：按时间合并各 CPU 的 ftrace 事件，算出每个 CPU 上跑过的线程、频率变化，本应用每个线程的状态（Running、Runnable、Sleeping、Waiting（不可中断，通常是 I/O））和 atrace 区段（嵌套深度）；录制中新建和改名的线程也能归到本应用 | ✅ |
| CPU cores：每个核一条泳道，本应用的线程绿色、其他进程灰色，下面一条橙色频率条；悬停显示时间点、线程名（其他进程带进程名）、这段运行时长和频率 | ✅ |
| Threads：本应用的线程（主线程在前，其余按运行时间排序），每个线程一条状态条（绿 Running、蓝 Runnable、橙 Waiting，Sleeping 只画细线）加区段；悬停显示状态和时长，点区段放大到它；点线程名后底部汇总它在可见范围里各状态的时间 | ✅ |
| Ctrl + 滚轮缩放、Shift + 滚轮平移、Zoom In / Zoom Out / Reset Zoom | ✅ |
| Frames（Janky frames）、SurfaceFlinger / 显示泳道、框选时间段汇总、Flame Chart / Top Down、Energy、`compact_sched` 格式 | ❌（配置里关掉了 compact_sched，所以录制的 trace 都能读） |

解析在 `src/domain/system_trace.rs`，只用构造的 trace 验证过（单元测试，以及脚本生成的 8 核、3 秒、约 80 万字节的 trace 走模拟 adb 的完整录制流程）。没有在真机上录制过，perfetto 需要 Android 9 及以上。
