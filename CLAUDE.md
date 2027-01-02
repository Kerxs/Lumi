# Claude 项目交接说明

## 长期维护规范（必须遵守）

项目处于长期维护阶段，不以增加产品功能为目标，以**稳定性、性能、安全性和可维护性**为核心。

**原则**
1. 不随意增加新功能，不改变成熟的用户操作流程。
2. 优先修复真实问题，不为了重构而重构。
3. Windows 和 Android 的核心业务逻辑保持一致（都在 `xxt-core`，平台代码只做适配）。
4. 避免重复代码、过度抽象和不必要的依赖。
5. 所有重要修改都要有对应测试（回归测试写在出问题的模块旁边）。
6. 保持配置、用户数据和版本升级兼容（安装位置、注册表、`%APPDATA%\Lumi`（及从旧安装的迁移）、`config.ini` 的 `enc:v1:`、界面偏好的注册表位置、发行文件名）。

**持续维护的领域**：模块解耦；后台线程、子进程和连接的生命周期（启动、停止、结束时回收）；网络请求的超时、重试和异常恢复；CPU、内存和长时间运行的表现；凭据保护、日志脱敏和更新安全；Windows / Android 兼容；自动化测试和 CI；文档、依赖和许可证。
- 项目没有用 Tokio：网络是同步客户端 + `std::thread`。不要为了“异步化”引入 Tokio；“异步任务与资源管理”指的就是上面这些线程、子进程和连接的管理。

**每次提交前必须通过**：`pwsh rust\check.ps1`（`cargo fmt --check`、`cargo clippy --workspace --all-targets -D warnings`、`cargo test --workspace`、`cargo deny check` 依赖漏洞与许可证；连不上 GitHub 时 `cargo deny --offline check`）。改了统计后台跑 `cd server/telemetry; node --test test/`。改了手机端还要在模拟器上跑 `connectedDebugAndroidTest`，发布前跑 `connectedReleaseAndroidTest "-Pxxtplus.testRelease=true"`。不允许未处理的关键错误（核心路径里不要新增 `unwrap()` / `expect()` 处理外部输入），不允许无理由 `#[ignore]` 或放宽断言；`deny.toml` 里忽略一条漏洞必须写明理由。

**修改流程**：先读相关代码和架构 → 确认问题和影响范围 → 最小必要修改 → 加回归测试 → 完整检查 → 更新文档和 `CHANGELOG.md`（顶部“未发布”小节）→ 确认能从上一版本升级上来后再发布。

**禁止**：无必要的大规模重写；为了代码简洁牺牲稳定性；未经验证直接改核心任务逻辑；删除旧配置兼容机制；未经授权收集用户数据（统计只收固定白名单里的数字，见下文“匿名统计”）；未经测试发布正式版本。提交、推送、发 Release、上传规则包、部署统计服务器都要用户同意。

## 产品范围

- 产品名：**Lumi 课光**，Windows / Linux 桌面应用 + Android 应用（1.2.0 起另有 macOS、iOS、鸿蒙测试版），GitHub 仓库 `Kerxs/Lumi`，网站 `kerxs.github.io/Lumi`（`site/`，GitHub Pages）。基于 Samueli924/chaoxing（GPL-3.0）：核心逻辑来自原仓库，本项目用 Rust 重新实现，所以继续以 GPL-3.0 发布，README、网站、`THIRD_PARTY_NOTICES.md` 里的署名要保留。
- 对外介绍时当作一个新软件：不写改名经过、旧版本号和旧仓库。只有旧安装的识别和迁移代码（及其注释、测试）提到旧安装，注释里写“旧安装”，不写具体旧版本号。
- 当前目标平台只有超星。**任何内容里平台都只写“超星”，不写它的 App 名字**（界面、日志、文档、注释、网站、视频），免责声明不点名平台；介绍语写“自动化客户端”。旧的名字只出现在旧安装的识别和迁移代码里。后续开发保持单平台，不加入其他网课平台入口。
- 图标是原创的“日冕光环”：近黑的深蓝圆角底，一圈柔光圆环（左下偏蓝紫、右上暖白），右上角一颗沿圆环曲率弯的四芒星（`assets/render_icon.py` 生成 `assets/lumi.png` / `lumi.ico` 和界面里的 `icon256.png` / `icon32.png`，`assets/render_android_icon.py` 生成手机图标，`assets/render_mobile_icon.py` 生成 iOS 和鸿蒙图标；改了图形三个都要重新运行；动画版 `lumi-animated.svg`（循环，README 用）、`lumi-intro.svg`（播一次，网站用，复制到 `site/media`）由 `assets/make_icon_svg.py` 生成）。彩色只在图标里，界面默认是黑白单色（accent 浅色 #111111、深色 #f5f5f5，深色背景 #111111，灰色不带色调），彩色只用于状态和用户自己选的主题颜色；不要再加品牌色。
- 界面为 Slint（电脑）和 Jetpack Compose（手机），默认深色，也可选浅色或跟随系统（见“外观”）。首页左栏是仪表盘和基本参数，右栏是只读可视化面板（视频 / 答题），静音、不可操作。
- 身份名集中在 `xxt-winsetup/src/lib.rs`（`APP_NAME="Lumi"`、`DISPLAY_NAME="Lumi 课光"`、`Lumi.exe`、`卸载Lumi.exe`、Uninstall 项 `Lumi`、标记 `.lumi-install`、快捷方式 `Lumi 课光.lnk`）；数据文件夹 `%APPDATA%\Lumi`（`xxt_core::paths::WINDOWS_DATA_NAME`），界面偏好 `HKCU\Software\Lumi\Lumi`（`prefs.rs`）。
- 旧安装的迁移：旧的名字只在 `xxt_winsetup::legacy`（识别和清理旧安装：安装程序装完后、应用每次启动时）、`paths::LEGACY_WINDOWS_DATA_NAME`（第一次启动整体改名，失败就先用旧文件夹）、`prefs::LEGACY_*`（新位置为空时复制一次）。**故意不改**：DPAPI 附加熵 `XueXiTongPlus/config`（改了已保存的账号全解不开）、安卓包名 `io.github.kerxs.xxtplus` / JNI / `libxxtplus.so`、规则包文件名、安装包魔数、`XXTPLUS_*` / `CHAOXING_DESKTOP_*` 环境变量、统计服务器。测迁移时用 `XXTPLUS_LEGACY_UNINSTALL_KEY`（旧 Uninstall 项名的测试替身），不要碰真实的 `Uninstall\XueXiTongPlus`。
- 旧安装怎么更新上来：旧安装只查旧仓库 `Kerxs/XueXiTong-Plus`（已存档）的 latest release、只信那里的下载地址、按 tag 比版本号，并选文件名含 setup 的 ASCII `.exe`、不带参数运行。所以旧仓库留着过渡版本 `v1.3.8`（内容是 Lumi 1.0.0 的安装文件），安装程序再迁移旧安装（测试 `renamed_release_files_are_still_picked_by_old_versions`）。改发行文件名、安装程序参数之前先想清楚旧安装怎么升级上来。

## 代码结构（`rust/`，cargo workspace）

版本号在 `rust/Cargo.toml` 的 `[workspace.package] version`。

| crate | 产物 | 内容 |
| --- | --- | --- |
| `xxt-core` | 库 | 任务核心：`chaoxing`（登录、课程 / 章节 / 任务点、视频上报、课件、章节检测）、`decode`（页面解析）、`answer`（题库和 AI 答题）、`matching`（答案匹配、结果页）、`homework`（作业、课堂活动）、`live`（直播）、`captcha`、`images`（看图答题）、`manual`（需要手动的任务点）、`net`（等网络）、`http`（共用会话）、`pause`、`notification`（推送）、`telemetry`、`log`（日志 + 脱敏）、`scheduler`（章节调度）、`run`（一次运行）、`secret`（DPAPI / 安卓 AES-CTR+HMAC，`enc:v1:`）、`settings` / `courses` / `account` / `aiproviders`、`schema` + `cloudmodels`（设置表单和 AI 服务商，数据在 `resource/schema.json`、`providers.json`，直接编辑）、`ocr`（用 `xxt-onnx` 跑 ddddocr 的 `common_old.onnx`，预处理与 Pillow 逐像素一致，feature `ocr`；模型以 `ocr/common_old.onnx.xz` 发行，内存里解压）、`rules`（签名规则包）、`protocol`（任务进程标准输出的事件行）、`event`（`Event` 枚举：任务进程写成事件行，安卓转成 JSON） |
| `xxt-onnx` | 库 | 手写的 ONNX 解释器，只支持验证码模型用到的 17 个算子（量化 CNN + com.microsoft 的 DynamicQuantizeLSTM），无依赖。输出与 onnxruntime 逐位相同（`xxt-core/tests/fixtures/ocr_ort/`，`make_fixtures.py` 生成），代替 tract（tract 有 28/400 个样本与 onnxruntime 不同）。换模型或升级 ddddocr 后重新生成这些样本 |
| `xxt-worker` | 库 + 开发用 `chaoxing-worker.exe` | 任务进程：`--worker` / `--list-courses` / `--selftest`；标准输出事件行、标准输入回答、退出码 0/1/2。发行包里没有单独的 worker：`Lumi.exe` 的 `main` 开头先调 `xxt_worker::dispatch`，界面以自己的 exe 加这些参数起任务进程 |
| `xxt-desktop` | `Lumi.exe` | Slint 界面（`ui/*.slint`）；`worker.rs` 起子进程并解析输出；`preview.rs` 用 wry 在窗口里嵌 WebView2 子窗口放视频（每次显示都新建、隐藏就销毁，原因见下面“预览数据流”）；`videoproxy.rs`；`prefs.rs` 读写注册表里的界面偏好；`tray.rs`、`updater.rs`、`localmodels.rs`；`--uninstall`（或文件名是 `卸载Lumi.exe`）时进入 `uninstall.rs`；`--worker` 等参数时是任务进程（见 `xxt-worker`） |
| `xxt-preview` | `lumi-preview`（仅 Linux） | Linux 视频预览的宿主程序：wry + WebKitGTK，按标准输入的 JSON 行（show / load / bounds / eval / hide）把网页嵌进主窗口的 X11 窗口。单独一个程序，`lumi` 本身不链接 GTK，系统没有 WebKitGTK 时只有它起不来 |
| `xxt-uninstall` | `卸载Lumi.exe` | 几百 KB 的启动器：在同目录运行 `Lumi.exe --uninstall <原参数>`、等它结束、返回同一退出码（主程序的完整副本会让 zip 大一倍） |
| `xxt-winsetup` | 库 | 安装和卸载共用：注册表（`XXTPLUS_UNINSTALL_KEY` 可把 Uninstall 项名改成测试用的）、快捷方式、进程检查、WebView2 检测与安装、安装内容 `payload.rs`（JSON 头 + x86 BCJ/LZMA2 tar.xz + 尾部魔数） |
| `xxt-setup` | `Lumi-Setup-<版本>.exe`、`xxt-pack` | 安装文件的启动器和打包工具。安装界面和安装过程在主程序里（`xxt-desktop/src/setup.rs`、`ui/setup.slint`，参数 `--setup`；`--silent / --dir / --no-shortcuts / --no-deps / --extract <目录>`），所以安装包里只有一份程序；原地升级旧安装（删除旧安装留下的 `_internal`、`chaoxing-worker.exe`）。发行的 Setup.exe 是 `xxt-setup-stub`（`stub.rs`，约 0.5 MB）加一条整体压缩的 tar.xz，第一项是 `Lumi.exe`。启动器只把它解到 `%TEMP%\xxtplus-setup-*`，以 `--setup --payload <Setup.exe>` 加原参数运行，返回同一退出码后删除临时目录。`xxt-pack` 组装 `dist\Lumi` 和安装程序 |
| `xxt-ffi` | `liblumi_core.a` | iOS 和鸿蒙的 C 接口（`include/lumi_core.h`：`lumi_call` / `lumi_run` / `lumi_free`），功能来自 `xxt-android` 的 `bridge.rs`；`form.rs` 是设置表单（哪些项显示、服务商、备用服务商），`view.rs` 是运行面板的状态和暂停 / 挂起计时。两个应用的界面只画 `form` / `snapshot` 给的内容，规则改在这里并加测试 |
| `xxt-android` | `libxxtplus.so` | 手机的 JNI 桥（`bridge.rs` 是手机要的功能，`jni_exports.rs` 导出给 `NativeBridge`），见 `android/README.md` |

其他目录：`android/`（Kotlin + Compose 手机应用，见 `android/README.md`）、`rust/crates/xxt-release`（规则包和热更新的签名工具，开发用，不进安装包）、`server/telemetry/`（统计后台）、`site/`（网站）、`promo/`（宣传素材）、`assets/`（图标）、`rust/tools/gen_ocr_fixtures.py`（OCR 预处理样本）、`config_template.ini`（配置模板，桌面和手机都编译进去）。

- 体积：目标是安装程序、APK 都 ≤ 15 MiB（1.0.0：12.1 / 14.2 MiB；1.2.0 本机构建：11.8 / 14.1 MiB，鸿蒙 hap 10.9 MiB；CI：Linux 13.3 MiB，iOS 10.8 MiB，macOS 双架构 dmg 18.5 MiB，超出目标），且内容不能少。release 配置是 `opt-level = "z"` + 完整 LTO + `codegen-units = 1`，只有 `xxt-onnx` 用 `opt-level = 3`（验证码识别约 0.15 秒）；`panic = "unwind"` 不能改成 abort（JNI 导出和后台线程靠捕获 panic 保持进程不崩）。验证码模型两端都以 xz 发行（6.1 MB）。Slint 有三个依赖打了补丁（`rust/patches/README.md`）：不链接 ICU4X 的分词词典（约 2.2 MiB）和 SVG 解码器（界面图片只能用 PNG），升级 Slint 时先看那份说明。字形表 `font_map_table.bin` 每个字形只存 md5 的前 6 字节（`font.rs` 的 `HASH_BYTES`）。`build_windows.ps1` 和安卓 `cargoBuild` 用 `--remap-path-prefix` 把本机路径（用户名）从程序里去掉。加依赖后量一下三个包的大小；找体积来源用链接器 map（`cargo rustc --release -p xxt-desktop --bin xxt-desktop -- -C link-arg=/MAP:<文件>`）。
- 构建：`pwsh -NoProfile -ExecutionPolicy Bypass -File .\build_windows.ps1`（cargo release 构建 → `xxt-pack` → `Lumi.exe --selftest` → `setup --extract` 逐文件比哈希），生成 `dist\Lumi-Setup-<版本>.exe` 和 `dist\Lumi\`（不发免安装 zip；发行目录里的 README.txt 来自 `packaging/README.txt`）。验证码模型取自 `.venv\Lib\site-packages\ddddocr\common_old.onnx`（`requirements-dev.txt`）。手机：`cd D:\Claude\xxtplus\android; .\gradlew.bat assembleRelease`（Gradle 的 `cargoBuild` 任务调用 cargo-ndk；项目文件夹名是中文，要通过联接 `D:\Claude\xxtplus` 构建）。
- 测试：`cd rust; cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`。`xxt-core/examples/mock_server.rs` 是本机模拟超星服务器；**debug 构建**里 `XXTPLUS_TEST_ORIGIN=http://127.0.0.1:<端口>` 把超星的请求改发到它（发行版不认这个变量），可以端到端跑完整个调度器和界面。`xxt-core/tests/scenario_*.rs` 是对着模拟服务器的场景测试。
- 调试工具（`xxt-core/src/debugtools.rs`，只在 debug 构建）：电脑设置“调试工具”页、手机设置“调试工具”页（`HotLoader.debuggable`）。开关是数据文件夹里的文件，窗口、任务进程、手机 `:worker` 都能看到：`debug-offline.flag` 断网（`http` 的 `once` 和 `net::online`）、`debug-fakeclass.flag` 假上课（任务进程启动时 `start_fake_class_if_on` 用 `tests/common/mock.rs` 起模拟超星并设 `http::test_origin`，课程内容在 `debugtools::fake`；不保存 cookies、不发视频预览）。另有假热更新（电脑 `hotfixbadge::demo`、手机 `HotLoader.demo`）、假应用更新（`updater::fake` / `Updater.fake`，下载是假的）、对话框和开屏重放（电脑）。界面脚本 `debug=<动作>`。手机的核心总是 `--release` 构建：只构建调试任务时 `app/build.gradle.kts` 用 `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true` 打开调试代码（同一次构建有 Release 任务就报错），所以发布包里没有调试工具。改断网 / 登录 / 等网络的逻辑后，可以开着假上课 + 断网看一遍真实流程。
- 测试隔离：`CHAOXING_DESKTOP_SETTINGS_ORG`（界面偏好在注册表里，只改 `APPDATA` 隔离不了）、`XXTPLUS_TELEMETRY_URL=off`、`XXTPLUS_HOTFIX=off`（关规则包；跑 `rules` 模块自己的测试时不要设）、临时 `APPDATA`；测安装 / 卸载再加 `XXTPLUS_UNINSTALL_KEY` 和临时 `--dir`，卸载测试还要把 `USERPROFILE`（桌面快捷方式）和 `APPDATA` 都指到临时目录。`XXTPLUS_WINDOW_POS=20000,20000` 把窗口放到屏幕外，`uiscript.rs` 的 `winsnap=<文件>` 用 PrintWindow 截图（Slint 的 GL 表面截出来是黑的，WebView 正常）。
- 版本号：改 `rust/Cargo.toml`，同时改 iOS 和鸿蒙工程里的版本（见下）、安卓 `versionName`，`versionCode` = 100000 + 主×10000 + 次×100 + 修订（1.0.0 = 110000；加 100000 是为了比旧安装的都大）。测试版写 `1.1.0-Beta1`（界面显示“1.1.0 Beta1”，`display_version`），比同号正式版旧（`is_newer` / `Updater.newer`），手机 versionCode = 正式版 − 10 + 序号；先打测试版给用户测，正式发布前改回纯版本号。
- **签名规则包**（`xxt-core/src/rules.rs`）：常变的数据（视频上报盐值、阈值、重试次数等，内置默认值在 `xxt-core/resource/rules.json`）可以由签名规则包覆盖；逻辑变化发新版。渠道是本仓库的 Release `hotfix-channel`，文件 `rules-manifest.json` / `xxtplus-rules-<id>.json`；Ed25519 签名（公钥 `rules.rs` 的 `PUBLIC_KEY`），`seq` 不回退、可撤回、写明适用版本、离线用缓存、连续 3 次没读完课程列表就判坏（`mark_healthy`）。只接受内置规则里已有、且 JSON 类型相同的键。工具：`cargo run -p xxt-release -- rules build pack.json --note "…"`（从渠道读当前清单接着编号；渠道还没有清单时接着旧渠道 `legacy_channel()` 的 seq：应用记住了 seq；第一次用 `rules genkey` 生成私钥）→ **用户同意后**按 `rules publish` 打印的命令上传；`revoke <id>` 撤回。私钥在开发者电脑 `%USERPROFILE%\.xxtplus\hotfix.key`（`XXTPLUS_HOTFIX_KEY` 可改），**绝不进仓库**，要另外备份；丢了或泄露了只能发新版应用换公钥。设置开关 `common.hot_update`（界面文字“自动热更新”，同时管热更新）。1.0.2 起新的小修复走下面的热更新，规则包渠道留给旧版本。
- **热更新**（`xxt-core/src/hotpatch.rs`，1.0.2 起）：**不是重大修改就用热更新发布，不发新版。** 重大 = 界面（`xxt-desktop`、安卓 Kotlin）、设置项、安装 / 卸载 / 更新器、JNI 接口（`jni_exports.rs`）、任务进程协议（`protocol.rs`）、`hotpatch.rs` 自己、配置模板、版本号；`xxt-release` 的 `MAJOR` 会拒绝这些改动。热更新换掉的是整个任务核心：桌面 / Linux 是 `chaoxing-worker`（`xxt-worker` 的 bin，界面和 `--cli` 改用它起任务进程，环境变量 `XXTPLUS_HOTFIX_N` 和 `XXTPLUS_OCR_MODEL`），安卓是 `libxxtplus.so`（`HotLoader.kt` 在第一次调用前选库：版本一致、SHA-256 一致、上次没有加载崩溃）。渠道同 `hotfix-channel`，清单 `patch-manifest.json`，同一把私钥签名；每项只给**完全相同**的应用版本，`n` 每个版本从 1 数，显示为 `Version 1.0.2-Hotfix 0.0.1`（十进制进位）；没有热更新时只写 `Version 1.0.2`、不弹公告。热更新是累积的（只用最新的那个），`seq` 不回退、可撤回、每次启动重新校验文件、连续 3 次没读到课程列表就退回自带核心（`begin` / `healthy`）；只改规则值的热更新写 `rules`、不带程序。生效：桌面和 Linux 界面启动后后台下载，下次开始任务时用；手机启动时下载，下次启动应用时加载；`--cli run` 先查再转给热更新程序。公告（“热更新 / Version …-Hotfix … / 更新内容”）1.1.0 起在下载完成时弹：左上角图标的星变成进度环（`hotpatch::download_progress`，电脑 `hotfixbadge.rs`、手机 `HotfixBadge.kt`），走满后公告从图标展开，弹出即记为已看（开始任务 / 启动时的公告只是兜底）；界面脚本 `hotfix-demo`、手机调试包 `-e hotfixDemo 1` 放假下载看动画。统计里是 gauge `app.hotfix`。流程：从版本 tag 开分支 `hotfix/<版本>` → 只放修复（照常回归测试、`check.ps1`、CHANGELOG）→ 手动运行 Actions 的 “Hotfix build”（参数是分支）→ 下载产物 `hotfix-<版本>` → `cargo run -p xxt-release -- hotfix build --app <版本> --artifacts <文件夹> --note "更新内容"`（在热更新分支的检出里运行：热更新分支比这个工具旧，用 main 编出的工具 `cargo run --manifest-path <main 的 rust\Cargo.toml> -p xxt-release -- …`，它按当前文件夹所在的仓库比对改动、写 `.build/`；本地同名 tag 不是这个版本的提交时加 `--base <提交>`；`--out <文件夹>` 可以先输出到别处预演）（不重要的写“解决了一些已知问题。”）→ **用户同意后**按 `hotfix publish` 打印的命令上传（先程序后清单）；`revoke <版本> <n>` 撤回。修复同时合回 main，下个版本自带。重新上传清单（`--clobber`）会把 GitHub 上它的下载次数清零，README 的下载徽章把清单的读取也算在内，所以数字会突然变少，安装包的次数不受影响。测试：`hotpatch` 模块测试、`xxt-worker/tests/hotfix.rs`（本机假渠道 + `XXTPLUS_HOTFIX_TEST_KEY`，只有 debug 构建认）、`xxt-release/tests/tool.rs`（签名内容与以前的 Python 工具逐字节相同：按键排序、紧凑、不转义中文）。
- 应用内更新（`xxt-desktop/src/updater.rs`、手机 `Updater.kt`）：查 `REPO` 的 latest release，选文件名含 setup 的 `.exe`（手机选 `.apk`），只接受 `https://github.com/<REPO>/releases/download/` 开头、带 GitHub `digest`（sha256）的文件，下载校验后运行。发行文件名必须是 ASCII（GitHub 会删掉资源名里的中文）。
- 宣传素材（`promo/`，录屏和截图都来自真实界面 + 虚构数据）：cargo 特性 `promo`（`xxt-core` 的 `promo.rs` 是虚构的运行剧情和课程列表，`run` / `list_courses` / `list_models` / `test_chat` 开头接管；`xxt-desktop/src/promo.rs` 是标准输入的控制通道：`find <文字>`、`glide`、`down`/`up`、`paste`、`rec <mp4>`、`mark`、`snap` 等，安装界面也用它），**默认关闭，发行构建、`check.ps1` 和 CI 都不开**；构建 `cargo build --profile promo -p xxt-desktop --features xxt-desktop/promo`（`[profile.promo]` = release + debug-assertions，测试源 `XXTPLUS_TEST_ORIGIN` 才生效）。`XXTPLUS_PROMO=off` 在 promo 构建里也走真实逻辑。电脑：`promo/record.py demo|features|tutorial|setup|shots`（全部用深色录；`features` 是不运行时的新功能：模型多选、外观、屏幕读题）（临时 APPDATA / LOCALAPPDATA / USERPROFILE、测试注册表项，结束时删除；安装程序装到 `D:\Programs`（画面里没有用户名），录完删除）。手机：模拟器上 `promo/phone_record.py build|demo|tutorial|shots`（gradle `-Pxxtplus.promo=true` 只做调试包，任务图里有 Release 任务就拒绝；仪器测试 `PromoScript` 没有 `-e promo true` 时跳过；录制时关掉输入法、把模拟器的 HTTP 代理指向本机的网课文件服务，结束后恢复）。剪辑 `promo/edit.py <demo|tutorial|phone-tutorial|vertical|platforms> sheet|draft|final|web`，镜头和字幕按录制脚本写下的标记（`mark`）对时；`web` 输出到 `site/media`，`platforms`（全平台）还要 Linux、macOS、iPhone 和鸿蒙的画面：前三个由 `.github/workflows/promo.yml` 在 GitHub 的机器上录（`promo/ci_footage.py`、`build_ios.sh --promo`），鸿蒙在本机模拟器录（`LUMI_HARMONY_PROMO=1` 构建），用 `promo/footage.py` 放进 `shots/rec`（鸿蒙用 `snapshot_display` 连拍再合成；Linux 和 macOS 用 `*-dark` 那份）；缺一个就不出成片，`promo/media.py` 生成 README / 网站的图片。改了界面文字后录制脚本可能找不到控件：脚本报错时会列出屏幕上的文字。字幕里只写核实过的事实（体积数字取自发行文件）。视频和网站的风格是“日冕”（用户 2026-12-31 从五种里选的）：深色底（`night_sky`），窗口和手机后面是图标的光环（`corona`，颜色取自 `render_icon.py`）；彩色只有这圈光和界面自己的颜色，软件界面不变。片头片尾是光环合拢、星亮起、名字在环里出现（`closing`），`hero_line` 是窗口下面一行白字，`step_caption` 是教程左下角的步骤卡片，`stage_card` 是阶段标题卡；不要再加品牌色。音效由 `edit.py` 的 `synth` 合成（tap / chime / swish / ok / low / end，打字是 `key_sounds`），配乐仍是 `promo/assets/music` 里的 Mixkit 曲子（竖屏按 `V_BPM` 卡小节，换曲子要重新测拍子和第一个重拍）。`record.py splash [dark]` 录启动动画（界面脚本步骤 `splash` 重放）。手机通知栏镜头只放大屏幕上半部分（`SHADE_TOP`，要露出整张通知卡片和按钮）；`phone_record.py` 录制前先把模拟器自己的通知延后。

## 任务行为要点（`xxt-core`）

这些规则都有原因（多数来自真实日志和用户反馈），改之前先读这里和对应模块的测试。

- 视频：固定 1 倍速，没有倍速设置（对超星已失效，1.2.0 移除；旧配置里的 `speed` 忽略）。每个视频都看到结尾，平台确认 `isPassed` 才结束。进度上报的 `isdrag` 与超星播放器一致：开头 3、播放中 0、到结尾 4（全程 3 时结尾常不被确认）。到结尾只上报一次 `isdrag=4`；没确认就只读任务点卡片（3 / 6 / 12 秒后各一次），再上报**一次**（距第一次 ≥ 20 秒）并再读一次卡片（`chaoxing.rs` 的 `confirm_end`）。不要改回连发结尾上报：连发是验证码的主要来源；结尾上报遇到验证码不重启章节，记“待确认”。无论怎么结束都输出 `任务完成:` / `任务待确认:` / `任务未完成:` 一行，界面据此结束进度行。
- 视频一次一个：同时播放多个视频会被超星“回溯”（清掉已看进度，上游 #588 / #641）。视频 / 音频 / 直播拿全局 `MEDIA_LOCK`，一章里的非音视频任务排在前面先做；设置 `common.parallel_media`（默认关）打开后恢复并行。
- 上报容错：进度上报失败时没网就等网络，有网则重试，连续 4 次才失败。网络断开时章节等网络恢复再重试，不占重试次数；读取课程 / 章节列表遇到网络错误也等网络（`net::retry`）。网络恢复后丢弃连接池里的旧连接，但保留没有过期时间的 cookie（登录会话）。
- 章节重试（`scheduler.rs`）：一个章节失败 5 次后重新登录（一分钟内只登录一次）、重新读取章节列表，再试 5 次；仍失败就停止整次运行并说明原因（退出码 1）；失败的全是章节检测、原因也都知道时（`test_failures`），只把这几个检测交给用户，运行继续。最近 5 次失败特征完全相同、且都是带原因的章节检测失败时（`same_work_failure`），这一章交给用户手动完成、运行继续（不要再重新登录反复重试）。
- 章节调度：`need_unlock` 的章节先等着，同课程没有章节在进行时重新读取列表、放行已开放的；确实打不开就把后面仍锁着的章节一次放弃。所有“章节结束”的出口都要先放行等待的章节，否则运行会提前结束。
- 章节内容：读取任务点出错要按失败重试，不能当成“没有任务点”算完成。检测页没有题目时按页面文字分类（`classify_empty_work_page`）：已提交 / 待批阅算完成；已截止 / 未开始 / 空交给用户（不算失败、不重试）。已批阅的检测（`is_graded_work_page`）直接成功，不再作答提交。
- 章节检测成绩：很多课程不公布正确答案，结果页只有“我的答案”和对错标记（`marking_dui` 对，`marking_cuo` / `marking_bandui` 错）；按标记判断，错题反馈“上次答案 X 判为错误，请换一个”。答错自动重做默认开；重做时拿不到题目（只能作答一次）保留已交的成绩、算成功。
- 答题（`answer.rs`）：所有题型共用固定的短系统提示词 `LLM_SYSTEM_PROMPT`（便于服务商按缓存计费），题型规则和反馈放在用户消息里；答题模式 `tiku.ai_mode`（1.1.0 起）：经济每次合问 10 题、只要答案；均衡（默认）每 `tiku.ai_batch`（默认 5）题一问、每题先写一句 ≤15 字依据（`Reason`）再答；质量每次 3 题、依据 ≤40 字并复核（`LLM_PROMPT_QUALITY`）。三档规则相同、都不开深度思考，费用约 1 : 1.5 : 2.2（`AiMode`）。合问缺的再逐题补问；重做只重新问判错的题。备用服务商（`[tiku] backup_providers`，最多 8 个，加密保存）：连不上 / 超时 / 429 / 5xx / 402 跳过一段时间（`RETRY_AFTER`），401 / 403 / 404 / 没填 Key 本次运行不再用，400 不切换；像内容审核的 400（`CONTENT_FILTER`）只把这道题改问下一个服务商。AI 超时 120 秒、重试 2 次。多 AI 审题（`tiku.ai_review`，1.1.0 起，默认关）：前两个能用的服务商各自作答（固定在那个服务商上，不 failover），选择 / 判断 / 填空按 `vote_key` 比较，一致才采用，不一致问第三个取多数，没有多数算没查到（交给覆盖率门槛，不会靠猜提交）；简答只问一个。
- 填空题按网页的格式逐空提交（`decode::answer_fields`：`answerEditor<题号><第几空>` 加 `tiankongsize<题号>`；只填 `answer<题号>` 时超星回“成功”但存成空白），多空的拆分见 `matching::split_blanks`。
- 答案匹配（`matching.rs`）：部首补充区字符（超星的字体反爬，上游 #655）先换成正常字再 NFKC（`normalize_chars`）；短选项相似度阈值低一些。题目图片的相对地址补全成 `https://mooc1.chaoxing.com/…`。
- 题目图片（`images.rs`，只用于 AI）：`tiku.image_mode` = auto（先直接发图，模型拒绝后本次运行改为转文字）/ direct / transcribe（识图模型把图转成文字）/ off。不在代码里写死哪些模型能看图。
- 验证码：进度上报 3 次都过不去时等 30 秒（尊重暂停）→ 强制重新登录 → 章节重新入队（不计重试），每次运行最多 3 次，之后这次运行不再播放视频（`videos_blocked`，逐个提醒用户手动播放），章节里的其他任务照做。没有真正做的任务点返回 `NeedsUser`，不计入统计的“完成”。
- 自动化范围：视频（含音频）和章节检测总是自动；课件 / 文档（`common.auto_documents`）、作业（`common.auto_homework`、`common.homework_submit`）、直播（`common.auto_live`，按直播时长逐分钟上报）可以关。阅读、问卷、讨论等和不认识的任务点交给 `manual.rs`：先“正在确认”（只在底部提示），章节处理完后再确认（`settle_manual`：重新读取、必要时重新登录、能做的再试一次），仍在才提醒（弹窗 / 推送 / 结束汇总）；正在进行的课堂活动、作业出错、验证码重启用完时直接提醒（urgent）。
- 作业与课堂活动（`homework.rs`，章节处理完后逐门课）：只做未完成且未截止的作业；课堂活动（随堂练习、课堂任务）进行中的只提醒，任务里不自动作答（要用户自己触发下面的屏幕读题）。一份作业出错只跳过并提醒。
- 屏幕读题（1.2.0，`screenread.rs`；电脑 `screenread.rs` / `screenread_win.rs` / `screenread_linux.rs` / `ui/screenread.slint`（置顶小窗和单独的“屏幕读题”页，设置也在这一页、不在“设置”里），手机 `ScreenReadService.kt` + `ScreenPanel.kt`（悬浮按钮和面板，用应用自己的 Compose 组件）+ JNI `screenRun`，回调 `Reader` 的方法名写在 `proguard-rules.pro` 里）：随堂练习、课堂活动、考试由用户触发读题。**边界**：用户按快捷键 / 托盘菜单 / 点悬浮按钮时读前台页面（按一次从当前页做到最后一题，可以停止）；自动读题（`[screen] auto`，用户 2026-12-30 定为默认开）只在用户手动读过题的应用 / 浏览器里、本机判断有新题目（`new_exam`）时自己读，交卷前倒数 5 秒，别的应用不看；不做任何针对监考和防作弊的规避（切屏检测、防截屏、考试专用浏览器、锁屏），页面设了防截屏就提示“这个页面不允许读取”；打开功能前弹说明。**读页面的顺序（`look`），快而准的在前；用户可以在设置里换顺序（`[screen] order`，`Way`），手机没有本机文字识别**：① 平台给无障碍树快照（`Snapshot`：节点的角色 radio / checkbox / edit / button / text…、文字、位置、勾选）→ `parse` 切题（题号、分值、类型、题干、选项都可能各自成块；没有题号的按选项往上找题干），约 0.1 秒；② 文字够多但切不开：`SORT_PROMPT` 让 AI 只回答哪个编号是题干 / 选项 / 输入框；③ 树是空的：`Screen::words`，Windows 用系统离线文字识别（`screenread_win.rs` 的 `words`：普通一遍、彩色底白字一遍、漏掉的短行拼起来再认一遍，再找空的输入框），没有编号、按位置点；④ 最后才把截图给 AI（`VISION_PROMPT`，0～1000 比例坐标）。**答题**：`Tiku::for_screen` + `each_answer`，不随机作答，不等请求间隔，同时最多问 `SIDE_BY_SIDE`（4）组，查到一题就填一题。**填写**：`fill_actions` 只改需要改的；页面报告勾选的重新读取确认（`read_back`，最多等 5 秒，不重复填），不报告的比较点击前后的颜色（`put`、`Screen::tint`），没变化再真实点击一次；网页编辑器（可编辑区域，不是控件）用键盘输入，只在光标确实在框里、题目窗口在最前面时才输入。手机上这种区域用粘贴（`paste`）：直接写入文字看得见，但网页收到的输入通知是空的。**翻页**（`turn`）：点“下一题”后等到题目变了；整页加载时中间会有一段没有元素，不能当成没有题了；两次认字有出入的同一页靠 `alike` 认出来。翻页后元素先换、画面后换：题干位置的颜色没变就说明截图还是上一题（`Seen`），这时看到的“已选中”是上一题的；单选和判断不看颜色、一律点，多选才按颜色跳过已选的。**自动交卷**要同时满足：自动填写和自动交卷都开着、没有没填上 / 只查到一部分空的题、没有按截图位置点的题、覆盖率达到 `tiku.cover_rate`、一题一页的从第 1 题读到了确定的最后一题；否则只填不交并说明。按截图位置点的永远不自动交卷。用户可以随时按“停止”。手机网页（WebView）加载途中被读到的空白块会一直是空的，`refresh` 和 `clearCache` 都没用（`clearCache` 还会更糟），要给它一下无障碍焦点才会重新给内容（`fill`）。浏览器第一次被读取时才建无障碍树、交卷弹窗晚出现：都重读几次，不要改回读一次；被别的窗口完全挡住的浏览器不给页面内容。查问题先看 gui.log 里的“窗口 …”和“窗口里有 N 个元素”。端到端测试 `packaging/screen_e2e.py`（虚构考试页 `tests/fixtures/screen/exam.html`，`--blocks` / `--picture` 用普通文字块、一题一页的 `blocks.html`；Windows 本机 Edge，Linux 在 CI 的 `ci_screen.sh`）：会在桌面上开一个 Edge 窗口并按 Ctrl+Alt+Q，跑之前别让别的窗口抢前台；中途打断脚本会留下测试用的 Lumi，之后的运行都会交给它然后退出（脚本报“Lumi exited at once”），先结束它。手机是仪器测试 `ScreenReadTest`（同样两张考试页，外加原生控件的 `ExamAppActivity`，调试包才有的 `src/debug` 里的 `ExamPageActivity` 用 WebView 打开；发布包测试时跳过）。`screen_read_service.xml` 的事件类型必须是全部：WebView 只给监听事件的无障碍服务报告单选 / 多选的勾选状态，否则点了也读不回来。
- 完成率：章节处理完后重新读取章节列表，超星仍未显示完成的再处理一遍；结束时写“完成情况：课程 a/b 章（共 x%）”。
- 登录：SSL 错误（代理 / 抓包 / 杀毒 HTTPS 扫描 / 系统时间）不等网络，5 秒后重试，3 次失败给出提示、退出码 2（统计 `run.login_ssl`）。登录失败等“用户要处理的问题”用退出码 2，界面不会自动重启。
- 暂停（`pause.rs`）：界面创建数据目录里的 `pause.flag`，任务在任务点开头和视频循环里等待，等待的时间不算观看时长；视频循环里超过 45 秒的一步（合盖睡眠、应用被冻结）也不算（`pause::watched`）。不要改成挂起进程。
- 日志（`log.rs`）：密码、Key、TOKEN、推送地址替换成 `***`，登录用户名打码；不打印 cookies 值和 Cookie / Authorization 头。文件保留 `LOG_DAYS`（30）天、最多 `LOG_FILES_MAX` 个。日志和界面里不显示本机完整路径。
- 账号数据（`secret.rs`）：`config.ini` 的敏感字段和 `cookies.txt` 存为 `enc:v1:<base64>`；Windows 用 DPAPI（当前用户），安卓用 `DataKey.kt` 的密钥库包装的数据密钥（AES-CTR + HMAC）。没有前缀的明文照常读取并顺带加密；解不开的值（复制到别的电脑）读作空。
- 视频预览：任务进程发 `__CX_VIDEO_PREVIEW__`（带全部可用地址 `sources`），预览地址必须来自超星视频状态响应并通过域名检查。电脑由本机代理 `videoproxy.rs`（只监听 127.0.0.1，只代理已登记的 `*.chaoxing.com` / `*.cldisk.com`）带上超星的 Referer 并透传 Range，地址失败按顺序换下一个；预览出错按 2/4/8/16/30 秒重试，第 3 次失败写 `preview_refresh.flag`，任务进程重新读取视频状态再发一次。手机 `PreviewPlayer.kt`（MediaPlayer，静音、不抢音频焦点）带同样的 Referer / User-Agent。答题预览 `__CX_WORK_PREVIEW__` 先发题目（`questions`），填好后 `filled`，提交后 `submitted` / `saved` / `failed`，每题带来源（题库 / AI / 随机）。
- 直播：常常没有顶层 `jobid`（真正的在 `property._jobid`），按卡片的几个 id 和 `liveId` 认同一张卡；直播接口返回纯文本 `@success` 或 JSON 两种都认。

## 界面要点（电脑）

- 任务进程（`worker.rs`）：界面以自己的 exe 加 `--worker` 起任务进程，读标准输出事件行，课程选择和 Y/n 确认写进标准输入（新增需要回答的提示时同步改 `protocol.rs`）。意外退出（退出码不是 0 / 2、不是用户停止）或 20 分钟没有任何输出（暂停、等回答时不算）时自动重新开始，最多 `MAX_RESTARTS`（3）次，平稳运行 30 分钟后重新计数，沿用之前选的课程和回答。运行期间阻止系统自动睡眠。
- 预览窗口（`preview.rs`）：WebView2 在创建时就定下可见性，隐藏时创建的页面 `<video>` 不加载，所以每次显示都新建、隐藏就销毁，不要改成常驻。WebView 会盖住界面弹层，对话框打开时暂停显示。
- 引导（`onboarding.slint`，1.2.0 重做）：首次是 欢迎与声明 → 外观 → 账号 → 答题来源 → 开始使用（手机最后一步是权限设置）；升级的老用户只看新内容：新内容 → 外观 → 答题 → 屏幕读题（很旧的版本再加 自动完成、匿名统计）。电脑是一张大小不变的卡片：左边每页一幅小图（`Picture`）和竖排步骤，右边内容；手机把小图放在内容上面。免责声明要求完整填写一遍（忽略空白），输入框旁有“一键填写”（用户 2027-01-02 要求），填完才能下一步。**改动引导步骤时 `ONBOARDING_VERSION` 加 1，并给改动的步骤标上新版本**，老用户只看新内容（1.1.0 起两端用同一个编号，现在是 9；改了还要同步 `promo/` 里三个录制脚本的编号）。“新内容”这几步只有一套，从哪个版本升上来都看这一套（`ONBOARDING_STEPS`、`UPDATE_STEPS`），下个大版本直接改写它，不要再按版本叠加；要写全这一版的主要变化，发新版前对着 CHANGELOG 核对一遍。引导里的“新年快乐”和烟花只在 2027 年 1 月 1 日到 7 日出现（`xxt_core::greeting`；`fireworks.slint`、`Fireworks.kt` / `.swift` / `.ets` 数值相同；调试版 `XXTPLUS_TODAY=2027-01-01` 可看），过后可以整个删掉或换成别的节日；用户要求不写进更新内容（CHANGELOG、发布说明、“新内容”页）。iOS 和鸿蒙从 1.2.0 开始，只有首次引导，没有屏幕读题；它们的编号（`GuideVersion.guide`、`GUIDE`）加 1 会让用过的人把整个引导重看一遍，加一步不用加。声明文字改了才加 `DISCLAIMER_VERSION`（手机 `MainActivity.kt` 同理）。
- 窗口大小（`adaptive.rs`）：第一次打开取屏幕的 64% × 70%，在 960×640 到 1280×820 之间；存下的大小照旧，除非是旧版本自动打开的八成大小，或比屏幕还大。Windows 和 macOS 在建窗口前直接问系统（`work_area`），Linux 由界面库在事件循环开始时告诉（`FitScreen`）。窗口变小时间距和行高跟着收（`theme.slint` 的 `room` 和 `Theme.fit(小, 大)`，960×640 收到最小、1260×810 起是原来的大小），字号不变；新加的间距也用 `Theme.fit`。
- 设置改完自动保存（`AUTOSAVE`，600 ms），没有保存按钮。AI 配置首屏（1.1.0 起）：服务商 → API Key → 模型（`model` 类型：一行输入框 + 下面的模型列表）→ 测试一下 → 答题模式（与升级引导同样的三张卡片：电脑 `widgets.slint` 的 `ThreeModes`，`fields.rs` 把 `tiku.ai_mode` 的 kind 设为 `modes`；手机 `Screens.kt` 的 `ModeCards`；带边框、费用圆点和选中圆圈，用户要求保留，不要改成选项行。其他三个以内选项的 choice 画成分段按钮，说明用所选选项自己的 `hint`）→ 备用服务商 → 多 AI 审题；“更多 AI 选项”只有题目图片（识图模型三项只在“转成文字”时出现）、代理、请求间隔、运行前检查。`合并提问`（`ai_batch`）不在界面上（由答题模式决定，配置照常读取）。本机模型在“选择服务商”的“本机”页（手机是“局域网模型”）。模型列表过滤掉不能答题的模型，每行有“添加 / 移除”可以多选（`aiproviders::model_list`，多选的存进 `backup_providers`），选满 3 个出现“启用多 AI 审题”，不自动打开。一行里的按钮要写在整行的 TouchArea 后面，否则点不到。界面脚本 `region=<cn|intl|custom|local>` 切换选择服务商的页。
- 关闭窗口：`ui/closeAction` = ask（默认）/ tray / quit；托盘不可用时 tray 改为退出。再次启动程序唤出已运行的窗口（命名管道）。窗口无边框，自绘标题栏；最大化铺满可用区域，偏好里只存还原尺寸。
- 动画：循环“呼吸”效果用定时器一步一步走，不要用无限循环动画（整个窗口每帧重绘）；关闭“界面动画”时所有动画立即完成。窗口最小化 / 隐藏到托盘时停掉循环动画并释放预览。
- 开屏交接（“光环合拢”）：圆角底块长出 → 光环从右上角起画一圈 → **合拢之后**四芒星才在接头处亮起、柔光升起（这时就是图标；星的轮廓由 `render_icon.py outline` 打印：桌面 `splash.slint` 的 `Star` 是 128 视口的 Path，手机 `Splash.kt` 用同一串，改图标形状时两处和 `make_icon_svg.py` 一起改）→ “Lumi 课光”从图标后面滑出（裁剪框遮住）→ 停一下 → 图标先到，标题逐字（L、u、m、i、课、光，桌面每个晚 60 ms）飞到真正的标题位置；每个字是原生文字，落点每帧实时读取目标位置，所以落地时与真实标题一致（桌面标题直接显示、不交叉淡入，手机同帧交接）。落地的图标和品牌行是同一张 `brand_icon`；Android 12+ 系统启动画面只有背景色（`splash_icon.xml` 是透明的）。手机等 `loaded` 才飞。首次启动有引导时落到引导欢迎页的图标和标题。检查：`promo/record.py splash [dark]`（界面脚本步骤 `splash` 重放）录下来逐帧看；手机用 `adb shell screenrecord` 录冷启动。品牌下没有副标题；启动画面没有进度条。

### 外观（全部平台，1.2.0 起）

- 明暗默认深色（`ui/theme`、手机 `theme`；已经选过的不变），深色背景 深灰 #111111 / 纯黑 #000000，主题颜色默认黑白。一个颜色在深浅两套里的四个深浅（accent / pressed / text / soft）只由 `xxt-core/src/palette.rs` 计算（保证文字对比度），各平台存核心的结果：`look.rs`、`Look.kt`（`TaskBridge.palette`）、`ets/ui/Look.ets`、`Looks.swift`。
- 设置页是分组卡片：标题在卡片上面，选项一行一个（`OptionRow` / `LookRow`），行按下时才亮。各平台组件名相同，改一个就都改。
- 动画：140 / 240 / 380 ms，曲线 ease / pop / glide（`theme.slint` 的 `Curves`、`Theme.kt`、`Theme.swift`、`Theme.ets`），换页横移 36，卡片上移 14，弹窗 0.96→1，按下 0.97。
- **液态玻璃**（`none` 默认 / `standard` / `ultra`）的规则，都来自用户的反馈，不要改回去：
  - **只有底部悬浮的导航栏是玻璃，其他全部是平面**：按钮、分段控件、弹窗、下拉列表、标题栏、读题窗、卡片（用户 2026-12-31 定）。原来的“底板也用液态玻璃”开关（`glassPanes`）已删，存着的值不再读。按钮、弹窗做成玻璃的版本在 37ee95e 及以前的提交里。页面背景不参与（不给背景加花纹、光斑，窗口也不透明）。
  - **底栏**（用户 2026-12-31 给的三张参考图，数值从图上量）：透明玻璃，下面的内容清晰（σ 0.8），盖一层灰（深色 #353535，浅色白；标准 72%、极致 60%），边缘 14、弯折 22、散色 0.4、keep 0.9；更糊的试过，被否掉。高亮把图标和文字一起包住，正常时是平的深色块。
  - **水滴要看得出曲率**（用户嫌平过一次）：按住时鼓出底栏，是一个圆顶：**整颗都是弧面**（不是只有边上一圈）：中间放大（0.26），越靠边收得越紧，到边缘正好是那里本来的画面，所以图标和文字经过时一路放大、倾斜、弯过去，带一点彩边（用户 2027-01-02 定：先指出方向反了，边缘看到水滴外面的东西就成了凹透镜；只在边上一圈向内推又会把图标挤出去，“没有看见图标参与”），边缘按弧度变暗（亮的地方少一些）。手动拖时保持按住的大小和圆顶（用户 2027-01-02 定，原来一拖就缩回去），拖得越快越长越扁（最多 16%，像果冻，停下时回弹一次；弹簧数值电脑 `NavBar` 的 `jelly` 和安卓 `Jelly` 相同）；自动切换时留在底栏里，两侧弯折，上下几乎不弯（否则会把字拉成条纹）。两份着色器一起改：安卓 `Glass.kt` 的 `LOUPE`（`GlassTabs.kt`），电脑 `main-fs.glsl` 的 `drop`（`app.slint` 的 `NavBar` 用 `backdrop-blur` 的 0.1～0.3 px 告诉渲染器程度，0.75 px 是底栏）。iOS 26 以下和鸿蒙没有折射，只有形状、动作、放大和边缘的暗部。
  - **电脑版的导航条也悬浮在窗口底部中间**（用户定），标题栏只留图标、名称和窗口按钮；能滚动的内容从它下面经过，视频面板是系统的子窗口、会盖住界面，所以在它上面结束（`below`）。
  - 不画粗白边：上下两端一道细亮边，两侧几乎没有；数值从参考图逐像素量，不要凭感觉改（手机 `Modifier.thick`，电脑 `Theme.rim`）；弯折和彩边只来自下面真实的内容。下面是纯色时底栏的边缘和中间一样亮，看不出框（`shown`）。
  - 浅色下弹窗后面的遮罩要淡（12%）。安卓的遮罩由应用自己画（`Shade`）：用系统的遮罩时状态栏文字一律变白。
  - 阴影只画在玻璃外面：画在下面会透出来，把颜色压暗。电脑版由渲染器处理（`draw_box_shadow` 的 `Lumi:`）。
  - 有系统原生的就用原生（`glassEffect` 的系统底栏：iOS 26；`NSGlassEffectView`：macOS 26；`uiMaterial.ImmersiveMaterial`：鸿蒙 API 26 且设备支持），否则用内置的。系统的只用标准的那种（macOS 的 regular，鸿蒙 THIN / REGULAR），不用最透的（clear、ULTRA_THIN）：下面的字会和栏上的字混在一起。内置的：
    安卓 `Glass.kt`（Backdrop 2.0.1 + AGSL；13 以下只有模糊，12 以下实色；2.0.2 要 compileSdk 37.2）；电脑 `glass.rs` + `rust/patches` 的 `lens_path`（要显卡，`glass::ready()`）；iOS 26 以下和鸿蒙：截下面的画面交给核心 `glasspane.rs`（FFI `lumi_glass`），`Glass.swift` / `Glass.ets`。
  - macOS：界面自绘，玻璃上的字和玻璃下的页面在同一张画面里，所以渲染器把一帧在底栏处切开（`rust/patches/README.md`），`macglass.rs` 把系统玻璃夹在中间；水滴用内置的。系统的玻璃在浅色下比页面暗，要加白色（`setTintColor`）。窗口在事件循环转起来之后才建好，要用窗口的启动步骤放在 `main.rs` 的 `when_there` 里，否则圆角和玻璃会丢。截图（`snap`）不切，看到的是内置的；真实窗口看 CI 的 `macos-glass`（`packaging/macos/ci_glass.sh`）；那里的虚拟机把系统玻璃只画成模糊，看不到弯折（对照不经过应用的 `probe.png`）。
  - 鸿蒙截图：`getComponentSnapshot().get` 同时给 `region` 和 `scale` 会截错位置，要先截再缩小；用异步的，同步的会卡住界面约 0.1 秒。没有滚动也会变的页面（运行中）每秒刷新一次。
- 滚动条是自己画的（`ui/scroll.slint`），界面不用 `std-widgets`。
- 界面脚本：`pref=<键>:<值>` 设偏好（如 `pref=ui/glass:ultra`），`scroll=<px>` 滚动页面。

## Linux 版

- 发行 `Lumi-Linux-x86_64-<版本>.tar.xz`（`build_linux.sh`，在 Ubuntu 22.04 上构建，glibc 2.35 起）：`lumi`（就是 `xxt-desktop`）、`lumi-preview`、`ocr/common_old.onnx.xz`、`install.sh`、`lumi.desktop`、图标。`packaging/linux/install.sh` 按当前用户装到 `~/.local/lib/lumi`（标记 `.lumi-install`，整个文件夹替换）、`~/.local/bin/lumi`、菜单项；`--uninstall [--remove-data]`；`--update --wait-pid <pid>` 是应用内更新用的（`updater.rs` 选 `Lumi-Linux-x86_64-*.tar.xz`，校验 digest 后解压、启动新包的 install.sh 再退出）。
- 平台代码：`unixsys.rs`（单实例 Unix 套接字 `$XDG_RUNTIME_DIR/lumi-gui.sock`、logind 防睡眠、xdg-open、剪贴板 wl-copy / xclip / xsel、D-Bus 通知、gsettings 深色），`winsys.rs` 里同名函数在 Linux 转过去；`tray.rs` 用 ksni；`prefs.rs` 的偏好在 `$XDG_CONFIG_HOME/<org>/prefs.json`（键与注册表路径相同）；`localmodels.rs` 读 `/proc/net/tcp[6]`；数据目录 `xxt_core::paths::default_desktop_data_dir()`（`$XDG_DATA_HOME/Lumi`）。Linux 专用的 `Command::new("名字")` 行尾加 `// Linux: PATH only`（`source_rules.rs` 认这个标记）。
- 账号加密（`xxt-core/src/syskey.rs`）：每个进程（窗口、任务进程、`--cli`）启动时取数据密钥：`XXTPLUS_DATA_KEY` > 已有的 `data.key` > Secret Service（GNOME Keyring / KWallet，属性 application=lumi purpose=data-key）> 新建 `data.key`（600，目录 700）。`data.key` 一旦存在就一直用它；坏了报错、不覆盖。`XXTPLUS_NO_KEYRING=1` 跳过密钥环（测试必须设）。
- 窗口：同时有 DISPLAY 和 WAYLAND_DISPLAY 时去掉 WAYLAND_DISPLAY 走 XWayland（预览要 X11 窗口；`LUMI_WAYLAND=1` 保留原生 Wayland、没有预览）；都没有时打印用 `--cli` 的提示、退出码 2。`--uninstall` 在 Linux 只提示运行 install.sh。
- 图标：界面图标是 Segoe Fluent Icons 的码位（`theme.slint` 的 `Icons`），Windows 用系统字体；Linux 没有它（也不能随软件分发），用内置的 `ui/assets/lumi-icons.ttf`（`assets/make_linux_icons.py` 从 Fluent UI System Icons（MIT）取同样的图标放到同样的码位，约 11 KB）。`Theme.icon-font` 按 `Platform.os` 选。macOS 用同一个字体。**界面里加图标（`Icons`、`fields.rs`、`schema.json`）时同时在 `make_linux_icons.py` 的 `MAP` 里加上并重新生成**（测试 `every_icon_is_in_the_built_in_font`）。
- 体积：Linux 包用 xz 压缩（1.0.0：12.8 MiB；gzip 时 16.1 MB，超过 15 MiB），主程序比 Windows 大（X11 + Wayland 两套后端、D-Bus）。
- 命令行（`xxt-worker/src/cli.rs`，`lumi --cli [--data <目录>] init|set|show|courses|run [--yes]`）：给没有屏幕的电脑（服务器、AI 代理的虚拟机）。和窗口共用数据目录和 `config.ini`；`set` 只接受模板或 `schema.json` 里有的设置项；`run` 把事件翻译成文字（终端里进度单行刷新，写到文件时每 10% 一行），`--yes` 不装输入、全用默认回答。用户文档 `docs/CLI.md`。
- 测试：这台开发机没有 Linux，Linux 的编译和测试在 CI 的 `linux` 任务（`packaging/linux/ci_smoke.sh`：临时 HOME 安装、无显示提示、data.key 权限与密文、gnome-keyring、Xvfb 截图、卸载；`ci_cli_mock.sh`：debug 构建的命令行对着模拟服务器跑完一门课）。有 WSL 时可以在 WSLg 里实跑界面和预览。

## 安卓版（`android/`）

- Kotlin + Compose 界面，任务核心是 Rust 的 `libxxtplus.so`（经 `TaskBridge.kt` / `NativeBridge` 调用），验证码模型在 APK 里是 `assets/ocr/common_old.onnx.xz`。发布包必须用正式签名，没有密钥时构建报错。手机设置与电脑版共用同一份表单（`schema.json`），差异：检测局域网模型（代替本机模型）、推送默认系统通知；接口地址可以是 https 或局域网 http。详见 `android/README.md`。正式包的仪器测试（`xxtplus.testRelease`）里测试直接调用的类要写进 `test-release-keep.pro`；先卸掉模拟器上的调试包，否则签名不同装不上，Gradle 仍会显示成功（0 项测试）。
- 任务在独立的 `:worker` 进程里跑（`TaskService`，前台服务，持有唤醒锁 + Wi-Fi 锁）。被系统杀掉后：`START_STICKY` + `run.json` 重新开始（最多 5 次，平稳 30 分钟后重新计数）；很多国产系统不执行 START_STICKY，`Watchdog.kt` 每 10 分钟一个闹钟检查并拉起（后台启动前台服务需要电池优化豁免）。界面每 5 秒检查 `:worker` 进程，20 分钟无输出判卡住。
- 后台能否联网取决于电池优化豁免和流量节省白名单（`KeepAlive.backgroundNetworkProblems`），点“开始运行”时缺就先引导去开（也可“仍然开始”）。网络变化时通知核心丢弃旧连接。
- 构建：AGP 9.5.3、Kotlin 2.5.0、Gradle 9.9.4，`compileSdk` 37.1（AndroidX 需要；`targetSdk` 仍是 35，行为不变）。
- 发布包开启 R8：`proguard-rules.pro` 保留原生库按名字回调的类；`minifyReleaseWithR8` 后检查 `mapping.txt`。
- 状态栏和导航栏图标的深浅跟随应用自己的主题（`Theme.kt` 的 `AppTheme`，`enableEdgeToEdge` 只看系统）；任务通知的文字在 `RunNotice.kt`。
- 界面与电脑版一致：`Theme.kt` 的颜色、圆角、动画时长和 `theme.slint` 相同，`Components.kt` 对应电脑版的卡片 / 按钮 / 状态标签 / 数据块 / 分段控件 / 题目卡片，改桌面样式时同步改。
- 模拟器：`D:\Android` 里装了 `system-images;android-35;default;x86_64`，AVD 名 `xxtplus35`（sdkmanager 的包名含分号，从 PowerShell 调用要用 `--package_file`）。

## macOS、iOS 和鸿蒙版（1.2.0 起，测试版）

- 没有真机，也没有 Mac：苹果两端只在 GitHub 的 Mac 上编译和测试（CI 的 `macos`、`macos-glass`、`ios`；推送前可以在 Windows 上先查类型：装好苹果的编译目标，`CC_` / `AR_` 指向什么都不做的假编译器，`cargo clippy --target aarch64-apple-darwin -p xxt-desktop`；核心同样能查 `aarch64-apple-ios` 和 `aarch64-unknown-linux-ohos`），鸿蒙在 CI 的 `harmony` 编译。真机验证之前只发 Beta。
- Rust 把鸿蒙算作 `target_os = "linux"`（`target_env = "ohos"`）：写 Linux 分支时想一下鸿蒙，不该进的用 `not(target_env = "ohos")` 排除。`hotpatch::platform()` 是 `harmony` / `ios` / `macos-aarch64` / `macos-x86_64`。
- **macOS**：`xxt-desktop` 本身。`macsys.rs`（防睡眠、打开链接、剪贴板、通知）、`unixsock.rs`（单实例套接字，与 Linux 共用）、`tray.rs`（菜单栏）、`preview.rs`（wry 子视图）。数据在 `~/Library/Application Support/Lumi`；账号密钥用 `data.key`，不用钥匙串（临时签名的程序每次更新都会反复弹授权）。`build_macos.sh` 打 dmg，应用内更新是下载校验后打开 dmg、由用户拖入替换。屏幕读题的入口隐藏。界面字体是系统自带的 Hiragino Sans GB（`theme.slint` 的 `ui-font`）：macOS 15 起苹方的轮廓格式界面库读不了，会退回到粗细不一的字体。
- **iOS**（`ios/`，见其 README）：SwiftUI。数据密钥在钥匙串；运行时屏幕常亮；`Background.swift` 在 iOS 26 起申请 `BGContinuedProcessingTask`；没有许可就在进后台时 `suspend`、回来时 `networkChanged` + 解除。`build_ios.sh` 生成未签名 ipa，`--test` 跑模拟器界面测试。
- **鸿蒙**（`harmony/`，见其 README）：ArkUI 状态管理 V2，手机、平板、电脑一个包，840 vp 起两栏。长时任务手机用 `dataTransfer`（10 分钟内必须更新进度）、电脑用 `taskKeeping`。`build_harmony.ps1` 生成未签名 hap。hvigor 不接受中文路径（会看穿文件夹联接），这时脚本把工程复制到 `-WorkDir`（或 `LUMI_HARMONY_WORK`，默认临时文件夹）再构建。`Repeat` 列表里键没变的行不会换成新数据：会就地变化的行要按键从状态里取（`live`），或把显示的内容都放进键里。图标用 `SymbolGlyph`，不要用 ▶ ⚙ 这类字符（会显示成彩色表情）。实测用 DevEco 的模拟器（`tools\emulator\Emulator.exe`，HarmonyOS 6.1.1 的手机 `LumiPhone` 和电脑 `LumiPC`，在 `D:\DevTools\harmony-emulator`）：`LUMI_HARMONY_DEBUG_CORE=1` 加 `-Emulator` 构建，`hdc install` 可以直接装未签名包，`hdc file send -b <包名>` 往应用的 `files/data` 放 `debug-fakeclass.flag` 就能跑假上课。DevEco 自动签名会改 `build-profile.json5`，**不要提交**。
- iOS 和鸿蒙的任务在应用进程里：停止是协作式的（`xxt_core::stop`），同时只有一次运行；没有“20 分钟无输出自动重启”。不许用静音音频等办法骗取后台时间。
- 版本号还写在 `ios/Lumi.xcodeproj/project.pbxproj`（`LUMI_VERSION`、`MARKETING_VERSION`）和 `harmony/AppScope/app.json5`（`versionCode` 规则与安卓相同），构建脚本会核对。图标用 `assets/render_mobile_icon.py` 生成。
- 改了安卓的界面文字或流程，同步改这两个应用。

## 匿名统计与后台

- `telemetry.rs`：`common.telemetry` **默认开启**，引导里说明并可关闭。只收固定分类名下的数字（`count` / `timing` / `gauge`，名字必须在白名单里，否则丢弃——不要把课程名、题目等当名字传）；崩溃用 `record_crash`（类型 + 程序内代码位置 + 脱敏后的消息）。只有发行构建会上传（`released()`）；`XXTPLUS_TELEMETRY_URL` 可以覆盖（只接受 https 或 127.0.0.1），设成 `off` 一律不上传：**启动发行版做测试时必须设 `off`**。关闭开关会删除本机的统计和队列。新增统计项时同步 `server/telemetry/worker.js` 的 `KEY`。“反馈问题”是打开预填的 GitHub Issue（`xxt_core::feedback`：用户写的描述 + 版本、系统、答题设置 + 可选的最近一次运行的警告和错误，不含账号、密码、Key），软件里没有任何令牌。
- 统计后台（`server/telemetry/`）：同一份 `worker.js`，自建服务器在华为云 ECS（`selfhost/`，Node 22 + `node:sqlite`，systemd 服务 `xxtplus-telemetry`，地址 `https://113.44.140.180:8443/v1/report`），也可部署到 Cloudflare Workers + D1。用 IP 访问所以证书是自签的：应用内置这张证书（`TELEMETRY_CERT`）并只信任它，**服务器换证书必须同时发新版应用**。更新服务器程序：把 `worker.js`、`schema.sql`、`package.json`、`selfhost/` 传上去后 `bash selfhost/install.sh 113.44.140.180 8443`（**部署要用户同意**）。管理密码是 `ADMIN_TOKEN`，只有所有者知道。用户说明在 `PRIVACY.md`。

## 开发注意事项

- 不要把真实账号、密码、cookies、个人 `config.ini`、运行日志或私钥加入版本控制。
- HTTPS 根证书（`http::default_roots`）：Mozilla 列表 + Windows 系统根证书（为 Watt Toolkit 等会拦截 HTTPS 的程序，否则 UnknownIssuer）；钉扎证书的请求（统计服务器）不受影响。`tests/fixtures/tls/` 是测试用的 CA 和 localhost 证书，不是机密。
- 启动 Windows 自带程序（powershell、tasklist、cmd、netstat 等）一律用 `system_exe()` 的完整路径（只写程序名时 Windows 先在 exe 所在文件夹里找，安装程序在“下载”文件夹里，可能运行冒名文件；测试 `source_rules.rs`）。
- 第三方许可证清单在 `THIRD_PARTY_NOTICES.md`，换依赖时同步更新。
