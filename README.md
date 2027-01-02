<p align="center">
  <img src="assets/lumi-animated.svg" width="128" alt="Lumi 课光 图标">
</p>

<h1 align="center">Lumi 课光</h1>

<p align="center">
  <b>网课，交给它。</b><br>
  自动化客户端，支持 Windows、Linux、Android，以及 macOS、iOS、鸿蒙（测试版）：视频、章节检测、课件、直播、作业，自动完成。开源、免费、无广告。
</p>

<p align="center">
  <a href="https://github.com/Kerxs/Lumi/releases/latest"><img src="https://img.shields.io/github/v/release/Kerxs/Lumi?label=release&color=111111" alt="最新版本"></a>
  <a href="https://github.com/Kerxs/Lumi/releases"><img src="https://img.shields.io/github/downloads/Kerxs/Lumi/total?label=downloads&color=111111&logo=github" alt="下载量"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-111111" alt="GPL-3.0"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%C2%B7%20Linux%20%C2%B7%20Android%20%C2%B7%20macOS%20%C2%B7%20iOS%20%C2%B7%20HarmonyOS-111111" alt="Windows · Linux · Android · macOS · iOS · HarmonyOS">
</p>

<p align="center">
  <a href="https://github.com/Kerxs/Lumi/releases/latest"><b>下载</b></a> ·
  <a href="https://kerxs.github.io/Lumi/">网站</a> ·
  <a href="https://kerxs.github.io/Lumi/media/intro.mp4">介绍视频</a> ·
  <a href="https://kerxs.github.io/Lumi/media/platforms.mp4">全平台视频</a> ·
  <a href="https://kerxs.github.io/Lumi/media/tutorial.mp4">电脑教程</a> ·
  <a href="https://kerxs.github.io/Lumi/media/tutorial-phone.mp4">手机教程</a> ·
  <a href="https://github.com/Kerxs/Lumi/releases">更新说明</a> ·
  <a href="PRIVACY.md">隐私说明</a>
</p>

<p align="center">
  <a href="https://kerxs.github.io/Lumi/media/intro.mp4"><img src="docs/media/video-poster.png" alt="观看介绍视频（1 分钟）" width="900"></a>
</p>

### Lumi 课光

<table>
  <tr>
    <td width="33%" valign="top"><b>选好课程，点开始</b><br>视频看到最后一秒，章节检测、课件、直播和作业自动完成；需要你自己做的会单独提醒。</td>
    <td width="33%" valign="top"><b>全平台</b><br>电脑、手机、平板用同一套任务核心，验证码用同一个模型识别。macOS、iOS 和鸿蒙是测试版。</td>
    <td width="33%" valign="top"><b>小巧、开源</b><br>安装程序约 12 MB，手机 APK 约 14 MB。开源、免费、无广告，账号只保存在你的设备上。</td>
  </tr>
</table>

## 功能

| | |
| --- | --- |
| **自动完成** | 视频和音频、章节检测、课件和文档、直播、作业。阅读、问卷、讨论等会提醒你自己完成。 |
| **答题来源** | 题库（言溪、LIKE 知识库、GO 题、TikuAdapter）、AI 大模型，或先题库后 AI。AI 支持 DeepSeek、通义千问、Kimi、智谱等云端服务和本机模型（llama.cpp、Ollama、LM Studio；手机可以用局域网里的）。模型可以多选：在列表里点“添加”，同一个服务商也能选几个，也可以另加备用服务商，一个出错自动换下一个。题目里的图片也能识别。 |
| **答得更准** | AI 答题有三种模式：经济（一次问 10 道题、只要答案，最省钱）/ 均衡（默认，每题先写一句依据再答）/ 质量（每题写清依据并复核，最准）。选满 3 个模型还可以启用多 AI 审题：两个分别作答，一致才采用，不一致由第三个裁决（AI 费用约 2～3 倍）。查到答案的题不够多时只保存、提醒你补完，不会靠猜提交。 |
| **屏幕读题** | 随堂练习、课堂活动和考试：打开题目页面，按 Ctrl+Alt+Q（手机点屏幕边上的“读题”按钮），读出屏幕上的题，用你设置的题库或 AI 作答并自动填写，一题一页的会自己翻到下一题；悬浮窗一次看一题，写明正在读题、联网查找还是正在答题。在一个应用或浏览器里手动读过一次后，那里出现新题会自己读（“自动读题”，可以关），别的应用不看。每题都填上、查到答案的题够多才自动交卷，交卷前倒数 5 秒可以停止；不够就只填不交、提醒你补完。设置了防截屏的页面不会读取。默认关闭。 |
| **看得见** | 课程任务页显示课程、章节、每个任务的进度和日志；可视化面板显示正在看的视频和正在答的题，多个视频可以切换或平铺。 |
| **外观随你选** | 默认深色，也有浅色、纯黑和跟随系统；主题颜色有黑白和 7 种颜色，也可以自己调。底部悬浮的导航栏可以换成液态玻璃，按住能拖着换页。动画可以关。 |
| **不容易卡住** | 断网等网络恢复再继续；章节出错自动重试；任务进程意外退出自动重新开始；可以暂停和继续。同一个章节检测反复因同样的原因失败时提醒你手动完成，不拖住其他章节。 |
| **验证码** | 自动识别，电脑和手机用同一个模型；过不去时提醒你手动播放那个视频。 |
| **保护进度** | 视频默认一次只看一个，避免超星判定异常、清掉已看的进度（设置里可以改成同时看多个）。 |
| **自动热更新** | 小的修复和超星接口的变化会在后台自动下载，下次运行生效，不用重装；左上角图标显示下载进度，下载完告诉你更新了什么。只接受开发者签名的更新，出问题自动退回（设置里可以关闭）。 |
| **后台运行** | 关闭窗口后留在系统托盘继续运行；任务结束或出错时可以推送到手机。 |
| **手机版** | 用系统通知提醒，带后台保活的权限引导；遇到问题可以在设置里一键分享运行日志。 |
| **反馈问题** | 在设置里写下遇到的问题，自动附上版本、系统和答题设置，还可以附上最近一次运行的错误，打开 GitHub 反馈页面由你确认提交；不含账号、密码和 Key。 |
| **数据在本机** | 账号、密码、Key 加密保存在本机；匿名统计只有数字，可以关闭，见 [隐私说明](PRIVACY.md)。 |

> 自动化不能保证 100% 成功：视频可能遇到验证码或平台限制，章节检测和作业可能答错。

## 下载

| 系统 | 下载 | 说明 |
| --- | --- | --- |
| Windows 10 / 11 | [安装程序](https://github.com/Kerxs/Lumi/releases/latest)（`Lumi-Setup-*.exe`） | 按当前用户安装，不需要管理员权限；可以在应用内更新 |
| Linux x86_64 | [压缩包](https://github.com/Kerxs/Lumi/releases/latest)（`Lumi-Linux-x86_64-*.tar.xz`） | 解压后运行 `sh install.sh`，按当前用户安装，不需要管理员权限；可以在应用内更新。Ubuntu 22.04、Debian 12 及更新的发行版；没有屏幕的电脑用命令行（见下） |
| Android 7.0 及以上 | [APK](https://github.com/Kerxs/Lumi/releases/latest)（`Lumi-Android-*.apk`） | 正式版。需要允许“安装未知应用”；纯血鸿蒙请用下面的鸿蒙测试版 |

**测试版**（在[同一个发布页](https://github.com/Kerxs/Lumi/releases/latest)下载；还没有在真机上验证过，欢迎反馈）：

| 系统 | 文件 | 说明 |
| --- | --- | --- |
| macOS 11 及以上（Apple 芯片和 Intel） | `Lumi-macOS-universal-*.dmg` | 拖进“应用程序”。没有 Apple 公证，第一次打开会被拦下：到“系统设置 → 隐私与安全性”里点“仍要打开” |
| iPhone / iPad（iOS 17 及以上） | `Lumi-iOS-*-unsigned.ipa` | 用自己的 Apple ID 签名安装，免费账号通常 7 天要重签一次，步骤见 [ios/README.md](ios/README.md)。切到后台可能暂停，回来自动继续 |
| 鸿蒙手机、平板和电脑（HarmonyOS 5.0 及以上） | `Lumi-HarmonyOS-*-unsigned.hap` | 用自己的华为账号签名安装，步骤见 [harmony/README.md](harmony/README.md) |

这三个平台暂时没有屏幕读题；iOS 和鸿蒙版不能在应用内更新，只提示有新版本。

视频预览需要 Microsoft Edge WebView2 运行时：Windows 11 自带，缺少时安装程序会从微软官网下载安装。Linux 上视频预览需要 WebKitGTK（`libwebkit2gtk-4.1`）和 X11 / XWayland，`install.sh` 会检查并告诉你缺什么；没有它只是不显示画面，任务照常。

## 截图

| 课程任务 | 浅色外观 |
| --- | --- |
| ![课程任务：任务进度、日志和正在答的题](docs/media/run-dark.png) | ![浅色外观的课程任务页](docs/media/run-light.png) |

| 选三个模型，一起审题 | 屏幕读题 |
| --- | --- |
| ![答题来源：选好三个模型，可以启用多 AI 审题](docs/media/models.png) | ![屏幕读题：正在答题，每道题的答案和来源](docs/media/screen.png) |

| 手机 · 运行 | 手机 · 答题 | 手机 · 模型 | 手机 · 外观 |
| --- | --- | --- | --- |
| ![手机课程任务页](docs/media/phone-tasks.png) | ![手机答题页](docs/media/phone-quiz.png) | ![手机上选好三个模型](docs/media/phone-models.png) | ![手机的外观设置](docs/media/phone-look.png) |

截图和视频用模拟数据录制（假账号、示例课程），不对应任何真实账号或课程。

## 快速开始

不想看文字，可以看视频教程：[电脑版](https://kerxs.github.io/Lumi/media/tutorial.mp4)（约 1 分 40 秒，从安装开始）、[手机版](https://kerxs.github.io/Lumi/media/tutorial-phone.mp4)（约 1 分 20 秒）。

1. **安装并打开**。第一次打开有五步引导：欢迎与声明 → 外观 → 账号 → 答题来源 → 开始使用（手机最后一步是权限设置）。免责声明需要完整填写一遍，可以一键填写。从旧版本升级后第一次打开，会介绍新功能并可以当场设置。
2. **选课程**。在“课程任务”页点“识别课程”，勾选要刷的课；不选就全部运行。
3. **开始运行**。左边看进度和日志，右边看当前视频和答题。可以暂停、继续、停止。
4. **按需调整**。设置里左边选分类、右边改，改完自动保存。答题来源、自动完成的范围、通知推送都在这里。

答题来源怎么配：

- **题库**：选一个题库，填它的 TOKEN 或服务地址。
- **云端 AI**：选服务商，填 API Key，模型列表会自动获取；点名字选一个，点“添加”再多选几个，首选不可用时自动换。
- **答题模式**：经济（最省钱）/ 均衡（默认，每题先想一句依据再答）/ 质量（写清依据并复核，最准）；选满 3 个模型后可以启用多 AI 审题，两个答案一致才采用。
- **本机模型**（仅电脑版）：先启动模型服务，点“自动检测本机模型”。

屏幕读题：电脑在底部的“屏幕读题”页打开（手机在“设置 → 屏幕读题”，都会先说明在考试中使用的风险），然后打开题目页面按 Ctrl+Alt+Q（可以改），或点托盘菜单“屏幕读题”，也可以在“屏幕读题”页点“读题”。手机打开后要在“权限设置”里按提示打开无障碍服务“Lumi 课光 屏幕读题”，屏幕边上就会出现“读题”按钮。自动填写、自动交卷都可以关；Linux 需要在系统里打开辅助功能，原生 Wayland 下没有快捷键，用托盘菜单。

应用会自动检查新版本，下载后校验再安装，配置不受影响；小的修复通过热更新自动下载，不用重装。卸载在 Windows“设置 → 应用”里，或运行安装目录里的 `卸载Lumi.exe`；Linux 运行 `sh ~/.local/lib/lumi/install.sh --uninstall`。

**没有屏幕的 Linux 电脑**（服务器、AI 代理的云端虚拟机、SSH）用命令行，和窗口版共用同一份设置：

```sh
lumi --cli init        # 填写账号和密码（加密保存）
lumi --cli courses     # 列出课程
lumi --cli run --yes   # 开始运行，所有问题用默认回答
```

全部命令和设置项见 [docs/CLI.md](docs/CLI.md)。

## 反馈问题

最方便的是在应用里：**设置 → 反馈问题**，写下遇到的问题，会自动附上版本、系统、答题设置和最近一次运行的错误（可以不附），打开 GitHub 的反馈页面，你看过后再提交。

也可以直接到 [Issues](https://github.com/Kerxs/Lumi/issues) 描述问题，最好附上运行日志：

- **电脑**：日志在 `%APPDATA%\Lumi`（Linux：`~/.local/share/Lumi`）里的 `chaoxing*.log`。
- **手机**：设置 → 数据与隐私 → 分享日志，会把最近 3 份日志打包分享。

日志里账号已打码、密码和 Key 已替换成 `***`，但可能包含课程和章节名称，发出前可以看一下。

## 从源码构建

Windows 10 / 11 x64，PowerShell：

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File .\build_windows.ps1
```

需要 Rust（stable，MSVC）。生成 `dist\Lumi-Setup-<版本>.exe` 和 `dist\Lumi\`。源码在 [`rust/`](rust/)。提交前跑：

```powershell
pwsh rust\check.ps1
```

- Linux 版：在 Ubuntu 22.04 上运行 `sh build_linux.sh <common_old.onnx>`（需要 `libwebkit2gtk-4.1-dev libgtk-3-dev`），生成 `dist/Lumi-Linux-x86_64-<版本>.tar.xz`。
- 安卓版：见 [android/README.md](android/README.md)。
- macOS 版：在 Mac 上运行 `sh build_macos.sh <common_old.onnx>`，生成 `dist/Lumi-macOS-universal-<版本>.dmg`。
- iOS 版：见 [ios/README.md](ios/README.md)；鸿蒙版：见 [harmony/README.md](harmony/README.md)。
- 统计后台（自建服务器，华为云；也可部署为 Cloudflare Worker）：见 [server/telemetry/README.md](server/telemetry/README.md)。
- 网站：[`site/`](site/)（GitHub Pages）；介绍视频、教程和截图的录制与剪辑：[`promo/`](promo/)。
- 开发说明：[CLAUDE.md](CLAUDE.md)；开发用的 Python 工具（验证码模型、图标、宣传素材、规则包）：[requirements-dev.txt](requirements-dev.txt)。

## 致谢

Lumi 课光 基于 [Samueli924/chaoxing](https://github.com/Samueli924/chaoxing) 开发：登录、任务处理和题库对接的核心逻辑来自原仓库及其[贡献者](https://github.com/Samueli924/chaoxing/graphs/contributors)，本项目用 Rust 重新实现，并增加了桌面和手机界面、预览面板、安装程序等。用到的第三方软件见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## 许可与免责声明

- 本项目遵循 [GPL-3.0](LICENSE)：可以免费使用、修改和分发，衍生版本必须同样以 GPL-3.0 开源；**禁止作为闭源商业软件发布或销售，禁止用于盈利**。
- 本软件与任何课程平台官方都没有关联，相关名称和商标归其权利人所有。
- 使用自动化工具可能违反课程平台的用户协议和学校的课程或学术诚信规定，可能导致账号受限、封禁或成绩作废，后果由使用者自行承担。
- 本代码仅用于学习讨论，他人或组织使用本代码进行的任何违法违规行为与作者无关。
