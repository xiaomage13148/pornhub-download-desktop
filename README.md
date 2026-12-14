# pornhub-download-desktop

[下载 Windows x64 最新版](https://github.com/xiaomage13148/pornhub-download-desktop/releases/latest) · [更新记录](CHANGELOG.md) · [使用说明](docs/使用说明.md)

在 Windows 上按作者批量保存视频。输入 Pornhub 作者主页链接，预览列表后勾选要保存的条目。程序会按作者分目录保存，识别已有文件，并将下载记录导出为 CSV 和 JSON。

仅下载你有权保存的内容，并遵守网站服务条款。

## 安装与启动

打开[发布页面](https://github.com/xiaomage13148/pornhub-download-desktop/releases/latest)，在 **Assets** 中选择安装包或便携包。需要校验文件时，一并下载 `SHA256SUMS.txt`。

需要 **Windows x64** 和 **WebView2 运行时**。使用打包好的版本无需安装 Node.js 或 Rust。当前构建未签名，请仅运行来源可信的文件。

| 拿到的文件 | 启动方式 |
| --- | --- |
| 安装包 `pornhub-download-desktop-<版本>-x64-setup.exe` | 双击安装，完成后从开始菜单启动。 |
| 便携包 `pornhub-download-desktop-<版本>-x64.zip` | 完整解压到可写目录，双击 `pornhub-download-desktop.exe`。 |

如果下载的是源代码，请看[从源码运行](#从源码运行)。

## 首次配置下载引擎

**安装包和便携包均不包含 yt-dlp。** 如果左侧已显示「下载引擎就绪」，可直接[开始第一次下载](#第一次下载)。

1. 在「新建下载」点击「打开官方发布页」，或直接访问 [yt-dlp 官方发布页](https://github.com/yt-dlp/yt-dlp/releases/latest)。
2. 在 **Assets** 中选择 Windows x64 版 `yt-dlp.exe`，保存到固定目录，例如 `D:\Tools\yt-dlp.exe`。如果已有该文件，直接使用即可。
3. 回到应用，点击「选择 yt-dlp.exe」。选中文件后，在「系统设置」点击右上角的「保存设置」。

![首次启动未检测到引擎时，可打开官方发布页或选择本地文件](docs/engine.png)

如果不想手动指定路径，可把 `yt-dlp.exe` 放在便携版程序旁边或其 `tools` 子目录，再点击「重新检测」。应用也会查找 PATH 中的工具。若已手动指定过路径，请先清空旧路径并保存。

## 第一次下载

1. 打开「系统设置」，确认**下载根目录**和**优先画质**。首次建议保留「最佳可用画质」。修改后点击「保存设置」。
2. 如需合并分离的音频和视频，可另行安装 [FFmpeg](https://ffmpeg.org/download.html)，在「系统设置 → 本地工具」选择 `ffmpeg.exe` 并保存。
3. 打开「新建下载」，粘贴作者主页的完整链接。支持 `/model/作者名` 和 `/users/作者名` 两种路径。也可以只填网址里的作者名，遇到同名作者时请用完整链接。
4. 选择「前 N 条」，先填 `1`，点击「解析列表」。**解析只显示预览**，此时可以核对视频标题和窗口底部的保存目录。
5. 勾选需要的条目，点击「开始下载」。到「下载任务」查看进度，完成后点击「打开所在目录」。

![新建下载页面，输入作者名并选择下载范围](docs/home.png)

## 批量选择视频

序号从 1 开始，按网站返回的主页顺序排列。一次最多预览 5000 条，数量较多时可以分批解析。

| 想下载的内容 | 下载范围 | 填写示例 |
| --- | --- | --- |
| 前 5 条 | 前 N 条 | `5` |
| 仅第 5 条 | 指定序号 | `5` |
| 第 11 到 20 条 | 指定序号 | `11-20` |
| 多段区间和单条混选 | 指定序号 | `1-5,10,20-25` |

解析后默认勾选所有可下载项。取消不需要的条目，再核对右下角的已选数量。下图使用模拟数据，第 2 条在本地已存在，第 3 条已取消勾选，因此只会下载第 1 条。

![指定序号 1-3 的预览结果，已选 1 项](docs/list.png)

## 管理任务与文件

- **暂停和继续**　程序逐个下载。关闭窗口后，未完成的下载会暂停，重新打开后可在「下载任务」中点击「继续」。能否从断点续传取决于媒体源。
- **查找文件**　每位作者有独立的 `author_<作者名>` 文件夹。例如根目录为 `D:\Videos` 时，作者 `sample` 的文件保存在 `D:\Videos\author_sample\`。在「作者管理」中搜索作者即可打开目录。
- **补充下载**　在「作者管理」点击「再次下载」，重新选择范围并解析。保留原文件名和所在目录，便于程序识别已下载的视频。
- **导出记录**　完成或跳过任务后，程序会更新作者目录中的 `pornhub-download-desktop.csv` 和 `pornhub-download-desktop.json`。也可以点击「导出」重新生成。手工备注请另存，避免下次导出时被覆盖。

更多文件规则和本地数据位置见[使用说明](docs/使用说明.md)。

## 获取和配置 Cookie 文件（可选）

需要登录才能访问内容时，可用 Chrome 扩展 [Get cookies.txt LOCALLY](https://chromewebstore.google.com/detail/get-cookiestxt-locally/cclelndahbckbenkjhflpdbgdldlbecc) 导出自己账号的 Cookie。无需登录时可留空。

1. 在 Chrome 中打开上方链接，点击「添加至 Chrome」并确认安装。
2. 登录目标网站，在该网站的标签页中打开扩展。选择 **Netscape** 格式，仅导出当前网站的 Cookie，将文件保存为 `cookies.txt`。
3. 在 pornhub-download-desktop 的「系统设置」中找到「Cookie 文件」，选择刚保存的文件，点击「保存设置」。

**请妥善保管 Cookie 文件。** 文件可能包含登录凭据，请保存在项目目录之外，不要分享、上传或提交到 Git。登录状态过期后，请重新登录并导出新文件。

## 常见问题

| 遇到的问题 | 处理方法 |
| --- | --- |
| 未找到下载引擎 | 参照[首次配置](#首次配置下载引擎)检查文件名和路径。移动过文件时请重新选择，修改 PATH 后请重启应用。 |
| 解析结果为空 | 确认粘贴的是作者主页链接，先用「前 N 条」填 `1` 重试。再检查网络、访问权限和 Cookie 有效期。 |
| 可选画质较低或没有匹配格式 | 未检测到 FFmpeg 时，程序只能选择自带音频的单文件格式。可在「本地工具」指定 `ffmpeg.exe` 以合并音视频，再选择「最佳可用画质」并重新解析。 |
| 修改目录或画质后，旧任务没有变化 | 已加入队列的任务保留原目录和画质。要应用新设置，请先取消旧任务，再重新解析并加入队列。 |
| CSV 导出失败 | 关闭占用文件的表格软件，检查作者目录是否可写，再到「作者管理」点击「导出」。 |

## 从源码运行

项目使用 Tauri 2、Rust、Vue 3 和 SQLite。准备好 Node.js 22、Corepack 或 pnpm 10、Rust MSVC、Visual Studio C++ Build Tools 和 Windows SDK 后，在项目根目录双击 `start.bat`。缺少便携版时会自动构建，首次构建需要联网。

修改代码后用 `rebuild.bat` 重新编译并启动。用 `package.bat` 在 `release/` 生成安装包和便携 ZIP。更多信息见[开发说明](docs/开发说明.md)和 [GitHub Actions 自动打包与发布](docs/开发说明.md#github-actions-自动打包与发布)。

## 开源许可

本项目自有代码采用 [MIT 许可证](LICENSE)，Copyright (c) 2026 xiaomage。

应用通过命令行调用用户自行安装的 [yt-dlp](https://github.com/yt-dlp/yt-dlp#licensing) 和可选的 [FFmpeg](https://ffmpeg.org/legal.html)。仓库与发布包均不附带这两个工具。第三方工具和依赖各自遵循其原有许可。
