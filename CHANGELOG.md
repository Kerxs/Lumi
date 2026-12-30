# 更新记录

每次修改都在“未发布”下记一条（改了什么、为什么、有没有兼容影响）；发版时把它们移到新版本号下面。面向用户的发布说明另写（不重要的更新只写“解决了一些已知问题。”）。

## 未发布

- 改进（屏幕读题，1.2.0，速度）：原来题号、分值、题干、选项不写在一起的页面（手机版样式的考试页就是）一道题都认不出来，每题都要先白等 3 秒，再让 AI 看截图，一题 15～35 秒。现在直接从页面文字里认，读一页约 0.1 秒：题号和类型可以单独成行，选项可以是普通文字块，没有题号和类型的按选项往上找题干（`screenread.rs` 的 `split`、`by_options`）。还认不出来时，让 AI 只说哪段文字是题干、哪段是选项（`SORT_PROMPT`，不用看图）；页面完全不给文字时，Windows 用系统自带的离线文字识别（`Windows.Media.Ocr`，约 0.2 秒，不联网），最后才让 AI 看截图。AI 看截图时也关掉深度思考，图缩小到 1600 像素以内。读题时不等“请求间隔”和“答题延迟”，最多同时问 4 组，多 AI 审题的两个服务商同时作答；查到一题就填一题（`Tiku::for_screen`、`each_answer`）。
- 修复（屏幕读题，1.2.0，自动化）：不是按钮的“下一题”（普通文字块、没有地址的链接）点不了；点了以后整页重新加载的，会在加载的空档误以为没有题了而停下；网页编辑器（框架里的可编辑页面）被当成“值是网址的输入框”，写入假装成功；可编辑区域不算输入框。现在都能点、能填：编辑器用键盘输入，只在光标确实在那个框里时才输入。页面不说明选了哪个时，比较点击前后选项的颜色来确认（`Screen::tint`），点了没变化再像手一样点一次，仍没变化就说没填上。按截图位置读的页面也会填空和翻页。
- 改进（屏幕读题，1.2.0，交卷更谨慎）：一题一页的考试，只有从第 1 题读到最后一题才自动交卷；“下一题”还在、确认不了是不是最后一题，或者有的空没查到答案，都只填不交并说明原因。题干相同、选项不同的题（“下列说法正确的是”）不再被当成同一题，缓存的答案不在选项里时重新查。
- 改进（屏幕读题，1.2.0，界面）：悬浮窗重做，和主界面用同一套外观：光环显示进度，每题一张卡片，查到、填上、没查到、没填上随时更新，可以收起成小条、拖到别处，读到一半可以按“停止”。电脑打开时靠屏幕右边，截图和点击时不会挡住题目；“屏幕读题”页的结果同样显示。手机的“读题”按钮外圈显示进度，拖动后自动靠边；悬浮窗用和应用相同的组件（`ScreenPanel.kt`）。
- 改进（屏幕读题，1.2.0，手机）：读取时不再每次都截整屏转成 PNG，一页只截一次来判断是否防截屏（Android 14 起只截题目窗口）；网页里要滚动才看得到的题也一次读到。JNI 新增 `place`、`tint`、`stopped`（随 1.2.0）。
- 修复（依赖，Linux）：`zbus` 更新到 5.19.2 / 6.10.0（RUSTSEC-2026-0724：一条带未知字段的 D-Bus 消息能让程序收不到之后的消息，托盘、通知和屏幕读题都靠它）；`field-offset` 0.3.7 被作者撤回，换成 0.3.8。
- 测试（屏幕读题）：新的虚构考试页 `tests/fixtures/screen/blocks.html`（普通文字块、一题一页、整页加载、可编辑区域、框架里的编辑器），`screen_e2e.py --blocks`（Linux CI 也跑）和 `--picture`（Windows，只能看截图），手机 `ScreenReadTest.plainBlocksAreFilledPageByPage`。gui.log 记下窗口是哪个程序、页面里有几个元素（不记内容），方便查认不出来的页面。
- 新增（外观，1.2.0，全部平台）：默认深色（以前选过的保持不变），深色背景可选深灰或纯黑；主题颜色可换，默认仍是黑白，另有 7 种颜色和自选颜色（彩虹条或 `#RRGGBB`）。一个颜色在深色和浅色下各用哪几个深浅，由核心的 `xxt-core/src/palette.rs` 统一计算并保证文字看得清，各平台只取结果。设置页改成分组卡片：标题在卡片外，选项一行一个、带小图。只换样式，功能和操作步骤不变。
- 新增（升级引导，1.2.0，电脑和安卓）：升级后第一次打开时，除了屏幕读题，再介绍这一版的全部变化（“1.2.0 新功能”），并在下一步直接选明暗、深色背景、主题颜色和液态玻璃，点了马上生效。引导编号 8；从 1.0.0 升上来的先看 1.1.0 的内容。电脑版步骤名放不下时只写当前一步。
- 改进（窗口大小，1.2.0，电脑）：第一次打开的窗口不再占屏幕的八成。宽取屏幕的 64%、高取 70%，在 960×640 到 1280×820 之间，任何时候不超过屏幕的九成（`adaptive.rs`）。以前自动打开的八成大小会被当成用户选的存下来，现在认出来并换成新的大小；自己拖过的大小不变。窗口变小时先收间距、行高和留白（`Theme.fit`），字号不变，首页的日志在新的大小下也看得到。
- 新增（外观，1.2.0，全部平台）：液态玻璃，关闭（默认）/ 标准 / 极致。底栏、标题栏、弹窗和按钮变成玻璃：下面经过的内容在中间化成柔光，玻璃上的字始终看得清；到边缘变清楚，弯折并散出彩色。不画亮边，下面是纯色时看不出边框；页面背景和卡片不参与，阴影只在玻璃外面。没有自己颜色的按钮是半透明的，透出下面的玻璃或卡片。系统自带时用系统的（iOS 26、macOS 26、支持沉浸材质的鸿蒙 26），否则用应用内置的：安卓用开源库 Backdrop，电脑版在绘制库里加了同样的透镜（`rust/patches`），iOS 26 以下和鸿蒙由核心按下面的画面算出来（`xxt-core/src/glasspane.rs`）。做不到的情况写在设置页里：安卓 12 只有模糊、更低保持实色；电脑没有显卡加速时关闭；macOS 上系统玻璃只用在最上面的一块（标题栏或弹窗），按钮用内置的；iOS 26 起底栏由系统显示，关闭时也是玻璃。浅色下弹窗后面的遮罩改淡，手机状态栏的时间和电量不再变成看不清的白色。
- 改进（动画，1.2.0，全部平台）：时长（140 / 240 / 380 毫秒）、曲线、页面切换、卡片出现和按钮按下的幅度在各平台统一；鸿蒙和 iOS 补上启动动画。启动动画的图标和每个字落到左上角时与真正的标题对齐（电脑版的字以前会偏右 1～3 像素再跳回来，改为按整段文字量位置）。
- 修复（Linux 和 macOS，1.2.0）：设置菜单里“账号”“运行”“章节学习次数”“数据与隐私”没有图标：内置的图标字体漏了这 4 个。补上，并用测试检查界面用到的每个图标都在字体里（`every_icon_is_in_the_built_in_font`）。
- 修复（macOS，1.2.0）：第一次打开时窗口按屏幕大小来（`macsys::work_area`），小屏幕上不再比屏幕还大；窗口的圆角和上次选的最大化在启动时丢失，因为那时窗口还没建好，现在等它建好再设置（`when_there`）。
- 改进（屏幕读题，1.2.0）：填完后确认答案是否显示在页面上，原来约 2 秒内没看到就算“没填上”、不交卷，很慢的电脑上可能来不及；现在最多等约 5 秒，仍没有才算，并在日志里写明是第几题。不会重复填写（晚显示的勾选会被点掉）。
- 修复（macOS 26，1.2.0）：浅色下弹窗的四个圆角外有灰色方角：阴影在窗口上画了一次，又随弹窗上的内容画了一次。现在交给系统玻璃的内容只取圆角以内（`pane_path`，测试 `a_pane_has_nothing_in_its_corners`）。
- 修复（Linux，1.2.0）：第一次打开的窗口也按屏幕大小来，以前总是固定大小。屏幕和缩放比例只有界面库知道，在建窗口之前问它（`adaptive::FitScreen`），X11 和 Wayland 都行；CI 的冒烟测试核对大小。
- 修复（macOS，1.2.0）：小号字里的“4”缺下面一横。应是绘制库把笔画对齐到像素时把冬青黑体的“4”变了形；macOS 上改为不对齐，与系统自己的显示一致（`rust/patches/femtovg`）。
- 改进（macOS，1.2.0）：关闭窗口和提醒的说明不再写“系统托盘”“任务栏”，改为“菜单栏”“程序坞”。
- 修复（宣传素材，不影响应用）：窗口的宽或高是奇数时录像失败（编码器只接受偶数），GitHub 的 Mac 上录不出画面；现在裁掉多出的一行或一列。
- 修复（电脑界面，1.2.0）：滚动条换成自己画的一套（`ui/scroll.slint`），去掉不起作用的箭头。
- 改进（文字，1.2.0）：手机版不再出现电脑版才有的说明（快捷键、本机运行等，`bridge.rs` 有测试），权限页说明软件不会开机自启动。
- 统计后台（只改服务器，2026-12-25 已部署）：接受测试版版本号；章节检测和作业失败的原因单独列表（1.1.1 的热更新起上报）；崩溃列表写明系统和进程。
- 依赖（1.2.0）：安卓构建工具升到 AGP 9.5.3 / Kotlin 2.5.0 / Gradle 9.9.4，用 Android 37.1 的 SDK 编译（`targetSdk` 不变，行为不变）；CI 用的组件升到当前大版本。
- 发布工具：`xxt-release release notes` 生成发布页的下载表。

热更新 Version 1.1.1-Hotfix 0.0.1（只有任务核心，界面和设置不变）：

- 修复（答题）：填空题的答案交上去是空的。超星的网页按空逐个提交（`answerEditor<题号><第几空>` 加 `tiankongsize<题号>`），我们只填了 `answer<题号>`，超星回“成功”但存成空白，章节检测达不到及格线、反复重做（上游 #615，有网页端抓包对照）。章节检测和作业现在共用 `decode::answer_fields`；页面写明空数的按页面的格式提交，没写明的两种字段都带上。多个空的答案以最强的那种分隔符为准（换行、分号、竖线、两个以上空格、逗号、#），较弱的算作答案里的字（“1,000；2,000”），不够分时再一起用；英文词组不按单个空格拆（`matching::split_blanks`）。
- 修复（答题）：单选题的正确答案里有顿号（“点面结合、标本兼治”）被当成多个答案丢掉、改为随机选（上游 #631）；选项是数字 0 / 1 或“对 / 错”时答案被丢掉（`matching::is_an_option`）。选项之间只差标点、数字或字母时选错：和某个选项的文字完全相同就选它，比较的是原样的答案（以前先去掉标点和开头的字母，“1”会选中“10”、“3.6”和“36”分不开、“MB”会选中“KB”）；答案是选项整行（“A B型”）时按那一行选；文字和字母指向不同选项、或没有完全相同的选项时规则不变。多选题先找一种能把答案正好拆成几个选项的分隔符（`matching::exact_options`）。
- 修复（答题）：言溪题库一次断线、限流或服务器出错就丢掉这道题，返回空答案时会把“None”交上去（上游 #635）。现在重试 3 次，空答案算没查到；一次失败就等了 8 秒以上的不重试，连续 3 题没有回应后每题只问一次，题库停机时不会拖慢整份检测；多个 TOKEN 时用完一个只换到下一个，不会跳过；旧版本存进答案缓存的“None”不再使用。
- 修复（章节检测）：超星要求输入图片验证码时，把验证码页面当成题目页每秒读取一次。现在认出这个页面，放慢重试（3 秒起，规则值 `work.refused_wait`），同一章的视频照常进行；一直这样就提醒用户到超星打开一次，补漏时交上了会收回提醒（`manual::resolve_task`，每条提醒按自己的任务点收回，同一门课里同名的其他检测不受影响）。打开题目被拒绝（403 / 429 / 5xx）时等待时间也逐次加长。
- 修复（章节检测）：提交检测时超星每次返回的错误不一样（一次 403、一次 500），重新登录后仍然失败，就停掉整个运行。现在只要失败的全是章节检测、原因也都知道，就把这几个检测交给用户，其他章节继续（`JobProcessor::test_failures`）。
- 修复（章节检测）：已截止或没有作答次数时不再反复提交：再读一次页面，已经批阅的算完成，否则提醒用户（`matching::refusal_kind`；登录过期、过于频繁等可能好转的照旧重试）。
- 修复（视频）：电脑合盖睡眠、手机冻结应用的那段时间被算成观看时长，进度跳过一大段、结尾常不被确认。视频循环里超过 45 秒的一步不再计入（`pause::watched`）。
- 统计：章节检测和作业失败时多记一个固定的原因分类（如已截止、返回 403、要求验证码），只有次数，不含超星返回的原文。
- 测试：`yanxi_tries_again_and_null_is_no_answer`、`yanxi_that_is_down_is_asked_once`、`an_answer_that_is_an_option_is_kept`、`an_option_that_is_exactly_the_answer_wins`、`every_option_is_found_by_its_own_text`、`blanks_get_their_own_answer`、`blanks_are_sent_the_way_the_page_sends_them`、`refusals_have_fixed_names`、`the_captcha_page_is_recognized`、`suspended_time_is_not_watching_time`、`same_work_failure_rules`、`a_task_done_after_all_takes_back_its_own_reminder_only` 和 `scenario_work.rs` 里对着模拟服务器的场景。发布前用同一组场景和 1.1.1 逐项对照过（选项匹配、作业填空、整门课运行）。兼容：设置、配置文件和数据不变。

- 改进（图标，1.2.0）：新图标“日冕光环”，换到全部平台（exe、托盘、手机桌面和通知、iOS、鸿蒙、安装和卸载界面）。图形由 `assets/render_icon.py` 算出，另有两个无脚本的动画 SVG（`assets/make_icon_svg.py`）。启动动画（电脑 `splash.slint`、手机 `Splash.kt`）和热更新的进度图标改成同一套图形：光环先画一圈，合拢后四芒星才亮起。开关和时机不变。
- 改进（体积，1.2.0，功能不变）：Windows 安装程序 12.8 → 11.5 MiB。安装界面并入主程序（`xxt-desktop/src/setup.rs`，`--setup`），安装包里只剩一份程序，启动器先单独解出 `Lumi.exe` 再运行；命令行参数、退出码、文件名和安装位置不变。字形表每个字形只存 md5 的前 6 字节（591 → 207 KB，对样本逐个比对仍一致）。Slint 去掉用不到的 SVG 解码器（`rust/patches/`）。安卓和鸿蒙的原生库合并相同函数；鸿蒙包内的原生库压缩存放（安装时由系统解开）。
- 修复（手机通知，1.2.0）：任务通知收起时只有一行，章节名和文件名一长就看不全，百分比也被截掉。现在百分比单独显示，展开后显示完整的课程、章节和文件名；换章节时不再留着上一个文件的名字和进度（`RunNotice.kt`，测试 `RunNoticeTest`）。
- 修复（手机，1.2.0）：应用里固定深色（或浅色）主题而系统是另一种时，状态栏的时间、电量和导航栏图标与背景同色，几乎看不见；现在跟随应用自己的主题（`Theme.kt`，测试 `SystemBarsTest`）。
- 新增（宣传，不影响应用）：电脑和手机的介绍视频、教程按新图标重录重剪，加一个全平台视频；`.github/workflows/promo.yml` 在 GitHub 的机器上录 Linux、macOS 窗口和 iPhone 模拟器的画面（`promo` 特性，产物只有视频）。网站和 README 同步更新。
- 修复（CI）：Linux 屏幕读题测试在浏览器第一次启动较慢时没等页面打开就按快捷键，偶尔失败；现在先等页面被打开（`packaging/screen_e2e.py`）。

- 新增（平台，1.2.0，测试版）：macOS、iOS、鸿蒙手机 / 平板 / 电脑版。任务逻辑仍只在 `xxt-core`，现有三端的行为不变。都还没有在真机上验证，只发测试版；都没有屏幕读题。
  - macOS：就是电脑版的 Slint 界面（`macsys.rs`、`unixsock.rs`，菜单栏图标，预览用系统 WebView），Apple 芯片和 Intel 合成一个 dmg（`build_macos.sh`），临时签名、不公证；热更新平台名 `macos-aarch64` / `macos-x86_64`。
    - 修正字体：macOS 15 起苹方（PingFang）的字形格式界面库读不了，中文退回到别的字体，粗体没了、同一行粗细不一；改用每个 macOS 都带的 Hiragino Sans GB（测试 `the_font_of_the_interface_comes_with_macos`）。从全平台视频的 macOS 录像里发现。
  - iOS（`ios/`，SwiftUI，iOS 17+）和鸿蒙（`harmony/`，ArkUI，API 12+，宽窗口两栏）：核心经新的 `rust/crates/xxt-ffi`（C 接口）调用。表单显示规则（`form.rs`）、运行状态和暂停计时（`view.rs`）放在这里两端共用，界面只负责显示。没有独立任务进程，停止改为请求任务在下一个安全点结束；热更新只用规则值，不下载程序。
  - 后台：鸿蒙申请长时任务；iOS 26 起申请 `BGContinuedProcessingTask`。拿不到或被系统结束时先暂停任务（`view::suspend`），回到前台自动继续；视频循环里超过 45 秒的一步在这两个系统上不算观看时长（`pause::watched`），不会把挂起的时间算进去。不用播放静音音频等办法绕过系统限制。
  - 测试：`xxt-ffi` 的单元测试和 `tests/in_process.rs`（同一进程里运行、暂停、停止、再运行）；CI 新任务 `macos`、`ios`（模拟器界面测试，含切后台）、`harmony`。
  - 鸿蒙在 DevEco 的手机和电脑模拟器里实测后修正：任务进度、题目答案和设置项在列表里不刷新，底部 / 侧边图标显示成彩色表情，弹窗遮罩没盖住状态栏；声明的字数一开始显示“0 / 1”（iOS 相同）。`build_harmony.ps1` 能在带中文的文件夹里构建。
- 移除：已失效的视频倍速选项（电脑首页“基本参数”、手机“运行”页的提示、配置模板里的 `speed`）。视频一直按 1 倍速观看，旧配置里的这一项会被忽略。
- 修复（Linux 屏幕读题）：Chrome 等浏览器里的填空题填不进去。这些浏览器在 Linux 上不提供写入文字的无障碍接口，改为把光标放进输入框再用键盘输入（X11 / XWayland），填完仍重新读取核对；焦点不在那个输入框时不输入。
- 修复（核心）：等网络、等暂停的循环收到停止请求时立即结束，不再等到网络恢复或继续。

- 开发工具（1.2.0，不影响应用）：规则包和热更新的签名工具从 Python（`packaging/rules.py`、`hotfix.py`、`ed25519.py`）换成 Rust 的 `rust/crates/xxt-release`（`cargo run -p xxt-release -- rules|hotfix build|revoke|publish`，`rules genkey`），签名与应用共用 `ed25519-dalek`，清单读取、版本号显示、平台程序名直接用 `xxt_core::rules` / `hotpatch`，仓库少一种语言。行为不变：私钥位置、和 `PUBLIC_KEY` 不匹配时拒绝签名、从渠道 / 本机上次 / 旧渠道接着编号、`MAJOR` 改动拒绝热更新、只打印上传命令。新增 `--base <提交>`（本地同名 tag 不是这个版本的提交时，指定和哪个提交比较）和 `--out <文件夹>`（输出到别处预演）。签名内容与 Python 版逐字节相同（用测试私钥对真实的渠道清单、带特殊字符的清单和内置规则对比过；用正式私钥重新签渠道上的 seq 3 清单，签名与已发布的一致）。测试：`xxt-release/tests/tool.rs` 13 项（由原 Python 测试搬来，加上应用自己的 `read_manifest` / `hotpatch::select` 能读回）。CI 去掉 `python -m unittest` 一步。
- 修复（答题，热更新 Version 1.1.0-Hotfix 0.0.1，Kerxs/Lumi#5–#8）：章节检测和作业的题目字体解密失效，日志和预览里题目是乱码（如“知岎”就屨对岄身条件），题库命中不了，只能问 AI，token 用量大。原因：`font.rs` 只按字形名字 `uniXXXX` 找加密字体里的字，字体没有字形名字（post 表 format 3）时映射是空的，一个字都不换，也不记日志（旧的 Python 实现用 fontTools，会从 cmap 补出名字，所以以前正常）。现在按字体的 Unicode cmap 找字（和浏览器、油猴脚本一样），有名字的照旧兜底；映射的键改为字符。每页解密不全时记一行“题目字体解密：加密字体有 N 个字，M 个没能还原”，映射为空时也说明，以后能直接从日志看出来。另外章节检测页返回 403 等非 200 时不再按题目页解析（以前每次重试都多打一行“未找到字体文件”，看起来像解密坏了），“无效响应”那一行带上页面标题。测试：`fonts_without_glyph_names_are_decoded_through_the_cmap`、`characters_the_table_lacks_stay_and_are_counted`（测试字体由 `rust/tools/gen_font_fixture.py` 生成，没有名字的那个在修复前映射为空）、`forbidden_work_page_is_not_parsed_for_questions`（修复前失败）。兼容：设置不变。
- 新增（屏幕读题，1.2.0）：读取屏幕上正在打开的题目页面（随堂练习、课堂活动、考试），用已配置的题库 / AI 作答，按设置自动填写、自动交卷。设置新分组“屏幕读题”（`screen.enabled` 默认关、`screen.auto_fill`、`screen.auto_submit` 默认开、`screen.hotkey` 电脑默认 Ctrl+Alt+Q）；打开时先弹说明（考试中使用的后果由用户自己承担），电脑用确认对话框、手机用字段的 `confirm`。只在用户按快捷键 / 托盘菜单 / 点悬浮按钮时读一次，不在后台读取；页面设置了防截屏（Windows 窗口显示保护、安卓 `FLAG_SECURE`）就提示“这个页面不允许读取”，不做任何针对监考或防作弊机制的规避。
  - 核心 `xxt_core::screenread`：平台给出无障碍树快照（文字、角色、位置、勾选状态）→ 按题号、题型标签、选项字母切题（过 `normalize_chars`）→ 交给现有的 `Tiku::query_all`（题库 / AI / 答题模式 / 多 AI 审题都照旧，不随机作答）→ 只改需要改的选项、填空按空拆开 → 每步重新读取确认已填上 → 分页考试逐页“下一题”，最后一页交卷，再点确认弹窗，看到“交卷成功”一类文字才算交卷。自动交卷的条件：打开了自动填写和自动交卷、没有没填上的题、没有只能按截图位置点的题、查到答案的题达到最低覆盖率（`tiku.cover_rate`）、找到了交卷按钮；不满足时只填不交并说明原因。页面读不到题目文字时把截图交给已配置的 AI 识题（`Ai::look`，复用识图模型设置），按 AI 给的位置点，这种情况不自动交卷。浏览器在第一次被读取时才建无障碍树、点交卷后弹窗要等一会：都会重读几次再下结论。统计（只是次数）`task.screen.read` / `filled` / `failed` / `submitted`。
  - 电脑 Windows：UI Automation 读前台浏览器窗口里的网页（`screenread_win.rs`，新依赖 `windows` 0.62 的 UIA 部分，原本已在依赖树里），点选用 SelectionItem / Toggle / Invoke，填空用 Value，都不行才模拟鼠标键盘；截图用 GDI。全局快捷键 `RegisterHotKey`，托盘菜单“屏幕读题”，结果在置顶小窗 `ui/screenread.slint`。Linux：AT-SPI（D-Bus，`screenread_linux.rs`，网页的静态文字按 U+FFFC 拆开与控件排好顺序），快捷键、截图和兜底点击走 X11（x11rb，原本已在依赖树里，加 xtest）；原生 Wayland 只有托盘菜单。gui.log 记每一步的阶段（不记题目）。
  - 手机：无障碍服务 `ScreenReadService.kt`（用户在系统无障碍设置里打开后才生效；不监听事件，只在点悬浮“读题”按钮时读一次），用无障碍浮层显示按钮和结果面板（不需要悬浮窗权限），点击 / 写入用无障碍动作，兜底用手势；Android 11+ 先截一张图判断是否防截屏，也给 AI 识题用。JNI 新增 `screenRun`（接口变化，随 1.2.0）。权限设置页在打开屏幕读题后多一项“屏幕读题”。手机设置不显示快捷键。
  - 测试：`screenread` 模块 11 个测试（切题、只改需要改的、截图坐标、填满交一次、覆盖率不够不交、关了自动交卷不交、分页、防截屏不读、页面晚建树和弹窗晚出现）；`screen_reading_goes_through_the_phone_screen`（手机桥）；`hotkeys`（快捷键解析）；`packaging/screen_e2e.py` 用虚构考试页 `tests/fixtures/screen/exam.html` 在真浏览器里按快捷键跑完整流程（全部填对并只交一次、分页、覆盖率不够不交），Windows 本机跑，Linux 在 CI（`ci_screen.sh`：Xvfb + AT-SPI + Chrome + xdotool）。兼容：新设置项，旧配置没有时为关。
- 改进（电脑界面，1.2.0）：屏幕读题单独一页。顶部导航改为 课程任务 / 屏幕读题 / 设置（原来的“运行”改名“课程任务”，手机底部同样改名）。“屏幕读题”页有使用步骤、“读题”按钮（Lumi 先缩到任务栏，读它后面的窗口）、屏幕读题的设置（从“设置”的分组里移过来，键不变）和上次读题的结果（与置顶小窗同一份）。“请先打开屏幕读题”的提示会跳到这一页。1.2.0 更新引导页重排：卡片与 1.1.0 的一样大小，三个步骤卡片一样宽、标题和说明分开，快捷键跟随设置。测试：`screen_reading_is_not_in_the_settings_menu`。
- 修复（电脑界面，Kerxs/Lumi#4）：窗口较矮（屏幕分辨率低或系统缩放大，例如 3200×2000 / 300%）时，更新引导的卡片比窗口高，把下面的“下一步 / 跳过”挤出窗口，点不到按钮、无法进入软件。更新引导的卡片原来按内容高度显示、不能滚动；现在放得下时照旧，放不下时卡片变矮、内容滚动，按钮一直留在窗口里。1.1.0 引导里多 AI 审题的三个步骤也改成一样宽。在 1000×600 的窗口里截图确认，并用 `SLINT_SCALE_FACTOR=3` + 1067×600 逻辑像素的窗口逐页截图（首次引导 6 页、更新引导 3 页），按钮都在窗口里。手机的引导页本来就是内容滚动、按钮固定在底部，没有这个问题。
- 修复（Linux，屏幕读题）：重新注册同一个快捷键时（启动时和每次保存设置都会注册），旧的 X11 抓取要等后台线程下次检查（最多 60 ms）才释放，新的抓取就被当成“快捷键已被别的程序占用”，快捷键失效。现在快捷键没变就不重新注册，变了先立即释放旧的再抓新的。CI 的 Linux 屏幕读题测试因此失败过。

## 1.1.0（2026-12-16）

- 新增（答题，1.1.0）：多 AI 审题（设置 → 答题来源，AI 首屏答题模式下面，`tiku.ai_review`，默认关）。用户反馈答题正确率低（Kerxs/Lumi#3）。打开后每道选择 / 判断 / 填空题由两个 AI 服务商（首选和第一个能用的备用）分别作答，答案一致（选择题按选中的选项字母、判断题按对错、填空按去掉空格和标点的文字比较）才采用；不一致时请下一个备用服务商裁决、取多数；没有多数或没有第三个服务商时这题算没查到，最低覆盖率就会挡住提交，不会靠猜交上去。简答题没法比较，只问一个。日志写明每道有分歧的题和裁决结果，统计 `ai.review_agree` / `ai.review_judged` / `ai.review_split`。答案对到选项的逻辑抽成 `matching::choice_letters`，`fill_answers` 和审题共用。AI 费用约为 2～3 倍；只有一个服务商时提示去加备用服务商。测试：`review_two_answer_a_third_decides`、`review_with_two_services_leaves_disputes_open`、`review_off_asks_once`、`vote_keys`。兼容：新设置项，旧配置没有时为关。
- 新增（答题，1.1.0）：AI 答题模式 经济 / 均衡 / 质量（`tiku.ai_mode`，默认均衡）。三档都用同一份完整的答题规则、都不开深度思考，只差在每题想多少：经济每次合问 10 题、只要答案；均衡每 `tiku.ai_batch`（5）题一问、每题先写一句不超过 15 字的依据再答；质量每次 3 题、依据不超过 40 字并按题干复核一遍（系统提示词多一句复核要求，仍是固定文本）。同样 10 道题实测请求 1 / 2 / 4 次、输入约 1023 / 1491 / 2454 字，费用约 1 : 1.5 : 2.2。**默认行为有变化**：均衡（默认）比 1.0.x 多了每题一句依据，回复长一点。回复里的 `Reason` 只读不用；没写依据的回复照常解析。`ai_batch` 只在均衡模式生效。日志写“AI 答题模式：…”，统计 gauge `cfg.ai_mode`（0/1/2）。测试：`ai_modes_batch_size_format_and_prompt`、`reasoned_replies_are_read_and_modes_parse`。兼容：旧配置没有 `ai_mode` 按均衡；不认识的值按均衡。
- 新增（界面，1.1.0）：大版本的更新引导。引导版本两端统一为 6（电脑 5 → 6，手机 3 → 6，手机没用过 4、5），新增两步“更新内容”（Lumi 1.1.0 新功能：三种答题模式、多 AI 审题的三步、其他改进）和“新设置”（点卡片选答题模式，多 AI 审题开关，按已配置的 AI 服务商个数提示能不能审题 / 裁决）；卡片按内容高度居中。只有升级的老用户看到，新装的完整引导没有这两步（答题来源页已有这些设置）；存的版本 1～3 / 4 / 5 分别补看 自动完成+匿名统计 / 匿名统计 / 只有这两步，6 不弹。免责声明版本不变，升级不用重抄。测试：`guide_after_updating_to_1_1_0`（电脑）、`GuideTest`（手机）。界面脚本新增 `field=<id>:<值>`。
- 改进（热更新，1.1.0）：热更新下载完就告诉用户，不再等到下次开始任务（以前公告只在下载后第一次开始任务时弹，下载完关掉应用的用户一直看不到）。下载时左上角图标的四芒星平滑变成环形进度条（`hotpatch::download_progress`，程序文件改为分块读取并报告进度；手机 JNI `hotfixProgress`），下载完环走满、轻跳一下，公告卡片从图标的位置展开到窗口中间（电脑 `HotfixDialog`、手机 `HotfixReveal`），关掉后环变回星。已下好但没看过公告的，下次启动直接从图标展开。弹出即记为已看，开始任务 / 下次启动不再重复。关闭“界面动画”时不变形、直接弹公告。电脑的展开动画在定时器的第一帧才开始（`init` 里改的值没有起点、不会动画）。手机 JNI 新增 `hotfixProgress` / `hotfixReadyNotice`（接口变化，随 1.1.0）。测试：`program_download_reports_progress`、热更新渠道测试里的 `notice_pending` / `download_progress` 断言、`hotfixbadge` 的形状测试；界面脚本 `hotfix-demo`（电脑）和调试包的 `-e hotfixDemo 1`（手机）放一段假的 2 秒下载用来看动画（发行版不认）。
- 修复（登录）：没有网络时开始任务会误报“cookies 已失效”并结束运行（退出码 2，界面不会自动重启）：校验 cookies 的请求连不上时被当成 cookies 无效。现在连不上（网络错误、加密连接错误）时把错误交给开始时的登录重试，先等网络恢复再登录；校验请求不再在内部重试（重试由等网络负责）。回归测试 `chaoxing::tests::no_network_while_checking_the_cookies_is_not_expired_cookies`。由下面的调试工具“断网”发现。
- 新增（开发，只在调试版）：调试工具。电脑设置里的“调试工具”页、手机设置“应用”下的“调试工具”，正式版没有入口，开关也不生效（`xxt_core::debugtools`，`cfg!(debug_assertions)`）。断网（数据文件夹里的 `debug-offline.flag`：所有请求按连接失败处理，`net::online` 为否）；假上课（`debug-fakeclass.flag`：任务进程在自己里面启动模拟超星并把超星的请求都发过去：两门调试课程、十几秒的视频、一章要学完前一章才开放、一份已交作业；登录总是成功，不写 cookies.txt，没有视频预览）；假热更新（图标假装下载再弹公告）；假应用更新（新版本 9.9.9，下载是假的、不安装）；电脑还能用假内容打开各个对话框、重放开屏动画。界面脚本步骤 `debug=<offline:1|fakeclass:0|update|hotfix|dialog=…>`。手机 JNI 加 `debugState` / `debugSet`；手机的任务核心总是 `--release` 构建，只构建调试任务时（`installDebug`、`connectedDebugAndroidTest` 等）Gradle 打开 `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS`，同一次构建里有 Release 任务就报错。
- 改进（反馈问题，1.1.0）：原来只填匿名统计的次数，对排查问题没有帮助。现在先写下遇到的问题，反馈页面自动附上版本（含热更新号）、系统、答题相关设置（答题方式、服务商、模型、答题模式、备用服务商个数、多 AI 审题、题目图片、提交和自动完成的开关），并可选附上最近一次运行日志里的警告和错误（最多 40 行，再脱敏一遍）；不含账号、密码、API Key、代理和推送地址。标题取问题描述的第一行。电脑和手机共用 `xxt_core::feedback`；手机的 JNI `feedback` 改为传设置、描述和是否附日志。界面脚本 `dialog=feedback`、`feedback-issue=<文件>`。
- 修复（电脑界面，1.1.0）：对话框（选择课程、选择服务商、备用服务商、更新、关闭确认等）打开时的淡入放大动画没有播放：`DialogFrame` 在 `init` 里设显示状态，没有起始值可过渡，改为下一帧由定时器设置（与热更新公告同样的做法）。设置里新出现的行（展开“更多 AI 选项”、选“转成文字”后的识图模型等）淡入；“更多 AI 选项”的箭头平滑旋转。关闭“界面动画”时都立即完成。
- 改进（设置，1.1.0）：AI 设置精简。“选择模型”和“模型名称”合成一行“模型”（`model` 类型，可输入也可点列表）；答题模式改成和更新引导一样的三张卡片（经济 / 均衡 / 质量，写着每次问几题、费用点数，点一张即选中；电脑 `ThreeModes` 移到 `widgets.slint` 共用，手机共用 `ModeCards`；质量的费用统一写约 ×2.2）。其他三个以内选项的 choice 画成分段按钮，说明用所选选项自己的 `hint`；“合并提问”不再显示（由答题模式决定，`ai_batch` 照常读取）；本机模型移进“选择服务商”（电脑“本机”页、手机“局域网模型”）；多 AI 审题挪到备用服务商下面；识图模型三项只在题目图片选“转成文字”时出现。自动热更新的说明按 1.1.0 改写（进度环、下好就告诉你、电脑 / 手机生效时机）。已有 `config.ini` 不变。手机设置表单补上 `unlisted` 条件：选了列表里的服务商时不再多显示一个“接口地址”（与电脑一致）。
- 改进（安装，1.1.0）：安装时 Lumi 课光还开着，安装程序先等 5 秒（应用内更新时应用正在自己退出），仍在运行就直接关掉安装目录里的 Lumi（窗口和正在跑的任务）再继续安装，不再要求用户自己关闭；只结束路径确实在安装目录里的进程，别处的副本不动，关不掉才提示（`xxt_winsetup::close_app`，测试 `running_processes_only_count_the_install_folder` 加断言）。
- 新增（发布，1.1.0）：测试版版本号 `1.1.0-Beta1`（界面显示“1.1.0 Beta1”，文件 `Lumi-Setup-1.1.0-Beta1.exe` / `Lumi-1.1.0-Beta1.apk`）。测试版比同号正式版旧、Beta1 比 Beta2 旧（电脑 `updater::is_newer`、手机 `Updater.newer`），所以正式版出来后测试版会提示更新；手机 versionCode = 正式版 − 10 + 序号（1.1.0 Beta1 = 110091）。统计后台只认纯数字版本，测试版的报告版本记为 unknown。测试：`is_newer` 的测试版断言、`VersionTest`、`label` 的显示断言。
- 修复（手机，1.1.0）：开屏图标飞到左上角时落点偏左、下一帧跳回原位。原因：起飞位置取自 `onGloballyPositioned`，而名字滑出时整行是用图层平移移动的，不会再触发这个回调，记下的是滑动结束前的位置。现在保存图标的 `LayoutCoordinates`，起飞那一刻再取位置。模拟器冷启动录屏逐帧看，落地过程中左边缘 47 → 43 px 平滑停住，没有跳动。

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
