# 分发与许可

安装包和免安装 ZIP 只包含三个项目程序、根目录 MIT 许可证和自动生成的第三方许可清单。安装包另带 NSIS 安装及卸载逻辑。使用当前用户权限，安装目录位于 %LOCALAPPDATA% 下的 Programs 子目录。

构建前运行 cargo deny --locked check。打包脚本使用锁定的 Windows x64 依赖图收集许可文件，包含编译期依赖。重复文本按编号合并。清单为每个包提供对应版本的源码下载链接。所有 MPL 依赖按原样使用。WebView2 Runtime 由系统提供，不随包分发。

部分 crate 的发布压缩包不带工作区许可文件。selectors 使用与 cssparser 相同的 MPL 2.0 标准文本，alloc-stdlib 与 alloc-no-stdlib 来自同一仓库，tauri-plugin 使用 Tauri 的 MIT 文本。webview2-rs.LICENSE 来自 [webview2-rs 上游](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE)。如新增缺少许可证文件的依赖，打包会失败，需要核对来源后补齐。

NSIS 使用 [Tauri 镜像的 3.11 工具包](https://github.com/tauri-apps/binary-releases/releases/tag/nsis-3.11)，本次构建校验的 ZIP SHA-256 为 c7d27f780ddb6cffb4730138cd1591e841f4b7edb155856901cdf5f214394fa1。详见 [NSIS 许可说明](https://nsis.sourceforge.io/License)。当前产物未进行代码签名。

## 前端组件

编辑器本地打包 [daisyUI 5.8.3](https://www.npmjs.com/package/daisyui/v/5.8.3) 的浅色主题、基础属性与按钮、滑块、开关、输入框、选择框样式，以及 [lucide-static 1.96.0](https://www.npmjs.com/package/lucide-static/v/1.96.0) 的部分 SVG 图标。对应的 daisyui.LICENSE 与 lucide-static.LICENSE 随项目保留，并由 notices.py 添加到发行包许可清单。
