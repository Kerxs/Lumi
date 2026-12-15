# 更新记录

每次修改都在“未发布”下记一条（改了什么、为什么、有没有兼容影响）；发版时把它们移到新版本号下面。面向用户的发布说明另写（不重要的更新只写“解决了一些已知问题。”）。

## 未发布

- 新增（答题，1.1.0）：多 AI 审题（设置 → 答题 → 更多 AI 选项，`tiku.ai_review`，默认关）。用户反馈答题正确率低（Kerxs/Lumi#3）。打开后每道选择 / 判断 / 填空题由两个 AI 服务商（首选和第一个能用的备用）分别作答，答案一致（选择题按选中的选项字母、判断题按对错、填空按去掉空格和标点的文字比较）才采用；不一致时请下一个备用服务商裁决、取多数；没有多数或没有第三个服务商时这题算没查到，最低覆盖率就会挡住提交，不会靠猜交上去。简答题没法比较，只问一个。日志写明每道有分歧的题和裁决结果，统计 `ai.review_agree` / `ai.review_judged` / `ai.review_split`。答案对到选项的逻辑抽成 `matching::choice_letters`，`fill_answers` 和审题共用。AI 费用约为 2～3 倍；只有一个服务商时提示去加备用服务商。测试：`review_two_answer_a_third_decides`、`review_with_two_services_leaves_disputes_open`、`review_off_asks_once`、`vote_keys`。兼容：新设置项，旧配置没有时为关。

- 修复（统计，热更新 Version 1.0.2-Hotfix 0.0.1）：1.0.0 起任务进程的统计一条都没进后台（运行次数、视频、章节、答题全是 0，只有界面的启动 / 退出 / 内存）。原因是 `run.rs` 结束时以 kind `"worker"` 保存报告，统计后台只收 `run` / `app` / `crash`，整条以 400 拒收；被拒的报告又一直留在队列最前面，后面的报告也发不出去。本机“匿名统计”里的运行次数也一直是 0。现在以 `"run"` 保存；后台明确拒收（400 / 413）的报告直接丢弃，不再挡住后面的；队列里旧版本留下的 `"worker"` 报告改成 `"run"`（补上 `runs: 1`）发出，已积压的统计不会丢。测试：`a_run_reports_as_kind_run_and_the_queue_empties`（`xxt-worker/tests/telemetry.rs`，修复前失败）、`refused_reports_do_not_block_the_queue`。兼容：服务器不用改。
- 修复（答题，热更新 Version 1.0.2-Hotfix 0.0.2，Kerxs/Lumi#3）：作业不再随机作答后提交。作业以前没有覆盖率门槛，查不到答案的题随机选、整份照样提交，正确率低。现在和章节检测一样：查到答案的题达到“最低题库覆盖率”（`tiku.cover_rate`）才提交；不够时只保存查到的答案（其余留空）、不提交，并提醒用户自己补完；一题都没查到就不动这份作业（保留用户自己存的草稿）。只保存时（含关了“作业自动提交”）查不到的题也留空。判断题的答案既不像“对”也不像“错”时不再抛硬币，算没查到（`judgement_select` 返回 `Option<bool>`）。没有可用的答题来源时，开始运行就在日志里提示去设置。测试：`homework_below_cover_rate_saves_only_found_answers`、`homework_with_no_answer_found_is_left_alone`（`scenario_homework_live.rs`，修复前失败）、`judgement_answer_that_says_neither_is_none`。兼容：设置项不变。

## 1.0.2（2026-12-14）

- 新增（热更新）：任务核心可以热更新，不用重装：电脑和 Linux 换任务程序（`chaoxing-worker`），手机换 `libxxtplus.so`；只给完全相同的应用版本，签名、哈希、撤回、失败 3 次退回自带核心，规则同规则包（`xxt-core/src/hotpatch.rs`、`HotLoader.kt`）。第一次用到时弹公告“热更新 / Version 1.0.2-Hotfix 0.0.1 / 更新内容”，关于页和运行日志显示同样的版本；没有热更新时只显示 `Version 1.0.2`、不弹公告。设置开关“自动更新任务规则”改名“自动热更新”（还是 `common.hot_update`，默认开）。发布工具 `.github/workflows/hotfix.yml` + `packaging/hotfix.py`。测试：`hotpatch` 模块测试、`xxt-worker/tests/hotfix.rs`、`packaging/test_hotfix.py`。兼容：旧版本不受影响，规则包渠道照旧；新的清单 `patch-manifest.json` 只有 1.0.2 起认识。

- 修复（Android，Kerxs/Lumi#1）：开始运行时，课程选择框上面还多弹出一个“需要确认：请输入想要学习的课程列表…”框，点“继续”（或等它 60 秒自动继续）会把“y”当成课程编号发回去，跳过选课。原因是手机桥接（`bridge.rs` 的 `Answers`）把每个提问都当成是/否问题发给界面。现在课程提问只由课程选择框回答；Kotlin 端也忽略这条提问作为保险。测试：`the_course_question_is_not_a_yes_no_prompt`，`run_mock` 要求整次运行没有 prompt 事件（修复前失败）。
- 修复（全部平台）：账号里一门可学的课程都没有时，以前弹出空的课程选择框，然后 0 个任务就算“已完成”，什么也不说。现在运行停止并说明原因（“账号里没有找到课程”，或“N 门课程未开放或已结课”）；“识别课程”也显示同样的说明。日志记录读到几门课程、跳过几门未开放或已结课的课程（`decode::count_closed_courses`）。测试：`closed_courses_are_counted`、`no_open_course_stops_the_run_with_the_reason`。

- 统计后台（只改服务器）：Lumi 和改名前的旧版混在一起统计，Lumi 的数字被旧版的上百个安装盖住了。现在每条上报按 User-Agent（`Lumi` / `XueXiTong-Plus`）记到 `product` 列，后台顶部可以选看哪一个，默认 Lumi；接口和 CSV 带 `product=lumi|xxtplus` 参数。已有数据由 `migrations/0001_product.sql` 按版本号归类，自建服务器启动时自动执行。应用不用改，也不用发版。测试：`Lumi and the old app are counted apart, by User-Agent`、`without a User-Agent the version decides the product`、`a database from before the product column is migrated once, without losing anything`。
- 修复（任务，参考上游 #657）：有的课程的作业卡片没有 `job` 字段（作业 ID 只在 `property._jobid`），解析时被丢掉；章节列表又只看“已完成”就跳过章节，于是作业一直没交、章节却显示完成。现在这类卡片按作业处理（`decode.rs`），显示已完成的章节也会读一遍任务点，只补做还没通过的作业；已完成章节里剩下的视频、讨论等是选做的，不看也不提醒（`scheduler.rs`，测试 `homework_cards_without_job_are_kept`、`homework_left_in_a_finished_chapter_is_done`）。代价：每个已完成的章节多一次读取任务点的请求。 后续修正（Kerxs/Lumi#1 的日志）：已完成章节里没有 `job` 字段的作业卡片看不出交没交，按上面的做法每个已完成章节都要打开一次检测页，一个账号 527 个章节里 398 个早已批阅、180 次请求被超星返回 403、12 个早已完成的检测被提醒“需要手动完成”，还多花约 9 分钟。现在已完成的章节只补做计入完成度（带 `job`）且还没通过的作业；没有 `job` 的作业卡片只在未完成的章节里做（`decode.rs` 标记 `_no_job`，测试 `homework_without_job_in_a_finished_chapter_is_left_alone`，修复前失败）。
- 修复（任务，参考上游 #642）：设置里选的课程一门都不在当前账号里时（比如填了课程名、课程已结课），以前会改成学全部课程；现在停止运行并说明（退出码 2），部分不在时跳过那几门、照常学其余的。没选课程（包括模板里的占位符 `xxx`）仍是学全部（`run.rs` 的 `filter_courses`，测试 `filter_keeps_classes_and_never_widens_to_all`、`chosen_courses_missing_from_the_account_stop_the_run`）。
- 修复（AI 答题，参考上游 #643）：推理模型把回复正文留空、答案只放在 `reasoning_content` 时，每次都判成“读不懂”，换服务商或逐题重问。现在正文为空就从推理内容里读答案（`aichat.rs` 的 `Completion::answer_text`，逐题、批量和识图转文字都用它；测试 `answers_only_in_reasoning_content_are_read`）。

## 1.0.1（2026-12-11）

- 依赖（维护）：`owned_ttf_parser` 0.25.1 已被撤回（cargo deny 报错），升到 0.25.3；它与 Linux 窗口库用的 `ab_glyph` 0.2.32 不兼容（编译错误 E0616），`ab_glyph` 同时升到 0.2.33。
- 测试（维护）：`version_is_the_workspaces_and_the_phones` 按旧公式算安卓 versionCode（少了 100000），1.0.0 只因 gradle 注释里恰好有“versionCode = 10000”才通过；改为真实公式并要求整行一致。
- 修复（Windows）：开着会拦截 HTTPS 的程序（Watt Toolkit 等 GitHub 加速、杀毒软件的 HTTPS 扫描、公司代理）时，检查更新以及访问超星、AI 服务都报“invalid peer certificate: UnknownIssuer”。原因是应用只信任内置的 Mozilla 根证书，而这类程序把自己的根证书装在 Windows 系统里（浏览器信任它）。现在 Windows 上同时信任系统“受信任的根证书颁发机构”里的证书（`http::default_roots`，只增加、不减少；手机和 Linux 不变）。新依赖 `webpki-root-certs`（Mozilla 根证书的证书形式，CDLA-Permissive-2.0）。测试：`extra_roots_trust_an_intercepting_proxy`（本机 HTTPS 服务用测试 CA 的证书：只用内置列表时 UnknownIssuer，加上该根后 200）、`windows_roots_are_added_by_default`；在开着 Watt Toolkit 的电脑上实测 GitHub 接口从 UnknownIssuer 变为 200。

## 1.0.0

第一个版本。

- 电脑版（Windows 10 / 11，Slint 界面；Linux x86_64 见下）和手机版（Android 7.0+，Compose 界面）共用 Rust 任务核心 `xxt-core`：视频、章节检测、课件、直播和作业自动完成，需要手动的单独提醒；题库和 AI 答题（可加备用服务商，题目图片可识别）；验证码由 `xxt-onnx` 识别。
- 发行文件：`Lumi-Setup-1.0.0.exe`（12.1 MB）、`Lumi-Linux-x86_64-1.0.0.tar.xz`（12.8 MB）、`Lumi-Android-1.0.0.apk`（14.2 MB）。
- 兼容：安装程序能识别旧安装并迁移（`xxt_winsetup::legacy`：安装文件夹、快捷方式、“应用和功能”条目），第一次启动搬走旧的数据文件夹（`paths::LEGACY_WINDOWS_DATA_NAME`）、复制旧的界面设置（`prefs::migrate_legacy`）；已保存的加密账号照常能解开（DPAPI 附加熵不变）。手机 `versionCode` = 100000 + 主×10000 + 次×100 + 修订，比旧安装的都大，可以覆盖安装。旧安装经旧仓库的 v1.3.8（内容是本版本）更新上来。
- 规则包渠道在本仓库的 Release `hotfix-channel`；新渠道第一次发布时接着旧渠道的 seq 编号（应用记住了 seq，不能变小）。

发布前的改动：

- Linux 版（x86_64）：`Lumi-Linux-x86_64-<版本>.tar.xz`，`sh install.sh` 按当前用户装到 `~/.local`（菜单项、`lumi` 命令），可在应用内更新（下载校验后交给新包的 `install.sh --update`）。数据在 `~/.local/share/Lumi`，界面偏好在 `~/.config/Lumi/prefs.json`；账号加密格式与安卓相同（`enc:v1:`，AES-CTR + HMAC），密钥在系统密钥环里，没有密钥环时在 `data.key`（600），Linux 上不再明文保存（`xxt-core/src/syskey.rs`）。托盘用 StatusNotifierItem，通知和防睡眠走 D-Bus，再次启动唤出已运行的窗口（Unix 套接字）。视频预览在单独的小程序 `lumi-preview`（WebKitGTK）里，嵌进主窗口的 X11 窗口；有 XWayland 时窗口走 X11，系统没有 WebKitGTK 时只是不显示画面。没有屏幕的电脑用 `lumi --cli`（`xxt-worker/src/cli.rs`：init / set / show / courses / run [--yes]），与窗口版共用设置。CI 加了 Linux 任务（clippy、测试、打包、Xvfb 截图、密钥环、命令行对着模拟服务器跑完一门课）。界面图标在 Linux 上用内置的 `lumi-icons.ttf`（Fluent UI System Icons 里同样的图标，MIT），Windows 仍用系统的 Segoe Fluent Icons。Windows 和安卓的行为不变。
- 仓库整理：只保留当前的应用（`rust/`、`android/`）和它用到的东西。删掉了不再使用的旧实现和它的测试、旧版文档，CI 只跑 Rust、安卓和规则包工具。规则包工具改为独立的 `packaging/rules.py`（只用标准库，自带 Ed25519 签名，测试 `packaging/test_rules.py`）；`xxt-core/resource/schema.json`、`providers.json` 现在直接编辑。开发用的 Python 依赖只剩 `requirements-dev.txt`（验证码模型、图标、宣传素材）。应用本身不变。
- 统计后台：服务器只接受“文件:函数:行号”格式的崩溃位置，而应用上报的是 `src/scheduler.rs:120`（文件:行号），带崩溃信息的整条上报都被拒收。`worker.js` 的 `FRAME` 改为两种都接受（测试 `panic locations without a function name are accepted`）。要重新部署服务器才生效。
- 发行：不再提供 Windows 免安装 zip，Windows 只发安装程序（`xxt-pack` 不再打 zip，`xxt-setup` 去掉 zip 依赖；网站和 README 去掉下载项）。应用内更新本来就只选安装程序，不受影响。发行目录的 README.txt 改由 `packaging/README.txt` 提供（之前复制的文件在仓库整理时删掉了，打包会失败）。
- 文字：网站、README 和仓库简介的介绍语改为“自动化客户端”。
- CI：安卓任务直接用运行器自带的 SDK 装 NDK（`android-actions/setup-android` 在运行器上接受预览版许可时失败）。
