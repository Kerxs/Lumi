Lumi 课光
========

自动化客户端（Windows / Android）。主页：https://kerxs.github.io/Lumi

使用
- 第一次启动时按引导填写账号和答题来源（也可以稍后在“设置”里填），然后在运行面板点“开始运行”。
- 课程 ID 留空时，开始后会弹出课程选择窗口。
- 设置改完自动保存。

文件
- 配置、日志：%APPDATA%\Lumi（“设置 → 关于 → 打开配置目录”）。账号、密码、Key 和 cookies 用 Windows 的当前用户加密保存，复制到别的电脑或账户后要重新填写。
- 视频预览需要 Microsoft Edge WebView2 运行时（Windows 11 自带）。
- ocr 文件夹是验证码识别模型，不要删除。

卸载
- Windows“设置 → 应用”里卸载 Lumi 课光，或运行本文件夹里的“卸载Lumi.exe”。

许可
- GPL-3.0（LICENSE.txt）。基于 Samueli924/chaoxing 开发：核心逻辑来自原仓库，本项目用 Rust 重新实现。第三方软件见 THIRD_PARTY_NOTICES.md，隐私说明见 PRIVACY.md。
- 本软件与任何课程平台官方都没有关联；禁止用于盈利。
