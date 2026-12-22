# Lumi 课光 鸿蒙版

一个应用同时用于鸿蒙手机、平板和电脑（HarmonyOS 5.0 / API 12 起）。界面是 ArkUI（`entry/src/main/ets`），任务核心是 `rust/crates/xxt-ffi`，经 `entry/src/main/cpp/napi_init.cpp` 调用。

> 目前是测试版，还没有在真机上验证过。

## 安装（自己签名）

鸿蒙只安装签过名的应用，发布的 `.hap` 没有签名，需要用自己的华为账号签一次：

1. 安装 [DevEco Studio](https://developer.huawei.com/consumer/cn/deveco-studio/) 并登录华为账号（需要完成实名认证）。
2. 在手机或电脑的“设置 → 关于”里连点软件版本，打开开发者模式，再到开发者选项里打开 USB 调试，用数据线连接。
3. 下载本仓库源码，运行 `pwsh ./build_harmony.ps1 -DevEco <DevEco Studio 的文件夹> -CoreOnly`（要先安装 Rust 和 `requirements-dev.txt`）。
4. 用 DevEco Studio 打开 `harmony` 文件夹，在 File → Project Structure → Signing Configs 勾选 Automatically generate signature。
5. 选中设备，点运行。

自动签名的调试证书有有效期，过期后重复第 4、5 步，设置会保留。DevEco 会把签名信息写进 `build-profile.json5`：**不要提交这处改动。**

## 构建

```powershell
pwsh ./build_harmony.ps1 -DevEco "D:\DevEco Studio"             # dist/Lumi-HarmonyOS-<版本>-unsigned.hap
pwsh ./build_harmony.ps1 -DevEco "D:\DevEco Studio" -Emulator   # 电脑上的 x86 模拟器用
```

`-CoreOnly` 只编译核心并放好资源，之后在 DevEco Studio 里构建。核心的 Rust 代码改了要重新运行。

## 结构

- `core/`：`Core` 调用任务核心；`Run` 每秒读一次运行状态；`Settings` 读写设置；`Background` 是长时任务和通知；`DataKey` 用系统密钥库保护数据密钥；`Preview` 播放静音预览。
- `ui/`：页面。设置项由核心的 `form` 给出，界面不写死；窗口宽度 840 vp 起用左右两栏。
- 状态、表单规则和暂停计时都在 `xxt-ffi`（`view.rs`、`form.rs`），与 iOS 版共用并有测试。界面里不要再写一遍。

## 后台运行

开始运行时申请长时任务：手机和平板是 `dataTransfer`（每 15 秒更新进度，10 分钟不更新会被系统取消），电脑是 `taskKeeping`。系统不允许或中途取消时，切到后台就暂停，回到前台自动继续，暂停的时间不算观看时长。不用播放静音音频等办法绕过系统限制。

任务在应用自己的进程里运行：关闭应用任务就结束，也没有电脑版“卡住 20 分钟自动重启”的功能。没有屏幕读题。
