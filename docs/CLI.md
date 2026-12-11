# 命令行用法（Linux）

没有屏幕的 Linux 电脑（服务器、AI 代理的云端虚拟机、通过 SSH 使用的电脑）可以不开窗口，直接用命令行运行。命令行和窗口版用同一个数据文件夹（`~/.local/share/Lumi`）、同一份 `config.ini` 和同样的任务逻辑：在窗口里改的设置，命令行里也生效，反过来也一样。

## 安装

```sh
tar -xf Lumi-Linux-x86_64-<版本>.tar.xz
sh Lumi-Linux-x86_64-<版本>/install.sh
```

程序装在 `~/.local/lib/lumi`，命令 `lumi` 在 `~/.local/bin`。只用命令行时不需要 WebKitGTK 和中文字体。

## 命令

```sh
lumi --cli init                    # 填写账号和密码（密码输入时不显示）
lumi --cli show                    # 查看全部设置（密码、Key 显示为 ******）
lumi --cli set <分区.名称> <值>     # 改一项设置
lumi --cli courses                 # 列出课程和课程 ID
lumi --cli run                     # 开始运行；要回答的问题在终端里问
lumi --cli run --yes               # 开始运行；所有问题用默认回答，适合无人值守
lumi --cli help
```

`--data <文件夹>` 写在命令前面可以换一个数据文件夹，例如同一台电脑上用两个账号：

```sh
lumi --cli --data ~/lumi-b init
lumi --cli --data ~/lumi-b run --yes
```

退出码：`0` 完成，`1` 出错，`2` 停止（例如登录失败），`3` 没有填写账号。

`run --yes` 的默认回答：没有设置 `common.course_list` 时学习全部课程；AI 连接检查失败时继续运行。按 `Ctrl+C` 停止。

## 常用设置

| 设置项 | 说明 |
| --- | --- |
| `common.course_list` | 只学这些课程，课程 ID 用逗号隔开（`lumi --cli courses` 里能看到）；留空学全部 |
| `common.use_cookies` | `true`：用数据文件夹里的 `cookies.txt` 登录，不用账号密码 |
| `common.auto_documents` / `auto_homework` / `auto_live` | 自动完成课件、作业、直播（`true` / `false`） |
| `tiku.provider` | 答题来源 |
| `tiku.key` / `tiku.tokens` | AI 服务的 API Key / 题库的 TOKEN（加密保存） |
| `notification.provider` / `notification.url` | 运行结束或需要处理时的推送 |
| `common.telemetry` | 匿名统计（`false` 关闭，说明见 [PRIVACY.md](../PRIVACY.md)） |

`lumi --cli show` 会列出全部设置项，并在后面注明它在设置界面里的名字。只能改已有的设置项，写错名字会提示。

## 账号怎么保存

账号、密码、API Key、TOKEN 和 cookies 加密保存在 `config.ini` / `cookies.txt` 里（`enc:v1:` 开头）。密钥放在：

- 有桌面密钥环（GNOME Keyring、KWallet）时：密钥环里；
- 没有密钥环时（服务器、虚拟机、SSH）：`~/.local/share/Lumi/data.key`，只有当前用户能读（权限 600）。

`data.key` 一旦生成就一直使用它。把数据文件夹复制到别的电脑时，如果密钥在密钥环里，账号需要重新填写；拿到 `data.key` 和 `config.ini` 的人可以解开账号，所以不要把整个数据文件夹发给别人。

`XXTPLUS_NO_KEYRING=1` 可以不用密钥环、只用 `data.key`。
