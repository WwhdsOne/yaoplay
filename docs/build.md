# 构建与验证

## macOS arm64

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

`macos/package.sh` 会打包运行库、许可文件和本机临时签名，校验解压后的库路径和签名。最低 macOS 版本取主程序和动态库要求中的最高版本。清理 `target` 后需重新创建 Python 环境，也可用 `PYTHON` 指向已安装 protobuf 的解释器。

## Windows 10 及以上 x64

使用 MSYS2 的 UCRT64 环境和 Rust GNU 工具链。所需软件包见 [Windows 构建流程](../.github/workflows/windows.yml)。在 UCRT64 终端运行以下命令。

```sh
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
bash windows/build.sh
bash windows/package.sh
```

应用使用系统 WebView2 运行时和随包提供的 x64 加载程序。Windows 构建流程会在全新的解压目录运行程序，通过主页面发出的第一条读取配置请求检查界面是否已启动。测试使用独立的临时配置目录。

## 实现

- Rust 负责 UDP 主机发现和唤醒、配对流程、系统凭据、设置、语言和播放器进程管理。主窗口使用 Tao、Wry 和系统 WebView，资源内嵌，不需要本地 HTTP 服务。
- 通过 C 接口复用 [chiaki-ng](https://github.com/chiaki-ng/chiaki-ng) 的 libchiaki、Opus 与 FFmpeg 解码代码。SDL 在单独进程中显示串流画面，视频帧不经过 WebView。
- 支持 H.264、360p 至 1080p、30 或 60 fps。macOS 优先使用 VideoToolbox，初始化失败时回退到软件解码。Windows 使用软件解码。播放器合并视频刷新事件，复用纹理，将应用层的待播放 PCM 队列限制在 50 毫秒以内。

## macOS 验证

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

本项目移植和复用了 Chiaki 与 chiaki-ng 贡献者的代码，遵循 [GNU AGPL v3 和 OpenSSL 附加许可](../LICENSE)。构建时下载的第三方依赖保留各自的许可。遥映是独立的开源项目，与 Sony Interactive Entertainment 无隶属或认证关系。

## 发布源码

在装有 Cargo、Git、curl、tar 和 shasum 的 macOS 或 Linux 构建机上执行 `bash scripts/sources.sh`，归档当前提交、Cargo 依赖和校验过的上游原生库源码。预编译动态库依赖的配方、包名和许可证见应用内的 Licenses 目录。WebView2 加载程序随 [Microsoft.Web.WebView2 1.0.3800.47](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47) 的许可和声明一起提供。
