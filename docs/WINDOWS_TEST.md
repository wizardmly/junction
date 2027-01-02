# 在没有 Windows 的机器上测 Windows 版

两条路，平时两条都用：

| | 是什么 | 适合 |
| --- | --- | --- |
| **CI 的 `windows`、`windows-app` 任务** | GitHub 的 `windows-latest`，真正的 Windows | 每个 PR 自动跑：全部单元测试；另一个任务启动应用、截图（`tools/windows/smoke.ps1`） |
| **`tools/windows/win.sh`** | 在 Linux 容器里用 Wine 跑交叉编译的 Windows 版 | 边改边测：能点、能输入、能截图 |

2027-01-02 两边的单元测试结果完全一致（1697 个里同样的 4 个失败，都是测试仓库的换行设置，已修），所以 Wine 上的结果可以信。

## CI 的真 Windows

推分支、开 PR 就会跑。看真 Windows 上的截图（从任务日志里取，不用下载构件）：

```sh
tools/windows/win.sh ci-shot a.jpg            # 当前分支；也可以在后面写分支名
```

原图和应用日志在 `windows-ci` 构件里，只留 1 天；云端容器的网络连不到放构件的主机，所以截图在日志里也放了一份。应用自己退出或没有窗口时任务失败。要在真 Windows 上多测几步，就往 `smoke.ps1` 里加。

## 容器里的 Wine

```sh
tools/windows/win.sh setup            # 每个新容器一次，十几秒（见下）
tools/windows/win.sh test             # 单元测试；可以带过滤词：test git::patch
tools/windows/win.sh run <工程目录>    # 编译并启动应用，窗口在 Xvfb 的 :99 上
tools/windows/win.sh shot a.png       # 截图
tools/windows/win.sh stop             # 关掉应用
tools/windows/win.sh wine cmd /c ver  # 跑别的 Windows 程序
```

点击和输入用 `xdotool`，坐标就是截图里的像素：

```sh
export DISPLAY=:99
xdotool mousemove 99 863 click 1                       # Terminal 按钮
xdotool key Shift Shift; xdotool type --delay 60 Main  # 双击 Shift 搜索
```

- 第一次编译约 15 分钟（依赖全部重编），以后只编 junction 自己。文件都在 `~/.cache/junction-windows`；已经有编译好的 target 目录时用 `JUNCTION_WIN_TARGET` 指过去。
- `setup` 装 mingw-w64、Xvfb、字体，建 Wine 环境，装 Git for Windows（MinGit，在 `C:\Git`）。Wine 11 是打过补丁的（`wine.patch`），编译要 15 分钟左右，所以编好的放在 `/mnt/project-files/windows-env/`，有就直接解压。没有这个目录的机器会自己编。
- 应用的设置和日志在 `~/.cache/junction-windows/prefix/drive_c/users/<用户>/AppData/Roaming/Junction`，启动失败看 `stderr.log`。
- 工程目录就是 Linux 上的路径，在应用里是 `Z:\…`。在 Linux 上 clone 的仓库先 `git config core.fileMode false`，否则带可执行权限的文件在应用里都显示成已修改。
- 换 `wine.patch` 或 Wine 的 DLL 之前先 `wineserver -k`，运行中换会卡住。

### 为什么要补 Wine

Wine 有几个接口只是空壳，GPUI 启动就会退出：DirectWrite 按字重、宽度、样式选字体（`IDWriteFontSet::GetMatchingFonts`），触摸板的 Direct Manipulation，终端改大小（`ResizePseudoConsole`）。补丁只动 Wine，不改 Junction。另外：

- 着色器用微软的 `d3dcompiler_47.dll` 编译（Wine 自带的编译不了）；
- `icuuc.dll` 是 Windows 10 1903 起自带的，用 `icuuc.c` 补一个；
- Consolas 和 Segoe UI 用改了名的 Liberation 字体代替（`alias_font.py`），宽度和真的不完全一样。

### Wine 上测不了、要看 CI 或真机的

- Mica 半透明背景、窗口的最小化 / 最大化 / 关闭按钮图标（Segoe Fluent Icons 字体）、任务栏、字体的真实样子；
- 编辑器右键菜单的深色（它是系统原生菜单，深色靠 Windows 的 uxtheme，Wine 里是白底）；
- PowerShell（Wine 没有，终端里是 cmd）；终端改大小后，里面的程序看到的仍是原来的大小；
- 连手机的功能（adb、Device Manager、Running Devices）、DPAPI 和系统凭据、输入法；
- MSVC 编译出来的正式版：Wine 里跑的是 GNU 工具链编译的。
