# Thermalright-Lite-Launcher

![Thermalright-Lite-Launcher v0.2.0 编辑器，正在预览 640×480 的暮色山湖](docs/main-window.jpg)

给利民水冷 LCD 换一张壁纸，或循环播放一段动图和短视频。用中文编辑器调整画面，关闭窗口后由独立的 Rust 托盘程序继续播放。无需账号，应用不采集硬件传感器数据，不扫描硬盘或读取 SMART。

**Windows x64 · v0.2.1 · MIT**　[开发计划](docs/PHASE1.md) · [协议说明](docs/PROTOCOL.md) · [设备反馈](https://github.com/Mapleawaa/Thermalright-Lite-Launcher/issues/new?template=device_report.yml)

## 快速开始

[Windows 构建产物](https://github.com/Mapleawaa/Thermalright-Lite-Launcher/actions/workflows/ci.yml)可在成功的 main 分支工作流页面底部下载。登录 GitHub，选择 Artifacts 中的 **Thermalright-Lite-Launcher-x64**，解压后可看到安装版、免安装版和校验文件。当前版本未签名。


1. 使用安装包，或将免安装 ZIP 完整解压到同一目录。系统需要 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。请先退出占用屏幕的其他控制软件。
2. 启动 `Thermalright-Lite-Launcher.exe`。可先试用内置风景图，也可拖入本地素材。没有连接设备时仍可编辑并保存方案。
3. 拖动画面改变位置，滚轮缩放，双击复位。可调整填充、适应、拉伸、旋转、翻转、JPEG 质量及帧率上限。视频可选取起止时间。
4. 填写方案名，点击 **保存并应用**。每次保存都会新建一套方案。通过预览下方的菜单切换，或右键托盘选择 **下一套方案**。
5. 关闭窗口会退出编辑器。右键托盘可重新打开、暂停、重新连接、设置开机启动或彻底退出。屏幕约两秒未收到新帧时会恢复内置画面。

## GIF 预览与素材详情

拖入 GIF 后，画布会按帧播放。可暂停、拖动进度条或逐帧前后查看。编辑页的帧率上限决定输出帧序列，切换到原始帧可对照查看。

点击顶部 **素材详情** 查看文件大小、原始分辨率、单次播放时长、平均帧率，以及限帧前后的帧数。**循环衔接** 支持首尾帧并排对比，点击缩略图可暂停并定位。点击 **循环预览接缝** 会反复播放末尾与开头各最多四帧，方便检查跳帧。上述预览不改变水冷屏幕正在播放的方案。

## 屏幕支持

| USB VID:PID | 握手 | 分辨率 | 支持范围 |
| --- | --- | --- | --- |
| `87AD:70DB` | PM 7 / SUB 2 | 640×480 | 主力面板，雷神之锤 360（Mjolnir Vision PRO） |
| `87AD:70DB` | PM 3 | 480×480 | 兼容模式，保留上游支持 |

一次控制一块屏幕。产品名相似的型号可能使用不同协议，实际输出以 USB 握手为准。未知面板不会收到画面。每个方案都生成两种尺寸，重连时按面板选取，发送前再核对 JPEG 尺寸。预览尺寸选项不会强制改变设备分辨率。

## 素材和资源占用

- 可导入 PNG、JPEG、BMP、WebP、AVIF、GIF 和 MP4。视频和动图解码能力取决于 WebView2 与系统编解码器。单个源文件最大 128 MiB，视频选段最长 120 秒，最多 3600 帧，每种尺寸的播放缓存最大 512 MiB。视频只输出画面。
- 原文件会复制到本地素材库。原图移走或原硬盘休眠后可继续播放。每个方案持有独立的预编码缓存，删除素材后仍能播放已保存的方案，但重新编辑需要原素材副本。
- 静态图和不超过 32 MiB 的非视频帧缓存载入内存。视频和较大缓存按帧读本地磁盘。静态画面每秒通过 USB 保活，后台通过 Windows 文件变更事件切换方案，不会定时检查原图。
- 数据位置为 `%LOCALAPPDATA%\Thermalright-Lite-Launcher`，包括素材、方案、当前选择和运行状态。免安装版同样使用此目录。卸载保留个人素材。建议将此目录放在 SSD 上。
- 关闭编辑器后，后台常驻内存目标为 100 MB 以内。此目标不适用于前台编辑，实机持续播放峰值尚待测试。

## 构建与测试

需要 Windows x64、MSVC C++ 构建工具、Windows SDK 和 Rust 1.90 或更新版本。前端的 daisyUI 样式和 Lucide 图标随 Tauri 离线打包，无需安装 Node 依赖。

```powershell
cargo build --workspace --release --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny --locked check
```

最后一项需要单独安装 cargo-deny。可执行文件位于 `target/release`。打包还需要 Python 3.10+ 和 NSIS 3.11。使用 PowerShell 7 运行 `./packaging/build.ps1`，可用 `-Python` 和 `-MakeNSIS` 指定程序路径。安装包、免安装 ZIP 和 SHA-256 校验值生成到 `target/dist`。

### 命令行

`info` 和 `send` 直接访问设备，使用前请从托盘菜单彻底退出。离线 `render` 使用上次保存的屏幕尺寸，默认 640×480。CLI 静态图片支持 PNG、JPEG、GIF 首帧及 WebP。

```powershell
.\Thermalright-Lite-Launcher-CLI.exe info
.\Thermalright-Lite-Launcher-CLI.exe send photo.png --fit fit
.\Thermalright-Lite-Launcher-CLI.exe render photo.png -o preview.jpg
```

## 开源许可与致谢

项目基于 [Mijerva/TRCC-LCD](https://github.com/Mijerva/TRCC-LCD) 开发，保留原作者版权声明，项目代码使用 [MIT 许可证](LICENSE)。设备规格参考 [thermalright-trcc-linux](https://github.com/Lexonight1/thermalright-trcc-linux) 与 [thermalwriter](https://github.com/mgaruccio/thermalwriter)，在 Rust 中独立实现设备判断。参考项目各自的许可证不变。

第三方组件按原许可证分发。打包脚本根据 Cargo.lock 为 Windows 依赖生成 `THIRD-PARTY-NOTICES.txt`，包含许可文本及对应版本的源代码链接。详见 [许可说明](packaging/README.md)。

本项目由社区独立维护，与利民官方无隶属关系。
