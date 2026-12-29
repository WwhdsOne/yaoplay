# 使用遥映 YaoPlay

右上角可以切换简体中文、英语、日本語、한국어、Français、Deutsch、Español、Português (Brasil) 和 Italiano。选择会保存在本机。

## 第一次连接

1. 让主机与电脑 连上同一个局域网。允许遥映访问本地网络，在主机中启用「遥控游玩」。
2. 选择「搜索主机」。如果没有发现设备，可选择「手动添加」，输入主机的内网 IPv4 地址。
3. 准备当前主机用户的 PSN 账号 ID，支持 8 字节 Base64 或十进制数字。可从已有的 Chiaki 设置中复制，或使用上游的 [psn-account-id.py](https://github.com/chiaki-ng/chiaki-ng/blob/def191b43e20712294dea77eab97b6696a145924/scripts/psn-account-id.py) 获取。无需在遥映中输入 PSN 密码。
4. 在 PS5 打开「设置 → 系统 → 遥控游玩 → 连接设备」，在 PS4 打开「设置 → 遥控游玩连接设置 → 添加设备」。将显示的 8 位配对码填入遥映。
5. 选择「开始串流」。如果主机另设了 4 位登录密码，按播放器标题栏提示输入。用手柄或键盘操作，按 F11 切换全屏，按 Esc 结束串流。完整映射见「按键指南」。

「管理主机」支持切换、唤醒和移除设备。唤醒前需在主机省电设置中允许待机时联网、通过网络启动。若 DHCP 导致 IP 变化，请核实新地址后重新配对。遥映不会根据广播回复自动更改已配对主机的地址。

配对密钥保存在 Windows 凭据管理器或 macOS 钥匙串。主机名称、标识、地址、语言与画质设置保存在下列文件。请勿把它上传到公开仓库。遥映不修改原版 Chiaki 配置。

- Windows 使用 `%LOCALAPPDATA%\YaoPlay\state.json`。
- macOS 使用 `~/Library/Application Support/YaoPlay/state.json`。

## 账号风险

遥映使用第三方实现的串流协议。当前版本通过局域网连接主机，没有在应用中登录 PSN 的流程。单独使用上游账号 ID 查询脚本时，需要在索尼页面授权。请勿把登录密码、回调地址、令牌、配对码或配置文件发给他人。

未查到能证实仅因正常使用 chiaki-ng 串流本人主机而遭 PSN 封禁的公开个案。2020 年，[原版 Chiaki 作者](https://github.com/thestr4ng3r/chiaki/issues/171#issuecomment-589939439) 表示当时没有听说过此类情况，并明确无法保证。[chiaki-ng 的一次登录故障报告](https://github.com/chiaki-ng/chiaki-ng/issues/495) 涉及请求过多，帖子没有给出账号处罚通知。

公开记录有限，不能据此判断封禁概率。请以你所在地区的条款为准。例如[中国大陆服务条款](https://www.playstation.com/zh-hans-cn/legal/terms-of-service/)和[香港服务条款](https://www.playstation.com/zh-hans-hk/legal/terms-of-service/)第 1.7 条限制使用未经授权的软硬件访问 PlayStation 服务，第 14.2 条涉及账号和主机限制。若无法接受相关风险，请使用 [PS Remote Play](https://www.playstation.com/zh-hans-cn/support/games/playstation-remote-play-on-pc-and-mac/)。

## 系统提示和故障

- Windows 解压后请保留同一目录中的所有 DLL。界面无法启动时，请确认已安装 [Microsoft Edge WebView2 Evergreen 运行时](https://developer.microsoft.com/microsoft-edge/webview2/)。
- macOS 包使用本机临时签名，未经 Apple 公证。Windows 包未使用代码签名证书。系统可能阻止打开程序。请核对来源和发布页的 SHA-256，参阅 [Apple 安全提示](https://support.apple.com/zh-cn/102445)。不要关闭系统的安全防护。
- 自动搜索依赖局域网 UDP 广播。请检查本地网络权限、防火墙和路由器的设备隔离设置。访客网络可能无法访问其他设备。
- 当前不支持 PSN 互联网连接、HDR、麦克风或 DualSense 高级触觉。PS4 基础机型建议从 720p 开始。
