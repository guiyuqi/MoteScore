# Studio 与实机画廊 · 按需安装

打开 Studio、从空白重做示例和导出数据包都可以离线完成。只想创作时，下载 **Windows x64 便携包**即可。解压整个目录，双击 `mcfx-studio.exe`。保留 `demo-project`，它是带有工程资产和示例的星图工坊。

| 发行物 | 内容 | 适合谁 |
| --- | --- | --- |
| `MCFX-Studio-0.81.0-windows-x64.zip` | Studio、命令行工具、可编辑示例、练习、独立数据包、制作手册与已有的播放记录 | 创作和发布 |
| `MCFX-Gallery-lamp81.zip` 等 | 一套画廊与对应实机记录。早期预览单独汇总 | 只想看某个作品 |
| `MCFX-Studio-0.81.0-windows-x64-offline.zip` | 便携包加所有发行画廊、早期短片与诊断资料 | 没有网络的展示环境 |

「枫灯」画廊包含原版和光影两段短片、924 张原版定格、192 张同刻光影和独立的 144 张自动调色复测图。在画廊顶部点「MCP 试色」，可切换原稿和复拍，拖动分界线对照候选。双击画面看局部，或点「同步放大 2×」一起放大左右两侧。便携包里的 `docs/grading-0810.json`、`docs/playback-0810.json` 和 `docs/playback-0801.json` 可单独阅读。

## 查看画廊

在解压目录打开 `gallery.html`。可用的发布文件以 [GitHub Releases](https://github.com/guiyuqi/MoteScore/releases) 或提供方交付的文件为准。开发版可能尚未公开。Studio 启动时不会自动联网。

| 画廊 ID | 作品 |
| --- | --- |
| `lamp81` | 枫灯、一盏、灯下、冷暖、移目和染秋三版 |
| `autumn80` | 染秋、初红、三个色彩练习和霜菊三版 |
| `frost79` | 霜菊、一瓣、三个外观练习和芦雪三版 |
| `snow78` | 芦雪、一穗、三个动作练习和风竹三版 |
| `reed77` | 风竹、一枝、三个基础练习和风柳三版 |
| `willow76` | 风柳、柳梢、分段保真 |
| `kite75` | 纸鸢、牵丝、连续性保护 |
| `leap74` | 跃鲤、一跃、屏幕补笔 |
| `edge73` | 回锋、一划、轮廓保真 |
| `swift72` | 燕回、一掠、发射节奏 |
| `classic` | 至 0.71 的往期实机短片与预览 |

### 安装选中的画廊

1. 将需要的画廊 ZIP 放到 `gallery.html` 旁，保留原文件名。打开这个目录下的 PowerShell。
2. 查看画廊卡片。已内置校验值时，直接运行下面的命令。若卡片要求提供校验值，请从可信的发布记录获取完整的 64 位 SHA-256，用 `-Sha256` 参数传入。若下载地址由可信发布方提供，可再加 `-Source` 参数，传入 HTTPS 链接或本地文件路径。
3. 成功后打开 `gallery/lamp81/index.html`。看另一组时把命令中的 `lamp81` 换成对应 ID。

```powershell
.\Install-Gallery.ps1 lamp81
```

脚本校验 ZIP 后在新目录安装。校验不一致、文件损坏或同名画廊已存在时会停止。安装完成后可将单独下载的 ZIP 移至其他磁盘。安装下一版 Studio 时，同一画廊可以直接复用，无需重复下载。旧安装请先保留，确认新文件无误后再自行整理。

若 Windows 限制脚本运行，可以用 `Get-FileHash .\MCFX-Gallery-lamp81.zip -Algorithm SHA256` 与可信值逐字核对。确认一致后，用系统解压到一个空目录，直接打开其中的 `index.html`。无需修改执行策略。若希望画廊首页也能找到它，使用 `gallery/lamp81` 这一目录。

## 从工作区构建

在 `mc-tools/particle-engine` 中运行。构建独立画廊只读取所选组的原始证据。先构建画廊再打包 Studio，便携包会将已有画廊的大小和校验值写入 `galleries.json`。一个实机档案都没有时也能打包便携版。仍须准备 Windows 交叉编译环境、示例构建产物与界面截图。

```sh
python3 ../mc.py engine gallery list
python3 ../mc.py engine gallery build lamp81
python3 ../mc.py engine gallery verify lamp81

python3 ../mc.py engine examples
python3 ../mc.py engine windows "$WINDOWS_RUST_LIB"
python3 ../mc.py engine windows "$WINDOWS_RUST_LIB" --offline
```

WSL 下 `WINDOWS_RUST_LIB` 是 Windows Rust GNU 的 `lib/self-contained` 绝对路径，原生 Windows 构建时省略此参数。`--offline` 要求各套实机档案齐全，产物使用独立文件名。原始采集包、运行日志、存档、模组和光影文件留在开发环境。旧版作品优先使用对应组 `legacy` 下的实测数据包做哈希复核。更换编译器后保留已测原包。

独立画廊和同名 `.zip.sha256` 写在 `dist`。若已存在不同内容的同名包，先移至独立归档位置再构建。主包在完成本地文档链接与 ZIP 完整性检查后才替换同名版本。确认新包可用后，用 `python3 ../mc.py engine archives status` 预览老版本便携包占用，再用 `python3 ../mc.py engine archives clean` 清理。独立画廊、完整离线包和原始测量记录均不会被这条命令清理。
