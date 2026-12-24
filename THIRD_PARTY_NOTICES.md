# 第三方软件声明

Lumi 课光以 GPL-3.0 发布（见 `LICENSE`），基于开源项目 [Samueli924/chaoxing](https://github.com/Samueli924/chaoxing)（GPL-3.0）：核心逻辑来自原仓库，本项目用 Rust 重新实现。发行包里包含下列第三方软件，它们各自的许可证都允许与 GPL-3.0 的程序一起分发。

## 应用

电脑版和手机版的程序都由 Rust 编译，第三方代码静态链接进程序文件。依赖的完整清单和版本在 `rust/Cargo.lock`；`cargo deny check licenses`（`rust/deny.toml`，CI 每次都检查）确认每个依赖的许可证都在允许的列表里，且都可以与 GPL-3.0 的程序一起分发。各依赖的完整许可证文本在其源码包里（crates.io）。`cd rust; cargo deny list -l license` 可以列出每个依赖的许可证。

### 主要组件

| 软件 | 版本 | 许可证 | 用途 |
|---|---|---|---|
| Slint | 1.19 | GPL-3.0-only（本项目选用；另有 Slint 免版税 / 商业许可） | 电脑版界面、安装程序 |
| wry、webview2-com | 0.58 / 0.39 | MIT 或 Apache-2.0 | 电脑版视频预览（嵌入 WebView2） |
| Microsoft Edge WebView2 运行时 | — | 微软许可，系统组件，不随发行包分发（缺少时安装程序从微软下载） | 视频预览 |
| ddddocr 文字识别模型 `common_old.onnx` | 1.6.1 | MIT | 验证码识别（发行包 `ocr\` 目录 / APK assets，xz 压缩；由本项目的 `xxt-onnx` 运行） |
| ureq、rustls、ring、webpki-roots、webpki-root-certs | 3 / 0.23 / 0.17 / 1 / 1 | MIT 或 Apache-2.0；ring 另含 ISC；webpki-roots、webpki-root-certs 的证书数据为 CDLA-Permissive-2.0 | HTTPS（Windows 上另外信任系统的根证书） |
| scraper、html5ever、selectors、cssparser | 0.24 等 | ISC / MIT 或 Apache-2.0 / MPL-2.0（selectors、cssparser、dtoa-short） | 解析超星页面 |
| ttf-parser | 0.25 | MIT 或 Apache-2.0 | 识别超星的字体反爬 |
| ed25519-dalek、curve25519-dalek | 2 / 4 | BSD-3-Clause | 规则包签名校验 |
| liblzma（含 xz） | 0.4 | MIT 或 Apache-2.0；xz 为 0BSD | 安装程序的安装内容、解压验证码模型 |
| tar、zip | 0.4 / 9 | MIT 或 Apache-2.0 / MIT | 安装内容、手机分享日志 |
| zopfli | 0.8 | Apache-2.0 | zip 的依赖（手机分享日志） |
| ICU4X 组件（icu_*、zerovec 等） | 2.x | Unicode-3.0 | 界面文字排版 |
| parley、parley_engine | 0.12 | MIT 或 Apache-2.0；parley_engine 有本项目的修改（`rust/patches/README.md`） | 界面文字排版 |
| tiny-skia、femtovg | 0.12 / 0.28 | BSD-3-Clause / MIT 或 Apache-2.0；femtovg 有本项目的修改（`rust/patches/README.md`） | 界面绘制 |
| Backdrop（[Kyant0/AndroidLiquidGlass](https://github.com/Kyant0/AndroidLiquidGlass)，Copyright 2025 Kyant） | — | Apache-2.0；电脑版、iOS 和鸿蒙版使用移植并修改过的折射和色散公式（`rust/patches/femtovg`、`rust/crates/xxt-core/src/glasspane.rs`），安卓版见下 | 液态玻璃 |
| objc2 系列 | 见 `Cargo.lock` | MIT（部分为 Zlib 或 Apache-2.0 可选） | macOS 版的窗口、通知、菜单栏和系统的液态玻璃 |
| jni | 0.21 | MIT 或 Apache-2.0 | 手机版 Kotlin 与 Rust 的接口 |
| windows（微软） | 0.62 | MIT 或 Apache-2.0 | 电脑版屏幕读题（UI Automation 读取和填写页面） |

其余依赖（约 500 个，含构建时才用的）都是 MIT、Apache-2.0、BSD、ISC、Zlib、BSL-1.0、Unicode-3.0、MPL-2.0、CC0 等宽松许可证。MPL-2.0 的 selectors / cssparser / dtoa-short 未经修改，源码见 crates.io。

### Linux 版另外包含

| 软件 | 许可证 | 用途 |
|---|---|---|
| ksni | Unlicense | 托盘图标（StatusNotifierItem） |
| Fluent UI System Icons（微软） | MIT | 界面图标（`lumi-icons.ttf`，只取用到的 50 个，编译进程序；Windows 用系统的 Segoe Fluent Icons） |
| zbus、secret-service | MIT / MIT 或 Apache-2.0 | D-Bus：通知、防止睡眠、系统密钥环、屏幕读题（AT-SPI） |
| x11rb | MIT 或 Apache-2.0 | 屏幕读题的快捷键、截图和点击（X11） |
| gtk-rs（gtk、glib、gdk 等）、webkit2gtk-rs | MIT | `lumi-preview` 调用系统的 WebKitGTK |
| WebKitGTK、GTK、GStreamer | LGPL-2.1 及以上，系统组件，不随发行包分发（`lumi-preview` 动态链接系统里的库） | 视频预览 |

### Android 版另外包含

| 软件 | 许可证 | 用途 |
|---|---|---|
| Kotlin 标准库、kotlinx.coroutines | Apache-2.0 | 应用代码 |
| AndroidX、Jetpack Compose、Material 3、Material Icons | Apache-2.0 | 界面 |
| Backdrop 2.0.1（`io.github.kyant0:backdrop`）、Shapes 1.2.1（`io.github.kyant0:shapes`），Copyright 2025 Kyant | Apache-2.0；`Glass.kt` 里的折射着色器由 Backdrop 的修改而来 | 液态玻璃 |

### 开发工具（不随发行包分发）

Rust 工具链（MIT 或 Apache-2.0）、cargo-deny、cargo-ndk（MIT 或 Apache-2.0）；Python 工具（`requirements-dev.txt`：ddddocr（MIT，只取它的模型）、ONNX Runtime（MIT）、NumPy（BSD-3-Clause）、Pillow（MIT-CMU））；Node.js 自带的测试运行器。

## 统计后台

`server/telemetry/` 是本项目自己的代码，没有第三方依赖；运行在 Node.js 22 上（`selfhost/`），也可以部署到 Cloudflare Workers 和 D1。

## 商标和图标

“超星”是其权利人的商标。本项目与课程平台官方没有任何关联。应用图标（白色四芒星）是本项目原创，由 `assets/render_icon.py` 用矢量路径绘制，不含任何第三方图片。
