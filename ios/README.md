# Lumi 课光 iOS 版

iPhone 和 iPad（iOS / iPadOS 17 起）。界面是 SwiftUI（`Lumi/`），任务核心是 `rust/crates/xxt-ffi` 编成的静态库。

> 目前是测试版，还没有在真机上验证过。

## 安装（自己签名）

发布的 `.ipa` 没有签名，用自己的 Apple ID 签一次才能装：

1. 在电脑上安装一个签名工具，例如 [AltStore](https://altstore.io/) 或 [Sideloadly](https://sideloadly.io/)，用数据线连接手机。
2. 选择下载的 `Lumi-iOS-<版本>-unsigned.ipa`，用自己的 Apple ID 签名安装。
3. 在手机的“设置 → 隐私与安全性”里打开“开发者模式”（会重启），再到“设置 → 通用 → VPN 与设备管理”里信任自己的 Apple ID。

免费 Apple ID 的签名通常 7 天后失效，要用同一个 Apple ID 重新签一次；直接覆盖安装，设置会保留。换了 Apple ID，保存的账号会读不出来，需要重新填写。签名工具由第三方提供，建议使用专门的 Apple ID。

## 后台运行

任务只有在应用留在屏幕上时才可靠，运行时屏幕保持常亮。切到后台：

- iOS 26 起，开始运行时会申请系统的“持续处理任务”，允许时可以在后台继续，系统随时可能结束它，锁屏后也可能停下。
- 其他情况任务暂停，回到应用后自动继续。暂停的时间不算观看时长。

不用播放静音音频等办法绕过系统限制。没有屏幕读题（系统不允许读取其他应用），也没有“卡住 20 分钟自动重启”的功能。

## 构建

需要装有 Xcode 26 和 Rust 的 Mac：

```sh
sh build_ios.sh path/to/common_old.onnx           # dist/Lumi-iOS-<版本>-unsigned.ipa
sh build_ios.sh path/to/common_old.onnx --core    # 只编译核心，之后用 Xcode 打开 ios/Lumi.xcodeproj
sh build_ios.sh path/to/common_old.onnx --test    # 模拟器里的界面测试（对着本机的模拟服务器）
```

工程用 Xcode 16 的文件夹引用：`Lumi/` 里新增的文件自动加入，不用改工程文件。版本号写在工程的 `LUMI_VERSION` 和 `MARKETING_VERSION`。

状态、表单规则和暂停计时都在 `xxt-ffi`（`view.rs`、`form.rs`），与鸿蒙版共用并有测试。界面里不要再写一遍。
