# 更新记录

每次修改都在“未发布”下记一条（改了什么、为什么、有没有兼容影响）；发版时把它们移到新版本号下面。面向用户的发布说明另写（不重要的更新只写“解决了一些已知问题。”）。

## 未发布

- 文字：网站、README 和仓库简介的介绍语改为“自动化客户端”，不再写“超星的”。
- CI（维护）：Python 测试设 `PYTHONUTF8` / `PYTHONIOENCODING`（Windows 运行器的 cp1252 控制台打印不了中文日志，15 个测试报错）；`test_images` 的模拟响应补上 `request.headers`（新版 openai 构造错误时会读它）；安卓任务不再用 `android-actions/setup-android`（在运行器上接受预览版许可时失败），直接用运行器自带的 SDK 装 NDK。只改测试和 CI，应用不变。

## 1.0.0

- 发布：搬到新仓库 **Kerxs/Lumi**（网站 `kerxs.github.io/Lumi`），版本号从 1.0.0 重新开始。应用内更新、项目主页、反馈、规则包渠道都改读新仓库（`updater.rs` / `rules.rs` / `telemetry.rs` / `Updater.kt` 的 `REPO`）。老版本只认旧仓库 `Kerxs/XueXiTong-Plus`、按版本号比较，所以旧仓库发一个过渡版本 `v1.3.8`（比 1.3.7 新），里面放的就是 Lumi 1.0.0 的安装文件，之后旧仓库存档。安卓 `versionCode` 改为 100000 + 主×10000 + 次×100 + 修订（1.0.0 = 110000，必须比旧的 10307 大才能覆盖安装）。规则包：应用记住了上次的 `seq`，所以 `packaging/hotfix.py rules build` 在新渠道还没有清单时接着旧渠道的 seq 编号（旧包 id 记为撤回、不再复用；测试 `test_rules_on_the_new_repository_continue_the_old_seq`）；新渠道不存在时应用照常用内置规则。
- 文字：界面、提示、日志、安装程序、网站、README、文档、代码注释和宣传视频里平台统一写作“超星”，不再用平台 App 的名字；免责声明改为不点名（“本软件与任何课程平台官方都没有关联”，意思不变，所以 `DISCLAIMER_VERSION` 没有加 1，老用户不用重新抄写）。只有旧版安装的识别和迁移代码（`xxt_winsetup::legacy`、`prefs::LEGACY_APP_NAME` 及其测试，1.3.5 的 Python 代码里的安装文件夹 / exe / 注册表名和 `build_windows.ps1` 的旧文件清理）保留旧名字：它们必须和老用户电脑上的真实名字一致。
- 改名：软件改名为 **Lumi 课光**，换成原创图标（黑底白色四芒星，`assets/render_icon.py` / `render_android_icon.py` 用矢量路径生成），不再使用以超星官方图标为底图的图标（删除 `assets/chaoxing_official.jpg`、`learning_plus.*`）。电脑版：`Lumi.exe` / `卸载Lumi.exe`，默认安装到 `%LOCALAPPDATA%\Programs\Lumi`，快捷方式“Lumi 课光”，“应用和功能”条目 `Lumi`，数据文件夹 `%APPDATA%\Lumi`，界面设置 `HKCU\Software\Lumi\Lumi`；发行文件 `Lumi-Setup-<版本>.exe`、`Lumi-Windows-<版本>.zip`、`Lumi-Android-<版本>.apk`。手机版只改显示名和图标（包名不变，覆盖升级）。界面配色跟着图标改为黑白：中性灰（去掉了偏蓝的色调），主按钮、开关、选中项浅色时黑色、深色时白色，深色背景是图标的 #111111；彩色只留给状态（完成绿、暂停琥珀、停止 / 错误红）；圆角 8 / 12 → 10 / 14。电脑 `theme.slint`、手机 `Theme.kt`、网站 `style.css` 一起改（网站正文里的链接改为下划线）。
  - 兼容：从 1.3.7 及以前升级时自动迁移。安装程序找到旧安装（旧“应用和功能”条目或默认目录），文件夹名是旧名字的换成同级的 `Lumi`，装好后删除旧快捷方式、旧条目和旧安装目录（`xxt_winsetup::legacy`，测试 `old_install_next_to_the_new_one_is_removed`、`same_folder_keeps_the_new_files`、`refuses_what_is_not_an_idle_old_install`）；当时删不掉的，新版本启动时再删。第一次启动把 `%APPDATA%\ChaoxingDesktop` 整体改名为 `%APPDATA%\Lumi`，改名失败（文件被占用）就先用旧文件夹、下次再搬（`paths::windows_data_dir_in`，测试 `old_data_folder_is_moved_once`、`busy_old_folder_is_used_until_it_can_move`）；加密附加熵不变，已保存的账号照常能解开（测试 `accounts_saved_before_the_rename_still_decrypt`）。界面设置在新位置为空时从旧位置复制一次（`prefs::migrate_legacy`，测试 `old_preferences_are_copied_once_to_the_new_place`）。卸载时“删除全部数据”也删旧的数据文件夹和旧设置。旧版的应用内更新能选中新文件名（测试 `renamed_release_files_are_still_picked_by_old_versions`）。安装包格式、安卓包名、环境变量都不变（仓库见 1.0.0 的“发布”一条）。
- 界面：启动动画重做为“星芒点亮”（电脑 `ui/splash.slint`、手机 `Splash.kt`，代替逐字打出“Lumi 课光”）：一个光点转着展开成图标里的四芒星，闪一下，背后长出黑色圆角底块，“Lumi 课光”从图标后面滑出，然后照旧飞到标题栏 / 左上角的品牌位置（约 1.3 秒，以前约 2.5 秒）。星芒用与 `assets/render_icon.py` 相同的曲线画，任何缩放都清晰；深色主题下底块带一圈细描边（和背景同色）。电脑版落地后标题直接显示（不再 100 ms 交叉淡入：飞过去的那份已在同一位置，淡入反而闪一下）。手机 Android 12+ 的系统启动画面只留背景色（`splash_icon.xml`），否则系统图标消失后星芒又从头开始。点一下跳过、关闭“界面动画”不显示、等加载完成再飞，这些不变。测试用：界面脚本步骤 `splash` 重放启动动画，`promo/record.py splash [dark]` 录下来逐帧检查。
- 宣传（维护）：四个宣传视频重做，风格跟图标一致：黑白配色（去掉蓝色），片头和片尾是和启动动画同样的“星芒点亮”，字幕改成带小星芒的黑色胶囊，教程的步骤标签同样，阶段之间加标题卡（安装 / 设置 / 选课 / 运行）。镜头停在预览视频上的那段压到约 1 秒，其余按接近真实的速度播放（介绍 52 秒、电脑教程 88 秒、手机教程 76 秒、竖屏 22 秒）；换了配乐，音效改为 `edit.py` 里合成的一套（轻点击、星芒叮声、切换的轻“嗖”）。内容重新编排：介绍加了“随时暂停，进度不丢”和“自动做什么，你说了算”（设置 → 自动完成）；电脑教程结尾是“设置随时可改，改完自动保存”；手机教程结尾和竖屏视频加了通知栏（运行通知里的暂停 / 停止）。录制脚本（`promo/record.py`、`PromoScript.kt`）相应改动、停顿缩短；`edit.py` 的星芒用 `assets/render_icon.py` 的同一组曲线。只影响宣传素材，应用本身不变。
- 修复：断网恢复 / 手机切换 Wi-Fi 和流量后丢弃旧连接时（`http::reset_connections`），没有过期时间的 cookie（登录得到的会话 cookie、从 cookies.txt 读入的）也一起丢了，之后的请求都是未登录状态，要等章节失败重新登录才恢复。现在这些 cookie 保留（测试 `one_session_and_cookies_survive_reset`；移植 Python 测试时发现）。
- 界面：运行日志补回 1.3.5 的级别筛选（全部 / 信息 / 警告 / 错误）和“复制当前日志”（1.3.6 重写时丢了；`log_accepts` / `visible_log_text`，测试 `log_filter_groups_and_visible_text_match_python`）。
- 修复：关闭方式设成“后台运行”但托盘图标没能加上（资源管理器没运行等）时，点 × 会把窗口藏起来、再也找不回来；现在这种情况直接退出（同 1.3.5）。注册表里不认识的关闭方式按“每次询问”处理（`close_action`，测试 `close_action_defaults_migrates_and_ignores_bad_values`）。识别课程的超时定时器不再泄漏。
- 界面：电脑版补回 1.3.5 的动画（1.3.6 重写时大多没做）。启动画面（设置里一直有“启动动画”开关，但 1.3.6 没有启动画面）：星芒点亮（见上面一条），然后图标和每个字飞到标题栏的位置，点一下跳过（`ui/splash.slint`）；最小化 / 隐藏到托盘 / 退出前内容淡出缩小，最大化 / 还原先淡一下再改尺寸；切换运行 / 设置页和设置条目时内容淡入上移；设置菜单只有一个高亮块在条目间滑动；对话框淡入放大；运行中状态点呼吸（80 ms 定时器，窗口隐藏或最小化时停）；账号提醒条展开；安装 / 卸载程序完成页的勾号弹出。关闭“界面动画”时全部立即完成、不显示启动画面。窄窗口里视频面板的“单个 / 网格 / 关闭”换到第二行，不再超出面板。
- 界面：电脑版窗口大小和排版自适应。第一次启动按鼠标所在屏幕的可用区域取 80%（不超过 1600×1000）并居中；保存的尺寸比现在的屏幕大（换显示器、改缩放）时缩到屏幕内（`adaptive.rs`，测试 `first_start_takes_a_share_of_the_screen` 等）。最小尺寸 960×640 → 820×600：运行面板左栏最窄到 430、右侧预览最窄到 280，两栏都保留；左栏放不下时整列滚动、日志不再被挤出窗口（1.3.5 的 Issue #1 修复，1.3.6 重写时漏了：默认 1280×820 有账号提醒条时日志就被截掉）。设置页窄窗口时菜单变窄，宽窗口时内容限制最大宽度、菜单和内容一起居中。
- 界面：设置里的红点从只在导航“设置”上，改为也标在需要处理的那一项上（账号、答题来源、通知推送）。电脑和手机共用 `xxt_core::settings::section_alerts`；导航“设置”有红点 = 至少一项需要处理（以前只看账号）。手机底部导航的“设置”也加了红点。推送只在地址填了但不是链接、或 Telegram 缺 Chat ID 时提示（模板默认的“Server酱 + 空地址”就是不推送，不提示）。测试 `section_alerts_point_at_the_entry_to_fix`。
- 测试（维护）：Python 测试全部移植到 Rust，`docs/maintenance/python-tests-audit.md` 每一行都是“已移植”（写明 Rust 测试名；Qt / PyInstaller / Chaquopy / 代码热更新的旧测试在 Rust 对应实现上测同样的行为）。新增本机模拟超星的完整运行场景（`xxt-core/tests/scenario_*.rs`：章节重试与重新登录、未开放 / 锁定章节、视频结尾确认与“待确认”、验证码重新开始、章节检测答题提交 / 保存 / 已批阅 / 已截止 / 反复失败、作业、课堂活动、直播、一次一个视频、暂停、手动提醒的确认与撤回）、手机桥对模拟服务器的运行、安装器（注册、WebView2 安装、安装内容越界）、规则包本机渠道、界面决策（自动重启、卡住判断、预览、引导）等测试。为此做的不改变行为的改动：规则加只在 debug 构建存在的 `rules::override_for_tests`（测试缩短等待；发行构建没有）和 `live.report_every`（默认仍 59 秒）；一些决策从界面 / 安装代码里抽成纯函数（`app.rs` 的 `exit_kind` / `next_restart` / `is_hung` / `replay_answer` / `parse_courses_output` 等，`xxt-winsetup` 的 `needs_register` / `folder_removal_command` / `webview2::install_with`，`localmodels::detect_ports`）。移植中发现并修好的问题见上面几条（cookie 丢失、关闭方式、日志筛选）。测试 `pause_is_not_watching_time` 在电脑很忙时偶尔失败：它在暂停 3 秒（按钟表时间）后就取消暂停，任务可能还没走到下一个暂停检查点、根本没停下；现在等日志里出现“任务已暂停”后再停 3 秒（`scene::wait_for_log`，只改测试，满负载下连续通过）。

## 1.3.7（2026-12-10）

### 修复
- 修复：从旧版本（如 1.3.2、1.3.5）应用内更新时，安装程序可能报“无法移除旧版本文件：拒绝访问。(os error 5)”而装不上。旧版本发起更新后可能还没退出完，或文件正被杀毒软件等短暂占用：安装程序现在先等旧程序退出（最多 20 秒），删除旧文件时逐个重试（最多 15 秒，只读文件也能删），仍删不掉的旧文件不再让安装失败（新版本用不到它们），由新版本下次启动时在后台删除。回归测试 `xxt-winsetup` 的 `locked_or_read_only_old_files_do_not_fail_the_upgrade`。检查“程序是否在运行”时只看从这个安装目录启动的进程，别处的另一份旧版本不再挡住安装和卸载（回归测试 `only_processes_from_the_install_folder_count`）。已用 1.3.5 安装目录实测升级：旧程序 3 秒后才退出 + 旧文件被占用、旧文件一直被占用、升级后卸载，三种情况都成功。
- 修复：1.3.6 的直播任务点看不完：每场直播 1 秒后就被当成“已停止”，章节失败重试、重新登录后整次运行以退出码 2 结束（`live.rs` 把 `stop::sleep` 的返回值理解反了：它睡完返回 true、被停止才返回 false）。同样的写反让验证码只试 1 次而不是 3 次（`captcha.rs`），“增加章节学习次数”的等待也一样（`chaoxing.rs`，无实际影响）。回归测试：`live` 的 `watched_minute_by_minute`、`a_stop_while_waiting_stops`，`captcha` 的 `three_tries_before_giving_up`（本机假服务器 `testsrv.rs`）。

### 维护
- 测试（维护）：把 Python 测试里的行为移植成 Rust 测试，为以后删除 1.3.5 的 Python 代码做准备；对照表在 `docs/maintenance/python-tests-audit.md`。新增卡片解析（附件类型、音视频、不认识的卡片）、网络等待与重试、暂停、匿名统计（白名单、关闭即删除、队列上限、崩溃脱敏）、日志保留、题目图片地址、备用 AI 服务商（列表编辑、切换与跳过、内容审核）、AI 合并提问（用本机假模型服务测请求次数和内容）、空检测页分类、已批阅识别、卡片匹配、直播预览地址等测试；答案匹配的判断题别名、结果页变体、部首字、短选项、题库错字加进 `gen_matching_fixtures.py` 生成的对照数据。只加测试，程序行为没有变化。

## 1.3.6（2026-12-10，Rust 重写）

### 变更
- 整个应用用 Rust 重写：电脑版界面（Slint）、任务进程、安装 / 卸载程序，手机版任务核心（JNI，`libxxtplus.so`）。任务处理规则与 1.3.5 逐条一致（Python 代码保留为行为规格）。
- 手机版改为正式版：不再用 Chaquopy 和 ONNX Runtime，验证码由 Rust 识别，与电脑版同一模型、同一预处理；必须用正式签名构建。
- 手机新增“检测局域网模型”，接口地址允许局域网 http；设置与电脑版共用同一份表单。
- “自动更新任务代码”改为签名的“任务规则包”（`rules-manifest.json` / `xxtplus-rules-<id>.json`，同一渠道、同一把密钥）；1.3.5 及以前的代码热更新渠道不动。
- 体积（第一步，目标每个包 ≤ 30 MiB，内容不减）：release 编译改为体积优先（`opt-level = "s"` + 完整 LTO；任务核心和验证码推理仍按速度优化）；卸载程序从主程序的完整副本改为一个小启动器（0.3 MiB，运行主程序 `--uninstall` 并转发参数和退出码，卸载界面、`--quiet`、`--keep-account` 和注册表卸载命令不变）。结果：安装程序 73.0 → 29.1 MiB，免安装 zip 85.5 → 23.4 MiB，APK 47.9 → 24.7 MiB。
- 体积（第二步，目标每个包 ≤ 15 MiB，内容不减）：安装程序 29.1 → 12.3 MiB，免安装 zip 23.4 → 13.4 MiB，APK 24.7 → 14.6 MiB。
  - 验证码推理从 tract 换成自写的 `xxt-onnx`（只实现这个模型用到的 17 个算子），输出与 onnxruntime 逐位相同（400 个生成样本；tract 有 28 个不同），识别结果与 ddddocr 相同。
  - 任务进程并进主程序：主程序 `--worker / --list-courses / --selftest`，不再单独发 `chaoxing-worker.exe`（升级时删除旧文件）；任务行为、输出和退出码不变。
  - 模型以 xz 发行（`ocr/common_old.onnx.xz`，13 → 6.1 MB），读取时在内存里解压；手机升级后删除旧的未压缩模型。
  - 安装程序改为小启动器 + 一条整体压缩的数据（安装界面和应用共用代码只存一份），启动时把安装界面解到临时目录运行，结束后删除。
  - 编译改为 `opt-level = "z"`（验证码推理仍为 3）；字体反爬映射表从 1.5 MB JSON 改为 0.6 MB 二进制（测试核对两者完全一致）；zip 用 zopfli 压缩。
  - Slint 的排版库 parley_engine 打补丁，不链接 ICU4X 的中日文分词词典和东南亚文字的 LSTM 模型（约 2.2 MiB）：中文显示和换行不变；文本框里中日文双击选词改为逐字；泰、老、高棉、缅文长行不按词断行（界面没有这些文字）。见 `rust/patches/README.md`。
  - 程序里不再含有构建机器的用户路径（`--remap-path-prefix`）。
- 修复：`Setup.exe --extract` 不带目录时会把文件解到当前文件夹；现在提示用法并返回 2。

### 维护基线
- 新增 `rust/check.ps1`（`cargo fmt --check`、clippy `-D warnings`、`cargo test`、`cargo deny check`），CI 每次推送都跑；CI 的安卓任务改为 cargo-ndk 构建。
- 去掉不用的依赖 `anyhow`、`tract-onnx`（连带 RUSTSEC-2026-0217 的那条依赖链）。
- 依赖审计：`time` 升级（RUSTSEC-2026-0009），`tract-onnx` 0.21 → 0.22（RUSTSEC-2026-0217，验证码 12 个样本仍与 ddddocr 一致），`zip` 2 → 9（RUSTSEC-2026-0367 等）。`deny.toml` 写明理由后忽略三条：curve25519-dalek 的 AVX-512 后端问题（只在 nightly 编译器上启用）、ttf-parser 和 chrono 不再维护（无已知漏洞，计划替换）。
- 新增手机运行链路测试 `runReportsEventsAndEnds`（调试包和发布包都跑）；release 构建检查 R8 没有改掉 `TaskService$Sink.emit`。
- 修复 Python 测试 `test_android_bridge` 在 Windows 上因日志文件未关闭而失败。
- 手机原生库的 cargo 输出放到 ASCII 路径（NDK 链接器打不开含中文的路径）。
- `THIRD_PARTY_NOTICES.md` 改为 1.3.6 实际分发的组件。

### 修复与宣传素材
- 修复：设置页和开始引导里，文本输入框打一个字就失去焦点（API Key 最明显：它一变就重新获取模型列表）。原因是每次改值都整个替换表单行的模型，所有行（包括正在输入的那个）都被重建。现在两张表单各用一个常驻模型，按字段 id 原地更新（`fields::sync`）：正在输入的行只更新数据，模型列表等行只插入 / 删除，其他字段的值从外部改变时（例如点模型按钮）那一行重建以显示新值。回归测试在 `fields.rs`。
- 修复：开始引导的“账号”一步里，两个输入框被拉伸占满整张卡片（卡片按最长一页的高度排版，这一页没有顶部对齐）。`onboarding.slint` 的 `AccountPage` 加 `alignment: start`。
- 宣传素材改为录制 1.3.6 的真实界面（以前是 1.3.5 的 Qt 界面）：cargo 特性 `promo`（默认关闭，发行构建和 CI 都不开）给 `xxt-core` 一份虚构的运行剧情和课程列表，给电脑版和安装程序一个从标准输入接收鼠标 / 键盘 / 录屏命令的控制通道（`xxt-desktop/src/promo.rs`）；手机用仪器测试 `PromoScript`（只有传 `-e promo true` 才运行，平时跳过）。构建配置 `[profile.promo]`（release + debug-assertions），gradle `-Pxxtplus.promo=true` 只用于调试包。录制脚本 `promo/record.py`、`promo/phone_record.py`，剪辑 `promo/edit.py`；删除只适用于旧界面的 `capture.py`、`fake_run_worker.py`、`render.py`、`timeline.py`、`audio.py`。对发行包没有影响。
- 首页（README）和网站改为介绍 1.3.6（Rust 重写、体积、手机正式版、签名的任务规则、从 1.3.5 升级）；介绍视频、竖屏视频、电脑教程重新录制，新增手机教程；两个教程都包括“识别课程”。截图换成 1.3.6 界面。两个介绍视频改成一屏一句话的产品片风格（“网课，交给它。”，结尾“持续迭代与改进”），画面里不出现版本号，也不和旧版本对比（安装程序画面里的版本号遮掉，欢迎页剪掉）。预览窗里的示例网课（`promo/lecture.py`）重做：排版公式、按物理公式计算的电场线、讲师笔迹批注、激光笔、翻页，2 倍超采样；角落保留“示例课程”。

### 兼容性
- 安装位置、注册表项、`%APPDATA%\ChaoxingDesktop`、`config.ini`（含 `enc:v1:` 加密值）、QSettings 位置、发行文件名都与 1.3.5 相同。
- 1.3.5 的应用内更新会直接下载并运行 1.3.6 安装程序，原地升级（删除旧的 `_internal`），账号、设置、界面偏好保留。
- 手机：同一签名、`versionCode` 10306，可覆盖安装；首次启动删除旧的 Python 资源目录。

## 更早的版本

1.3.5 及以前见 [GitHub Releases](https://github.com/Kerxs/XueXiTong-Plus/releases)。
