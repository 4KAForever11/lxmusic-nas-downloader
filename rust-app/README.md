# 洛雪音乐下载器 · Rust

Windows x64 用户可直接运行 Portable.exe。Setup.exe 会为当前用户安装 Rust 正式版，并创建桌面和开始菜单快捷方式。两者共享 %APPDATA%\Luoxue-Rust 下的配置。首次使用会尝试从旧版读取飞牛设置、本机下载位置和已导入的音源。配置使用 Windows DPAPI 加密。卸载保留个人配置和下载文件。

搜索支持酷我、酷狗、企鹅、网易和聚合模式。点曲目左侧播放，选好音质后点“加入队列”。下载与提交 NAS 分开操作。NAS 拉取本机文件时，请保持软件运行，确保 NAS 能访问这台电脑。退出会结束播放和临时队列。

窗口和业务逻辑使用 Rust 与 egui，播放使用 Windows 媒体组件。内置 QuickJS 运行兼容的洛雪 JS 音源，无需安装 Node 或 Electron。请只导入可信脚本。应用标识由 Image.jpeg 编码为 brand.ico，操作图标使用 Lucide，许可见 LICENSE-Lucide.txt。

关于页可选择 GitHub 直连或 gh-proxy.gdpicp.top 加速下载软件更新。版本和校验值从 GitHub 获取，软件只接受带 SHA-256 的 Luoxue-Music-Rust-版本号-Portable.exe，更新时替换当前程序。音乐源页独立检查仓库根目录下的 lx-music-source-v数字.js。

## 从源码构建

在 Windows x64 上准备 Rust MSVC、Visual Studio C++ 生成工具和 Windows SDK。保留仓库根目录的音源资源。替换应用图标时，先用 pwsh -File ./encode-icon.ps1 -Source 路径.jpg 重新生成 brand.ico。在 rust-app 目录中执行以下命令。

    cargo test --release --locked
    cargo test --release --locked -- --include-ignored
    cargo build --release --locked
    pwsh -File ./package.ps1

第二条命令额外运行联网搜索、GitHub 只读检查和桌面窗口测试。打包脚本使用 NSIS 3，可用 -MakeNSIS 指定 makensis.exe。输出到仓库根目录 release-rust-版本号。发布时把两个 EXE、update.json 和 SHA256SUMS.txt 一同上传到对应的 v版本号 正式发行版。
