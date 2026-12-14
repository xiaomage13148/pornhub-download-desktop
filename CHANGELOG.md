# 更新记录

## [v0.1.0](https://github.com/xiaomage13148/pornhub-download-desktop/releases/tag/v0.1.0) · 2026-12-14

首个 Windows x64 版本，提供 NSIS 安装包和便携 ZIP。

### 主要功能

- 输入作者名或作者主页链接，按前 N 条、指定序号或多个区间预览视频。勾选后加入下载队列。
- 按作者分目录保存文件，识别已有视频，支持暂停、继续、取消和重试。
- 在「作者管理」中查找保存目录、再次下载或导出 CSV 和 JSON 记录。
- 在「系统设置」中选择保存路径、画质上限、代理和外部工具。

### 安装与使用

- 需要 Windows x64 和 WebView2 运行时。安装包和便携包均未签名，可用同一发布页的 `SHA256SUMS.txt` 核对下载文件。
- 请自行安装 [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/latest)。首次启动未检测到下载引擎时，按提示选择 `yt-dlp.exe` 并保存设置。
- 需要合并分离的音视频时，可另行安装 [FFmpeg](https://ffmpeg.org/download.html)。未配置 FFmpeg 时仅选择自带音频的单文件格式。

详见[使用说明](docs/使用说明.md)。
