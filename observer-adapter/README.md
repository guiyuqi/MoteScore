# Observer 服务端计时适配文件

这里保存星尘谱自 0.62.1 起配套的实验服探针和解析器改动。工作区中运行的源文件位于 `mc-tools/servers/observer`，该目录在引擎 Git 仓库之外。这里按原目录结构归档对应文件，方便检出指定版本后复核。使用时需配套完整的 Observer 工具链、1.21.8 专用实验服和观察客户端。普通作品和发行的数据包不加载探针。

实验服状态检查会区分会话不存在与无权访问。遇到权限或未知错误时停止启动流程，避免改写运行中的探针和配置。

在引擎目录用下面的命令比较副本以及验证工作区的计时逻辑。诊断步骤见[播放时钟](../docs/CLOCK.md)。

```sh
for f in probe/Trace.java probe/LabAgent.java main.py lab.py test_lab.py clocktrace.py sampling.py memory_guard.py test_memory_guard.py server_probe.py test_server_probe.py telemetry.html timing_report.py
do
    cmp "observer-adapter/$f" "../servers/observer/$f" || exit 1
done
python3 -m unittest discover -s ../servers/observer -p 'test_server_probe.py'
python3 -m unittest discover -s ../servers/observer -p 'test_lab.py'
```

## 0.86.1　断点后的独立时钟与轮间内存保护

在 WSL 的独立实验室进行实时复测时，可同时设置 `MCFX_PREVIEW=1 MCFX_ISOLATED=1 MCFX_CLIENT_CLOCK=1 MCFX_MEMORY_GUARD=1`。不启用 `MCFX_CLIENT_OFFLINE`。新建 profile 保存 `clientClock` 和 `memoryGuard`，即使重新打开终端，`--resume` 也会沿用本批开关。续测必须仍指向原来的隔离客户端。只读 `profile-status` 与旧批次不要求补充这两个配置。日志未读取会另行警告，不把未知的客户端 GC 时间记作零。

可选内存保护在每轮连接镜头前读取 Windows 物理内存、提交余量、读入与写出页速率和 WSL 可用内存。触发后等待两次连续恢复，最多约两分钟。超时会在下一轮启动前保留断点。检查资源和原客户端状态后，用 `python3 mc-tools/mc.py server lab profile --resume <批次目录>` 续测。分轮读数只能表明当时的环境压力，不能直接解释某一帧的停顿。

如果实验机内存紧张，可分别用 `start --timing --jvm lean` 和 `client --client-jvm lean`。这两种配置使用 G1，初始堆均为 384 MiB，服务端堆上限 1280 MiB、客户端上限 1536 MiB，空闲堆比例设置为 20% 至 40%。它们不会限制堆外内存。原有默认配置保留。不同内存配置的性能样本要分开记录。

外部监测器可通过 `MCFX_MEMORY_STOP_FILE` 指定本批次专用且初始不存在的文件路径。保护启用时，一旦发现该文件，Observer 将在下一轮开始前或轮中状态检查时中止采集、回滚部署，当前轮不记分。记录并处理报警后使用新路径续测。该可选信号不启动监测器，也不会关闭游戏。

## 0.63.1 增补

同步部署、常驻包、续测凭证、主线程探针、JFR 分析与对应测试。使用工作区的完整工具链，先在实验服执行 `start --timing --jfr`，采集完成后趁专用服仍在运行时运行 `python3 mc-tools/servers/observer/jfr_report.py --snapshot sample`。传入 JFR 路径与对应采集 ZIP 或目录即可离线分析。保留时间轴同步误差和缺测，避免将同期事件直接视为根因。JFR 和实测原始数据留在本机。

## 0.64.1 服务端内存与隔离预览

[内存实验指南](MEMORY.md) 说明预览副本、JVM 配置、多组长测与恢复。工作文件在 `mc-tools/servers/observer`。此目录保存对应源码和测试。没有图形客户端时可以运行离线测试。

```sh
for f in lab.py clocktrace.py main.py memory.html memory_lab.py memory_report.py MEMORY.md test_memory.py probe/JfrMemory.java
do
    cmp "observer-adapter/$f" "../servers/observer/$f" || exit 1
done
python3 -m unittest discover -s ../servers/observer -p 'test_memory.py'
```

## 0.66.1 客户端对照

[客户端 JVM 对照](../docs/CLIENT-JVM.md)记录了专用端的启动方法和离线复算步骤。除本目录的服务端计时适配外，还需同步以下文件。客户端对照沿用完整工作区的 `review`、`stalls`、`frames` 和 Observer 采集模组。

工作区入口对 `client-study` 使用 `os.execv`，让采集程序处理 Ctrl+C 并完成 JVM 归档。若外部工作区的旧入口仍用 `subprocess.run` 启动，长测请直接运行 `python3 ../servers/observer/main.py client-study`。另一个终端可加 `--status 批次编号` 查询进度。

```sh
for f in client.py client.ps1 client_jvm.py client_study.py client_report.py client-study.html safepoint.py probe/ClientFlight.java test_client_jvm.py test_client_study.py main.py sampling.py
do
    cmp "observer-adapter/$f" "../servers/observer/$f" || exit 1
done
python3 -m unittest discover -s ../servers/observer -p 'test_client*.py'
```

### 服务端分配与后台长测

使用 [jobs](../docs/JOBS.md) 管理跨进程暂停和续测，通过 [allocation-report](../docs/ALLOCATION.md) 复盘已封存的服务端分配。客户端与隔离服务端可分别设置 JVM 对照组。沿用历史计划时，未指定服务端的批次采用 default。

### 0.68.1 内存页与标记成本

[内存页诊断与五组对照](../docs/PAGES.md)使用新的 `allocation_pages.py` 和 `probe/AllocationSites.java` 解析旧封存。独立的 `marker_study.py` 需要同一版控制包和计时探针。同步时包含新增文件，并保留工作区自己的入口说明。

```bash
for f in $(git ls-files observer-adapter | grep -v README.md)
do
    cmp "$f" "../servers/observer/${f#observer-adapter/}" || exit 1
done
python3 -m unittest discover -s ../servers/observer -p 'test_allocation*.py'
python3 -m unittest discover -s ../servers/observer -p 'test_marker_study.py'
```

若工作区入口尚未转交中断信号，可直接运行 `python3 ../servers/observer/main.py marker-study --help` 查看独立入口。

### 0.69.1 系统 I/O 与窗口呈现

[采样、复算和字段](../docs/IO.md)涵盖 Linux 服务端进程读写、系统压力以及 Windows 专用客户端的窗口状态与传输计数。可对同一组已封存的 client-study 调用 `io-report`。从引擎目录核对采样和报告源码。

```sh
for f in memory_lab.py client_study.py presentation.py allocation_report.py main.py io_report.py io-report.html test_io_report.py
do
    cmp "observer-adapter/$f" "../servers/observer/$f" || exit 1
done
python3 -B -m unittest discover -s ../servers/observer -p test_io_report.py
```

## 0.73.1　从写包到客户端画帧

已有原始记录可以直接离线复核。命令从 Minecraft 工作区根目录运行。报告会保留旧告警和各次复测，重复传入同一轮编号会报错。

```sh
python3 mc-tools/mc.py server lab transport-report mc-tools/.research/network-review \
    mc-tools/particle-engine/dist/studies/edge73/practice/profile.zip \
    mc-tools/particle-engine/dist/studies/edge73/practice/recheck.zip
```

打开结果目录的 `index.html`，或把 `transport.json` 交给 Studio。也能一次传入多组 ZIP 与单独的 `live-N/raw.json`。归档会逐轮检查收包、请求和精确回放序列。输出只保留逐轮统计与异常前后各三刻的定位窗口，原始收据不改动。

### 现场取证

使用带 `--timing` 的专用实验服、离线构建环境与单个 Windows Observer。以下步骤从已关闭的专用客户端开始。游戏端模组必须重新构建并重启一次。未关闭的客户端仍使用旧版模组。

```sh
python3 mc-tools/mc.py server lab build-mod
MCFX_TRANSPORT=1 python3 mc-tools/mc.py server lab client --client-jvm default
MCFX_TRANSPORT=1 python3 mc-tools/mc.py server lab profile \
    mc-tools/particle-engine/dist/thin73-1.21.8.zip \
    --timing --views side --aim 3.15 --tail 80 --runs 2 --avoid-save --quiet-builds --compact
```

- 客户端启动时的开关令 Windows 独立心跳进程每秒读取一次供电状态。运行采样时的开关只对实时联网播放启用 Netty 探针。续测必须沿用原开关。普通出片无需启用，精确模式继续使用原始流程。
- 每 25 毫秒在本客户端已有连接的事件循环中执行一次短任务，记录相对时刻、线程 CPU 增量和待执行任务数。退让后从当前时刻重排，不集中补跑。每轮最多保留 8,192 行内存样本，结束后写入该轮 `raw.json`。观察期内不读取网络内容、不写任务日志。Windows 电源日志最多保留两段，单段约 90 KiB。
- 供电状态取值为交流电、电池、期间切换和未知。数据缺失、事件循环换线程或丢样时，相关指标会标成缺测，不能据此排除停顿。接入后可能改变调度，精确评估开销时请另录关闭探针的同条件对照。

### 判读

每列只对同一时钟的相邻标记作差。跨列比较反映等待时间的变化。服务端包括推进、入队、写入与完成回调，客户端包括网络回调、游戏线程处理与呈现。排队毫秒数单独表示当前标记从网络回调到游戏线程的时间。回调发生时的待处理标记数包含刚到的一枚，和 Netty 待执行任务数代表不同的队列。两者都不能说明 TCP 等待字节数。

游戏线程相邻间隔超过 100 ms 或画帧超过 50 ms 会保留异常窗口。同一刻内的多次长帧合并展示，计数仍按帧累计。检查客户端网络回调时应同时看事件循环心跳、独立 Windows 心跳、JVM 心跳和 GC。完成回调与客户端网络回调之间仍包含系统调度与传输，不能由相邻间隔推出单向时延、丢包或某个特定进程阻塞。事件循环任务本身也可能唤醒空闲线程。

## 0.73　同一作品的无光影与光影对照

默认保留无光影客户端。需要第二套画面时，在 WSL 命令前加 `MCFX_SHADER=complementary`，客户端固定使用 Complementary Reimagined r5.10.1、Iris 1.9.6 和 Sodium 0.7.2。只支持 1.21.8 Fabric。每条接触光影客户端的命令都要带上这个变量，包括启动、进服、采集和续测。留空或取消变量即可选回原配置。

在工作区根目录执行下面的示例。先准备好「墨境 · 回锋」的发布包，并正常退出已运行的专用观察窗口。请保留普通玩家的游戏窗口。

```bash
pack=mc-tools/particle-engine/dist/hui73-1.21.8.zip
unset MCFX_SHADER
python3 mc-tools/mc.py server lab client --client-jvm default
python3 mc-tools/mc.py server lab profile "$pack" --views front,side --lighting studio \
  --aim 3.15 --ticks 155,165,175 --tail 80 --runs 1
```

等第一批采集完成，记下输出目录，正常退出无光影的专用窗口。两套实例共用本机端口 38271 和 38272，须逐个运行。`server lab stop` 只管理实验服。切换时保持窗口尺寸、光照、机位、JVM 配置、数据包和采样刻一致。

```bash
MCFX_SHADER=complementary python3 mc-tools/mc.py server lab client --client-jvm default
MCFX_SHADER=complementary python3 mc-tools/mc.py server lab profile "$pack" \
  --views front,side --lighting studio --aim 3.15 --ticks 155,165,175 --tail 80 --runs 1
```

分别打开两批输出目录的 `index.html`，先比对同一刻的笔尖和留白，再看实时播放数据。精确截图与实时性能分轮采集。首次载入光影会编译着色器，启动检查最多等待约 240 秒。进服后查看光影实例的 `logs\latest.log`，核实 `Using shaderpack: ComplementaryReimagined_r5.10.1.zip` 和 `Creating pipeline for dimension minecraft:overworld`，并检查后续错误与回退情况。保留警告记录。

| 配置 | Windows 专用游戏目录 | WSL 凭据目录 |
|---|---|---|
| 无光影 | `%LOCALAPPDATA%\MCFX-Observer\1.21.8` | `mc-tools/.research/observer-1.21.8/` |
| 光影 | `%LOCALAPPDATA%\MCFX-Observer\1.21.8-complementary` | `mc-tools/.research/observer-1.21.8/complementary/` |

两套客户端各用自己的 PID、配置、日志、MC-Inspector 凭据和采样令牌。提示凭据不匹配时，先核对当前窗口与环境变量，勿复制或公开这些文件。首次使用光影时会从 Modrinth 下载三个组件，缓存和校验值见 [shaders.py](shaders.py)。每次启动前检查 SHA-512，复制到 Windows 时再检查 SHA-256。HMCL 只提供游戏库和资源，普通游戏目录与原版 Observer 都不会安装这些组件。

新的光影批次在 `plan.json` 中记录 `"renderer": "complementary"`。续测须沿用该配置，旧版缺少此字段的计划按无光影处理。离线报告和只读进度查询可跨配置使用。

## 0.75 后台异常窗口

`jobs incidents <批次编号>` 会按摘要校验并列出已结束轮次的收包停顿与长帧。配套的 `incidents.py` 保留异常前后 40 刻的数值和原始数据摘要，独立于封存目录。详见[后台任务说明](../docs/JOBS.md)。

## 0.77.1 · 播放隔离

[实验与复算说明](../docs/ISOLATION.md) 对应 `isolation.py`、`isolation_report.py`、`isolation.html` 和 `test_isolation.py`。配套主工具在 `mc-tools/mc.py` 中对 `server lab isolate` 使用和 `client-study` 一样的进程接管方式，让 Ctrl+C 能等到双端归档。复制时同步这里的主入口、客户端、分组采样和呈现监视文件，保持两个新实验目录与常用场地分开。

## 0.78 · 复现实机对照

在引擎目录先生成八个独立数据包。下面两条命令只打印采集计划，便于人在启动前核对，也便于 Agent 逐组执行。`environment` 列出专用预览环境，`jobs` 依次列出作品、练习和风竹对照的参数数组。输出不包含机器路径和进程号。

```bash
python3 -B examples/snow78_report.py --plan complementary
python3 -B examples/snow78_report.py --plan vanilla
```

1. 按 [Observer 环境说明](../docs/ISOLATION.md)准备两种独立客户端。预览服使用默认 JVM、主线程计时和 `studio` 布光。一次只开一个客户端，确保身份为 `MCFXObserver`，使用全部粒子、1280 × 720、120 帧上限，关闭垂直同步。核对光影实际加载记录，保留原始版本与警告。
2. 在对应环境中连接客户端后按顺序执行三个 `argv`。`leap` 是芦雪和一穗，`practice` 是三个基础练习，`rush` 是风竹三版。一次执行保存一个独立批次，先保留控制台返回的目录，再检查 `profile-status`。中断后在同一渲染配置下用 `profile --resume 批次目录`。切换渲染器时先退出原先的专用客户端。
3. 光影只采六个共有瞬间，四个机位共 192 张。原版同机位共 924 张，另有 32 轮实时首测。复测按告警机位交替顺序，保留首测和每轮原始收据。每件作品末尾均留 80 刻消散。两段影片分别由 `examples/wings_film.py snow78-shader` 和 `examples/wings_film.py snow78` 在独立环境中分段采集，目标为新档案目录。已封存的影片请保留。
4. `--plan` 只描述两套定格和原版首测，影片、异常复测和整理档案分开执行。复核已有档案见[艺术创作验收](../docs/ART-ACCEPTANCE.md)。报告按每一刻核对发包、客户端请求、机位和数据包指纹。恢复原始数据包、布光和选中作品后，再确认主实验服存档未发生变化。

## 0.78.1 · 多人投递和图形端计量

多实例的四连接测量可独立运行，入口为 [audience.py](../tests/audience.py)。图形客户端的另一组测量使用专用实验服的 `profile --delivery --runs 2`。在工作区同步 `main.py`、`sampling.py`、`checkpoint.py`、`transport_report.py`、`dispatch_table.py` 及配套测试。将 `DeliveryMeter.java`、`Session.java`、`Observer.java`、`FrameMeter.java` 和传输探针放在完整 Observer 模组的同包目录，再通过工作区的构建任务重编。此处归档了改动过的文件，单独目录无法替代完整模组。

统计以粒子协议消息为单位，包括 Minecraft 的长度和压缩信息。只有实测字节与粒子包能逐个配对时才给出完整结果。不能从包数直接推算所有粒子的传输成本。客户端「生成耗时」在游戏线程的生成调用处计时，其余画面合成时间另看帧时。原版发布包不需要这些探针。

[测量条件、重放方式与警告记录](../docs/VANILLA.md) · [封存摘要](../docs/playback-0781.json)

## 0.79 · 复核霜菊、练习与芦雪三版

在引擎目录执行以下命令核对计划。它们只打印参数，不启动游戏。

```sh
python3 -B examples/frost79_report.py --plan vanilla
python3 -B examples/frost79_report.py --plan complementary
```

沿用上面的独立客户端和四机位流程。三组依次为霜菊与一瓣、三件练习、芦雪三版。实机近景的第 181 刻适合比较花心、瓣尖和霜色过渡。原版实时首测之外，芦雪三个版本的正面和俯视各复测两轮，再追加两轮。影片使用独立录制批次。

查告警时同时读[实时峰值和前后采样](../docs/playback-0790.json)与[验收表](../docs/ART-ACCEPTANCE.md)。客户端可能在相邻两次采样之间处理多个服务端标记。缺少同刻采样时，应保留前后两次实际读数，将该刻的在场量标为未知。

## 0.79.1 与 0.80 · 播放时窗、服务端阶段与画面对照

从工作区根执行 `python3 mc-tools/mc.py server lab incident-report 采集包.zip --out 新报告.json`，可以一次列出多个原版实时归档。Studio 的「预算」可读取结果。新启动的隔离实验服设 `MCFX_PHASES=1` 并启用 `--timing` 才有八段计时。旧档没有的字段保持缺测。服务端、客户端和宿主时钟只在各自的时间线上求差。

在引擎目录查看实际机位、各组刻表与拍摄参数。

```sh
python3 -B examples/autumn80_report.py --plan vanilla
python3 -B examples/autumn80_report.py --plan complementary
```

两种渲染都使用同一份部署内容。以原版独立实时采集核对间隔和帧长。以同刻、同机位的画面观察「染秋」的渐变和霜菊 A/B/C 的变化。原版彩尘有随机性，不能拿单个像素判断两条发射命令是否相同。画廊提供逐刻命令核对和投影区域的背景对照。

[异常时间窗与测量边界](../docs/ANOMALY.md) · [八件作品](../examples/AUTUMN80.md) · [播放清单](../docs/playback-0800.json)

## 0.80.1 · 客户端帧同步

[分段定义与实验流程](../docs/PACING.md)。同步本目录中的客户端源码、两个新 Mixin 和注册表后，通过工作区的 `server lab build-mod` 重建。仅在 `server lab isolate --full-pack` 的专用配置中启用。`pacing.py` 保留逐帧事件轮询、交换调用、限帧和主线程任务的边界，`pacing.html` 是可离线阅读的报告模板。旧档案不推造缺失的时间戳。

## 0.81 · 枫灯、染秋和定向试色

在引擎根目录输出版本对应的机位与时刻清单。

```bash
python3 -B examples/lamp81_report.py --plan vanilla
python3 -B examples/lamp81_report.py --plan complementary
```

数据包均为 1.21.8 普通发射命令。光影和原版控制组使用相同的部署、光照、机位和历史长度。切换客户端后先确认实际渲染器。两次启动期间保留场地和原始选包，结束后检查归还结果。实时时间窗仅取原版独立播放。录影片段按刻拼接，不能用视频文件测掉帧。

MCP 的定向调色复拍另走 `appearance_retest`。专用环境须开启 `observer_optimize.py` 的采集权限，且由操作者确认指定的计划摘要。每个机位各拍两次原稿，中间拍一次候选。复验命令会检查发射表、镜头、每刻收包和图像摘要，再从逐帧原始截图重新计算色差。见 [操作步骤](../docs/MCP.md) 和 [八件作品](../examples/LAMP81.md)。

核对 `profile-status` 或续测时请使用控制台给出的完整绝对批次目录，沿用相同的 `MCFX_PREVIEW` 环境。跨目录调用不要把含 `..` 的相对路径直接交给检查器。遇到目录提示，先核对批次编号、原始目录和回滚状态。`verified` 已完整且 `pending` 为空时可以直接复用这一批。

## 0.85.1 · 客户端 GC 与宿主心跳

在 Windows 专用客户端启动前、原版实时采集时都设置 `MCFX_ISOLATED=1` 与 `MCFX_CLIENT_CLOCK=1`。隔离模式的宿主进程约每 10–16 毫秒记录一次唤醒间隔，每 200 毫秒成批追加，长间隔提前写入。最后一批可能缺失。普通玩家的启动参数和游戏目录均不需要更改。

- 每轮结束后才读取客户端 JVM 日志。以客户端 `diagnostics.startEpochMs` 对齐时间窗，核对 JVM 单调时钟与墙钟。在同一窗口内相差超过 4 毫秒时舍弃这批暂停时间戳。`clientClock.skewMs` 为空表示可用于估算偏移的采样不足。
- `clientGcMs` 表示相交的最长一次 GC 暂停。仅当相邻标记完整夹住该窗口，两端回收计数与累计毫秒数均没有增长，且边界附近未记录暂停时才填写 0。独立的安全点暂停仍保留在 `pauses`。一次 GC 与一次安全点可能是同一件事，不能相加。
- `hostGapMs` 只在心跳连续覆盖该窗口时报告最长间隔。`clockCoverage` 保留计数器差值、暂停编号和窗口内的心跳段数。缺测字段保持空值。系统线程调度、客户端长帧和收包延迟同时出现也不能直接确定因果。
- 以上规则只对新式实时回执生效，旧回执仍使用原有判读方式。光影实拍与逐刻定格供画面对照，不能用于评估正常播放性能。

在引擎目录运行离线回归和镜像核对。

```sh
for f in anomaly.py client.py client.ps1 frames.py safepoint.py test_anomaly.py
do
    cmp "observer-adapter/$f" "../servers/observer/$f" || exit 1
done
python3 -B -m unittest discover -s ../servers/observer -p test_anomaly.py
python3 -B -m unittest discover -s ../servers/observer -p test_frames.py
```
