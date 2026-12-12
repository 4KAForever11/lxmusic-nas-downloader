# 洛雪音乐下载器

一个面向 Windows 的 Electron 桌面音乐下载工具。它提供洛雪风格的搜索与下载队列，支持本地导入和更新洛雪音乐 JS 音源，并可把已经下载到电脑的音频提交给飞牛 NAS，由 FNOS-API 负责拉取到 NAS 目标目录。



做这个功能的初衷是想让下载好的音乐文件进入NAS指定位置，通过[music tag web](https://github.com/xhongc/music-tag-web)项目自动刮削之后，直接在飞牛音乐里面可以听新下载的歌曲，当然也可以接入其他的手机的音乐软件，方便下载无损音乐和在手机上听歌，也欢迎大佬们帮写一下看下怎么样把飞牛的skill改成能上传到自己本地飞牛NAS上面指定文件夹的功能，当然当前通过网络位置的这个方法也能实现这个功能就是了



## 功能

- 搜索酷我音乐、酷狗音乐、企鹅音乐和网易音乐，也支持聚合搜索。
- 搜索结果自动带入平台曲目 ID、歌手、专辑、时长和可用音质。
- 支持导入 `.js` 音乐源；更新已有音乐源时会保留旧版本备份。
- 内置多个备用音乐源；当当前音源的直链服务异常时，会自动轮换备用解析源。
- 音乐源在隔离 worker 中执行，下载前会提示确认。
- 下载队列支持“仅下载”和“提交已下载到 NAS”两个独立操作。
- 本机下载目录可以在“连接设置”中选择，默认是 Windows“下载/洛雪音乐下载器”。
- 通过 FNOS-API `9932` 端口提交 NAS 下载任务，提交前调用文件预检接口，避免覆盖已有文件。
- FNOS-API 地址、Token 和 NAS 目标目录使用 Windows 凭据加密保存。

## 下载流程

1. 在“音乐源”页面导入一个洛雪音乐 JS 音源。
2. 在“搜索音乐”页面选择平台并搜索歌曲。
3. 将歌曲加入“下载队列”，选择音质。
4. 点击“仅下载”，歌曲会保存到设置页指定的本机目录。
5. 确认歌曲状态为“已完成”后，点击“提交已下载到 NAS”。提交操作只处理本机已有文件，不会重复下载。

NAS 提交时，桌面端会在电脑上创建带一次性令牌的局域网文件流，然后调用 FNOS-API 的 `/api/file/check-upload` 和 `/api/download/add-uri`。NAS 需要能够访问电脑的局域网地址，提交后请在飞牛下载任务中查看远端完成状态。

## FNOS-API 配置

在“连接设置”中填写：

- **API 地址**：例如 `http://ip:9932`
- **API Token**：FNOS-API 安装配置中生成的自定义 Token
- **目标目录**：例如 `/vol1/music/下载`
- **本机下载位置**：选择电脑上的音乐保存目录

FNOS-API 服务的 REST 端口是 `9932`。FNOS-API 安装配置中的 NAS 地址和 WebSocket 端口属于服务内部连接设置，WebSocket 默认端口通常是 `5666`。修改 FNOS-API 配置后需要重启服务。

## 安装和使用

### 使用便携版

从 [GitHub Releases](https://github.com/4KAForever11/lxmusic-nas-downloader/releases/latest) 下载文件名以 `-Portable.exe` 结尾的便携版，双击即可运行。需要安装到 Windows 的用户请选择 `-Setup.exe`。发行包当前未配置代码签名。

### 从源码运行

需要 Node.js 18 或更高版本：

```powershell
npm install
npm run dev
```

### 打包 Windows 便携版

```powershell
npm run pack
```

Windows 打包会先调用系统的 .NET Framework 4.x C# 编译器生成更新助手。产物输出到 `release/`。生成安装包和便携版可以使用：

```powershell
npm run dist
```

## 关于与版本更新

从 **v0.7.2** 开始，Windows 安装版和便携版都可以在软件内更新。

1. 打开 **关于 → 检查更新**。发现新的 GitHub 正式发行版后，点击 **下载更新**。
2. 下载完成后，软件会核对文件大小和 SHA-256。校验通过后会显示 **重启并更新**。请先完成队列中的任务，重启会清空本次队列。
3. 点击 **重启并更新**。安装版更新到原安装目录，便携版替换原位置的 EXE（保留文件名）。软件随后重新打开，可在「关于」中核对版本号。便携版所在目录需要可写。

**从 v0.7.1 或更早版本升级**时，先到[发行页](https://github.com/4KAForever11/lxmusic-nas-downloader/releases/latest)下载一次对应的安装版或便携版。后续有新版本时即可使用软件内更新。下载或校验失败时可以重新检查、下载。

从 v0.7.4 起，客户端优先读取正式发行版附带的 `update.json`，检查更新无需个人 Token。清单不可用时会尝试 GitHub API。如果旧版已经提示请求受限，可从[发行页](https://github.com/4KAForever11/lxmusic-nas-downloader/releases/latest)手动升级一次。

发布新版时，打包后运行 `node scripts/release-manifest.cjs release`（最后一个参数是实际产物目录）。使用 `v主版本.次版本.修订号` 标签，将生成的 `update.json`、`Luoxue-Music-版本-Setup.exe` 和 `Luoxue-Music-版本-Portable.exe` 原名上传到同一发行草稿，核对后再正式发布。

## 音乐源在线更新

在「音乐源」页点击「检查音源更新」，软件会检查本项目 GitHub 仓库根目录中名为 `lx-music-source-vX.js` 的文件，按数字版本号选择最新文件（例如 v10 高于 v9）。发现新版后点击「更新到 vX」，下载并检查脚本头部版本后，保存并选用新音源。旧版和手动导入的源会保留，检查与下载不会执行脚本。

已加入队列的曲目仍绑定入队时的源。需要使用新源时，请移除旧条目并重新加入。仓库后续上传同格式的更高版本 JS 即可被客户端发现，无需重新打包软件。检查优先使用公开目录，在公开目录不可读取时尝试 GitHub 接口。

## 音乐源说明

**默认音源可能失效。** 如果能搜到歌曲，但下载时提示解析失败，可以手动导入其他音源再试。[备用音源及导入步骤](./音源接口/README.md)

仓库中的 `lx-music-source-v9.js` 作为首次启动时的默认音源。音乐源由用户在本机导入和更新，软件不会修改原始 JS 文件。音乐源代码可能访问第三方音乐平台，请在使用前确认相关平台的服务条款和当地法律要求。

## 隐私和安全

- 搜索词会发送到所选音乐平台的搜索接口。
- 下载时会执行用户主动导入的本地音乐源代码，并访问音乐平台返回的音频直链。
- FNOS-API Token 只保存在本机的 Windows 加密存储中，不写入仓库或日志。
- 本地文件只会通过临时局域网地址提供给已配置的 NAS 下载任务。
- 请不要把真实 Token、NAS 密码、个人配置文件或下载目录中的音乐文件提交到 Git。

## 项目文件

```text
electron/                 Electron 主进程、下载、搜索、FNOS 服务
src/                      React 界面和样式
tests/                    Node.js 测试
lx-music-source-v9.js     首次启动使用的示例音乐源
开发文档.md               项目开发说明
FNOS-API.md               FNOS-API 接口摘要
```

## 致谢

本项目的搜索体验、音乐源运行方式和部分产品思路参考了 [洛雪音乐项目](https://github.com/lyswhut/lx-music-desktop)，感谢洛雪音乐项目及其贡献者提供的开源软件和实践。

NAS 接入使用了 [FNOS-API](https://github.com/heijiangangqin/FNOS-API)，感谢 FNOS-API 项目及其贡献者提供的飞牛 REST API 封装。

备用解析音源来自 [pdone/lx-music-source](https://github.com/pdone/lx-music-source)，感谢该项目维护的多个社区音源。备用音源仅用于本地解析直链，软件不会修改上游源文件。

本项目不是上述项目的官方发行版，与上游项目相互独立。上游项目各自的许可证和版权声明以其仓库为准。

## 许可证

本项目采用 [MIT License](./LICENSE)。

第三方依赖、音乐源和上游项目可能适用各自的许可证，请分别查看对应项目的版权和许可文件。

## 贡献

欢迎提交 Issue 和 Pull Request。提交前请：

1. 说明问题的复现步骤和运行环境。
2. 不提交 Token、密码、Cookie、个人路径或音频文件。
3. 运行 `npm test` 和 `npm run build`，并在 Pull Request 中说明结果。

## 安全问题

如果发现可能导致 Token 泄露、任意文件访问或远程代码执行的问题，请不要公开发布敏感细节，先通过 GitHub Security Advisories 或项目维护者的私下渠道联系。
