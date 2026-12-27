# 0.66.1 · Observer 客户端 JVM 对照

用于区分客户端长帧、收包间隔和 JVM 暂停。普通 Observer 仍使用原启动配置。实验参数只传给独立 Windows 观察客户端，不写入玩家启动器、正式世界或导出的作品。

## 运行一组对照

先完成 [Observer 的首次配置](../../servers/observer/README.md)，确认 Windows JDK 有 `javaw.exe` 和同目录的 `jcmd.exe`。停止空闲的专用实验服，关闭专用观察窗口，退出预览模式。以下命令从工作区根执行。实验会复制场地，启动临时专用服，把两个包常驻在一起，每组重新启动一次观察客户端。

准备两个不同命名空间、时长相等的 1.21.8 独立作品 ZIP。对照包的粒子命令数必须为零。这里用 240 刻的「水镜 · 流灯」和同长度空场，假设已构建 Linux 命令行程序和作品。

```bash
unset MCFX_PREVIEW
blank=mc-tools/.research/client-control/p0.zip
pack=mc-tools/particle-engine/dist/deng66-1.21.8.zip
PYTHONPATH=mc-tools/servers/observer python3 - <<'PY'
from pathlib import Path
from clock_controls import create
create(Path("mc-tools/.research/particle-target/release/mcfx"),
       Path("mc-tools/.research/client-control"), ticks=240, counts=[0])
PY

python3 mc-tools/mc.py server lab client-study --blank "$blank" --pack "$pack" \
  --matrix default,warm,fixed,latency,defer,generational,default-light \
  --minutes 2 --view front --aim 3.15 --tail 80
```

| 参数 | 初始堆 MiB | 变化 |
|---|---:|---|
| `default` | 512 | G1 基准 |
| `warm` | 1024 | 增大初始堆 |
| `fixed` | 2560 | 初始堆与最大堆相同 |
| `latency` | 512 | G1 以 40 ms 为暂停目标，仍可能超过目标 |
| `defer` | 512 | 关闭 G1 并发标记周期中的类卸载，关注元空间增长与后续完整回收 |
| `generational` | 1024 | 分代 ZGC，启动前探测支持情况，不支持时移除此项 |

各组最大堆均为 2560 MiB。任一组名加 `-light` 会关闭详细阶段日志与 JFR，保留基础 GC 和安全点日志。用同一配置的两档观察采集开销。实验启动时记录进程号、启动时间、本次随机标识、JDK 版本和实际生效的 JVM 参数。退出时重新核验进程身份，向专用窗口发送正常关闭请求。

每组先跑两份逐刻基准和一轮预热，再按空场、只收包、录制、本地重放、正常播放两次、只收包、空场的顺序重复。只收包时跳过建粒，录制时同步保存各刻粒子包，本地重放按每 50 ms 一批调用原版处理器。客户端保持联网，重放仍受其他后台工作影响。预热单独统计。

`--minutes` 为每组 1 至 60 分钟的目标播放量，按完整周期向上取整，不含启动、预热和轮间准备。240 刻加 80 刻余辉时，八轮约 128 秒。复核异常时可反转组序，或加 `--full` 单独长测正常播放。

```bash
python3 mc-tools/mc.py server lab client-study --blank "$blank" --pack "$pack" \
  --matrix warm,default --minutes 30 --full --view front --aim 3.15 --tail 80
```

## 中断与复算

记下控制台打印的批次编号。可在第二个终端运行下面的第一条查询，替换成实际编号。每个进程单独列出正式完成轮数、最后一轮最长帧与检查时间。查询只读取已写完的检查记录，不连接游戏。刚入场时，逐刻基准和预热可能持续一两分钟。进度不变时请同时核对最后检查时间和原控制台日志。

按一次 Ctrl+C 后等待当前轮结束、专用客户端关闭、服务端日志保存。中途停电或直接关闭终端后，先确认上次专用服和客户端已退出。续测只传编号，跳过已封存的完整组。未完成组从新的 JVM 开始，不把不同进程的轮次拼接到一起。等采集结束后再离线复算，以免分析进程影响实验。

```bash
batch=20261227-123659-968327
python3 mc-tools/mc.py server lab client-study --status "$batch"
python3 mc-tools/mc.py server lab client-study --resume "$batch"
python3 mc-tools/mc.py server lab client-report "$batch" \
  --out "mc-tools/.research/client-reports/$batch"
```

打开输出目录的 `index.html`，或读取 `summary.json`。支持一次传入多个批次编号。先核对常驻包、机位、分辨率和 JDK，再比较同一模式、近似时长的样本。原始数据位于 `mc-tools/.research/particle-lab-1.21.8/client-studies/<批次>`。其中 JFR 可能含本机进程信息，仅在本机保留。

## 如何读数

- 先分开查看超过 50 ms 的帧和超过 100 ms 的刻标记间隔。帧间隔取连续两次渲染入口之差。刻标记到达慢时，画面仍可能持续刷新。结合[帧诊断](FRAMES.md)和[分阶段计时](CLOCK.md)判断发生在哪个环节。
- 每轮按客户端墙钟与 GC 日志对齐，平稳轮次也保留。报告取时间交集最大的事件，覆盖异常窗口至少一半时标注主要同期暂停。毫秒级时间对齐有边界误差，重合本身不能证明因果。服务端和客户端各用自己的单调钟，跨进程只比较对应间隔。
- G1 的 Remark 和 Cleanup 可以共用一个 GC 编号。按暂停时段分别匹配。安全点、GC、JFR 子阶段和并行工作线程的时长可能嵌套，不能相加。类卸载阶段耗时和实际卸载的类数应分开看。
- JFR 的分配热点是带权抽样，代表估计分配量。查看回收后的堆和元空间趋势时，结合完整回收和长测结果。线程次数是整段录制的采样频次，不能直接换算为某一帧的 CPU 时间。短测未复现的告警仍需保留。

## 单次播放使用指定配置

只想观察作品时，可以在专用客户端关闭的情况下指定一组参数。例如 `python3 mc-tools/mc.py server lab client --client-jvm generational` 会检查 Windows JDK 是否支持分代 ZGC，启动后核实实际参数。此模式沿用普通观察的轮转日志，不产生实验 JFR。已有观察窗口时会保留原进程并提示冲突。退出窗口后重新运行不带选项的 `client` 即可恢复原配置。普通原版玩家无需做上述设置。

## 「水镜 · 流灯」实测

[九组离线报告](../dist/studies/client67/index.html) · [长帧、收包和中断记录](playback-0661.json)

Java 版 1.21.8，Windows 专用客户端 JDK 21.0.8，1280 × 720，固定正面。各组使用相同的空场、0.66 原始流灯包、灯光和机位。每次正常播放 240 刻，尾段观察 80 刻。测试采用常驻包并避开预计自动存档窗口。服务端使用默认 G1。以下共 282 轮、530,270 帧，未计预热。

| 客户端配置 | 轮数 | 最长帧 ms | 超过 50 ms 的帧 | 最大 GC 暂停 ms | 超过 100 ms 的收包间隔 |
|---|---:|---:|---:|---:|---:|
| default | 8 | 49.894 | 0 | 15.196 | 0 |
| warm | 8 | 138.191 | 1 | 127.155 | 3 |
| fixed | 8 | 78.369 | 1 | 67.667 | 1 |
| latency | 8 | 15.715 | 0 | 10.569 | 1 |
| defer | 8 | 16.296 | 0 | 5.125 | 0 |
| generational | 8 | 12.535 | 0 | 0.037 | 2 |
| default-light | 8 | 20.787 | 0 | 10.040 | 0 |
| 分代 ZGC 连播 | 113 | 31.401 | 0 | 0.130 | 10 |
| 默认 G1 连播 | 113 | 36.297 | 0 | 23.325 | 14 |

**两次客户端长帧**都出现在混合短测的正常播放中。warm 第 5 轮第 108 刻，138.191 ms 长帧与 127.155 ms 的 Remark 重合。类卸载阶段占 125.772 ms，其中清理阶段占 119.151 ms。fixed 第 6 轮第 131 刻，78.369 ms 长帧与 67.667 ms 的混合回收重合。单纯扩大初始堆仍会出现长帧。默认组的 49.894 ms 帧未与 GC 重合。

**连续播放**中两组均未再现超限帧，收包告警仍有 24 次。按各自 JVM 的时间轴单独核对，24 次均无覆盖至少半个延迟窗口的客户端 GC。16 次有服务端 GC 重合时长达到相应收包间隔的一半。最长一次发生于默认 G1 第 55 轮第 50 刻，收包间隔 728.616 ms，服务端对应写包完成窗口中有 613.981 ms 与回收重合。仍需查明其余延迟。分代 ZGC 预热时另有一次收包告警。

**中途暂停**时第一组已封存，默认 G1 留下 97 轮、182,997 帧和 3 次收包告警，最长间隔 260.894 ms。续测保留第一组，在同配置的新隔离服上重跑第二组。两组使用不同的服务端进程，不能把收包差异归因于更换客户端 GC。原 97 轮的记录单列在 `interrupted` 下。再次对已完成批次执行续测会跳过两组。

**使用建议**。保持普通观察端的默认设置。分代 ZGC 在这次长测中的暂停更短，堆采样峰值为 2,272 MiB，默认 G1 为 493.3 MiB。需要对照时可单次选用分代 ZGC。堆占用不等于进程总内存，每种配置仅一次完整长测，结果不代表其他硬件、地图或模组的表现。
