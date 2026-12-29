# 遥映 YaoPlay

在 Mac 上通过局域网遥控游玩 PS5 和 PS4。**0.1.0 是面向 macOS 的早期版本**，已在 Apple Silicon 上编译和测试。真实主机的配对、串流稳定性与端到端延迟仍待验证。

![遥映的简体中文界面](docs/preview.png)

右上角可以切换简体中文、英语、日本語、한국어、Français、Deutsch、Español、Português (Brasil) 和 Italiano。选择会保存在本机。

## 编译运行

需要 macOS、Xcode 命令行工具、Homebrew 和支持 Rust 2024 的近期稳定版 Rust。使用以下命令在仓库根目录构建。

```sh
brew install cmake pkg-config protobuf python curl openssl@3 opus libevent json-c ffmpeg sdl2
python3 -m venv target/venv
source target/venv/bin/activate
python -m pip install protobuf
bash macos/package.sh
open target/release/YaoPlay.app
```

开发时可运行 `cargo run --release --locked`。构建脚本优先读取同级 `../chiaki-ng` 仓库的固定提交，缺少时会下载[该版本的源码](https://github.com/chiaki-ng/chiaki-ng/tree/def191b43e20712294dea77eab97b6696a145924)。依赖归档在解压前会校验 SHA-256。首次构建需要联网，下载和编译缓存位于 `target/chiaki`。

生成的应用使用本机临时签名，依赖 Homebrew 动态库，尚未公证。请在使用它的 Mac 上构建。清理 `target` 后需重新创建上面的 Python 环境，也可用 `PYTHON` 指向已安装 protobuf 的解释器。

## 第一次连接

1. 让主机与 Mac 连上同一个局域网。允许遥映访问本地网络，在主机中启用「遥控游玩」。
2. 选择「搜索主机」。如果没有发现设备，可选择「手动添加」，输入主机的内网 IPv4 地址。
3. 准备当前主机用户的 PSN 账号 ID，支持 8 字节 Base64 或十进制数字。可从已有的 Chiaki 设置中复制，或使用上游的 [psn-account-id.py](https://github.com/chiaki-ng/chiaki-ng/blob/def191b43e20712294dea77eab97b6696a145924/scripts/psn-account-id.py) 获取。无需在遥映中输入 PSN 密码。
4. 在 PS5 打开「设置 → 系统 → 遥控游玩 → 连接设备」，在 PS4 打开「设置 → 遥控游玩连接设置 → 添加设备」。将显示的 8 位配对码填入遥映。
5. 选择「开始串流」。如果主机另设了 4 位登录密码，按播放器标题栏提示输入。用手柄或键盘操作，按 F11 切换全屏，按 Esc 结束串流。完整映射见「按键指南」。

「管理主机」支持切换、唤醒和移除设备。唤醒前需在主机省电设置中允许待机时联网、通过网络启动。若 DHCP 导致 IP 变化，请核实新地址后重新配对。遥映不会根据广播回复自动更改已配对主机的地址。

配对密钥保存在 macOS 钥匙串。主机名称、标识、地址、语言与画质设置位于 `~/Library/Application Support/YaoPlay/state.json`，请勿把它上传至公开仓库。遥映不修改原版 Chiaki 配置。

## 实现和范围

- Rust 负责 UDP 主机发现和唤醒、配对流程、钥匙串、设置、语言切换和播放器进程管理。主窗口使用 Tao 与 Wry，界面资源随程序编译，使用系统 WebKit，运行时无需本地 HTTP 服务。
- 通过 C 接口复用 [chiaki-ng](https://github.com/chiaki-ng/chiaki-ng) 的 libchiaki 配对和串流协议、Opus 与 FFmpeg 解码代码。用于播放的 SDL 窗口运行在单独进程中，视频帧直接交给原生渲染器，不经过 WebView。
- 画面支持 H.264、360p 至 1080p、30 或 60 fps。优先尝试 VideoToolbox，初始化失败时使用软件解码。合并待处理的视频刷新事件，复用纹理，限制待播放的 PCM 队列至 50 毫秒。这里的上限只针对应用音频队列。
- 当前以局域网、现代 PS4 固件和 PS5 为目标。暂未移植 PSN 互联网连接、HDR、麦克风、DualSense 高级触觉和其他平台客户端。旧版配对记录需要重新建立。

## 验证

```sh
cargo fmt --check
cargo clippy --locked --all-targets --release -- -D warnings
cargo test --locked --release
bash tests/player.sh
bash tests/player.sh --bench

# 可选的界面测试需要 Python 3.11 或更新版本
python -m pip install playwright
python -m playwright install webkit
python tests/ui.py
```

Rust 测试包含本机回环 UDP 报文、配置、界面词条和播放器参数检查。播放器自测使用合成 H.264、虚拟手柄和 SDL 虚拟音视频设备，默认开启 AddressSanitizer 和 UndefinedBehaviorSanitizer。性能模式预热 60 帧后统计 180 帧的解码和虚拟渲染时间，不能据此推算真实网络和显示延迟。界面测试以模拟的进程通信检查各语言和交互。

## 来源和许可

本项目移植和复用了 Chiaki 与 chiaki-ng 贡献者的代码，遵循 [GNU AGPL v3 和 OpenSSL 附加许可](LICENSE)。构建时下载的第三方依赖保留各自的许可。遥映是独立的开源项目，与 Sony Interactive Entertainment 无隶属或认证关系。
