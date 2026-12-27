# Observer 0.65.1 · 实验场地与服务端内存

从工作区根执行。专用客户端、原版 1.21.8 服务端和实验场地需要完成首次配置。诊断专用探针和 JVM 启动选项仅在本机生效。使用自己生成或确认来源的 ZIP。请勿将原始存档、日志、命令行和 JFR 随作品发布。

## 用当前作品单独启动

关闭空闲的专用服后，在同一个终端执行以下命令。第一次加入 `--fresh`。已有场地时使用 `start --timing --jvm default`。预览和常规实验服共用端口、tmux 会话和运行锁，一次运行一台。

```bash
d=mc-tools/particle-engine/dist
export MCFX_PREVIEW=1
python3 mc-tools/mc.py server lab start "$d/hua64-1.21.8.zip" --fresh --timing --jvm default
python3 mc-tools/mc.py server lab client
python3 mc-tools/mc.py server lab join --view detail --aim 3.15 --lighting studio
python3 mc-tools/mc.py server lab play
python3 mc-tools/mc.py server lab status
python3 mc-tools/mc.py server lab stop
unset MCFX_PREVIEW
```

`--fresh` 从已停止的专用服复制实验场地，跳过整份数据包目录和旧锁。新场地在 `mc-tools/.research/particle-preview-1.21.8`，只带选中的效果包和控制包。启动时核对控制包和 JVM 身份。不覆盖已有预览场地。后续使用同一个 `MCFX_PREVIEW=1` 终端执行原有的 `profile`、`profile-status` 或 `profile --resume`。常驻多个作品时仍可以选 `--deployment resident`。需要在原始部署中复测时，停止预览服、取消环境变量后再使用原流程。

## 从三分钟检查到一小时长测

在工作区根运行，先关闭空闲的专用实验服。直接使用已有的 Observer 专用观察客户端。此流程会独占实验服和工作区工具的构建锁。请在开始前完成编译。对照实验使用独立 JVM 和独立的世界副本，只有服务器参数发生变化。

```bash
d=mc-tools/particle-engine/dist
pack="$d/bin65-1.21.8.zip"
python3 mc-tools/mc.py server lab memory "$pack" --matrix clean:default,clean:defer --level quick --view detail
python3 mc-tools/mc.py server lab memory "$pack" --matrix clean:defer,clean:default --level standard --view detail
python3 mc-tools/mc.py server lab memory "$pack" --jvm default --level long --view detail
```

| 档位 | 目标分钟数 | 每轮 240 刻作品与 80 刻尾段，单作品实时轮数 |
|---|---:|---:|
| quick | 3 | 12 |
| standard | 15 | 57 |
| long | 30 | 113 |
| hour | 60 | 225 |

每种配置单独达到目标时长。观察同一批作品时，各组包内命令、逐刻基准、机位、灯光和尾段需一致。测试日程允许时再调换顺序复测。收包数量超预期、粒子驱逐、残留、主线程探针丢记录、进程切换、JFR 覆盖不全都会导致校验失败。发生超限但凭证完整时，照实记录告警，复测不会替换首测。首次运行产生的批次目录会显示在终端。

### 同一作品的导出与重载成本

先按引擎仓库的 `docs/COMPACT.md` 以相同源文件和命名空间构建两个可信的单包。下面的 `normal`、`compact` 分别设为实际 ZIP 路径。原包和轻量包各运行单包常驻和逐轮强制重载两种模式。

```bash
python3 mc-tools/mc.py server lab memory "$normal" --matrix clean:default,reload:default --level quick --view detail
python3 mc-tools/mc.py server lab memory "$compact" --matrix reload:default,clean:default --level quick --view detail
```

这种安排避免在同一世界同时注册两次同名作品。`reload` 仅接受一个包。启动和逐刻校准与纯净单包实验一致，随后在每轮实时播放之前强制重新加载同一份包。对照页将各轮重载时长与开播前初始换包耗时分别统计。若后续播放变快，仍需确认开播准备时间和内存代价是否合理。

## 多配置连续播放

`memory` 自行使用独立副本。请先停止专用服并取消 `MCFX_PREVIEW`。每轮含尾段至少 100 刻。单次可以放 1 至 3 个独立的非循环效果，每个命名空间必须不同。首次启动 Windows 观察客户端可能需要额外时间。

```bash
d=mc-tools/particle-engine/dist
python3 mc-tools/mc.py server lab memory "$d/pour_b-1.21.8.zip" "$d/hua64-1.21.8.zip" \
  --matrix existing:default,clean:default,clean:latency,clean:generational \
  --view detail --minutes 5 --tail 80
```

- `clean` 在 JVM 启动前装入本次所选的包。多包通过校验后组合常驻，保留各自原函数。
- `existing` 在副本里先按原服选择装载原始 `mcfx.zip`，再换成本次作品。其它额外数据包不会被复制。两组可以比较开播前的部署历史。
- 每组重新启动一个 JVM。在同一台实验服上按正逆序交替播放。达到指定总时长时补齐当前一组，因此每件作品的播放次数相等。时长使用含尾段的刻数除以 20，不含准备、逐刻校准、复位和等待存档的时间。通常实耗更长。
- `--minutes` 接受 1 到 60 分钟，默认 5 分钟。与 `--level` 互斥。单独测量可以直接指定 `--mode clean --jvm latency`。比较时应保持客户端、相机、输入包、时长、存档策略等其它条件一致，交换顺序并多轮复测。

| 配置 | 初始堆 / 上限 MiB | 用途 |
|---|---|---|
| default | 512 / 3072 | 当前默认值 |
| defer | 512 / 3072 | 在 default 上只加 `-XX:-ClassUnloadingWithConcurrentMark`，对照类卸载策略 |
| warm | 1536 / 3072 | 较大初始堆 |
| fixed | 3072 / 3072 | 固定大小 |
| pretouch | 3072 / 3072 | G1，启动时预触碰堆内存 |
| latency | 512 / 3072 | G1，暂停目标 40 ms |
| zgc | 3072 / 3072 | Java 21 普通 ZGC |
| generational | 512 / 3072 | Java 21 显式启用分代 ZGC |

`defer` 用于检查并发标记周期中的类卸载和清理开销，完整回收仍可能执行相关工作。重点检查开播前完整回收、首末轮间完整回收、元空间和长时间内存变化。保持个人客户端和日常服务器的参数不变。

暂停目标不保证每次回收都满足。固定堆、预触碰或低延迟收集器会改变可用内存和启动负担，使用前确认设备余量。只改变本次专用服务进程，不修改系统、个人启动器、第三方服务器和数据包。

## 中断与复查

首次运行会打印位于 `mc-tools/.research/particle-lab-1.21.8/memory` 下的本地批次目录。以下命令中的目录请替换为本次实际输出。

```bash
python3 mc-tools/mc.py server lab memory --resume <批次目录>
python3 mc-tools/servers/observer/memory_report.py <单组目录>
```

启动环境、计时配置、源包快照、实时回执、逐刻基准和 JFR 均须匹配。已完成的组只复核，不重播。未完成组保留中断记录，从新的 JVM 重测全组，以免把两段独立进程拼成一次连续运行。每组结束后停服并清理成功副本。观察客户端独立运行，可继续用于下一组。

用浏览器打开批次目录的 `index.html`，在各组之间切换并选择告警轮次。批次的 `summary.json` 也可由 Studio 读取。每组的 `summary.json` 另存服务端暂停、客户端长帧、逐刻计数、Linux 系统负担和采样窗口。关键口径如下。

- 标记间隔超过 100 ms、客户端帧耗时超过 50 ms 分别计数。一帧可能收到多刻，`clientOverlap` 按帧与收包时间窗的交集匹配。
- `mcfx-gc.log` 与 `mcfx-clock.tsv` 使用 JVM uptime 锚点。JFR 使用本进程墙钟锚点，必须覆盖每一轮。当服务器 JFR 无法覆盖，工具会拒绝给出完整结论。
- `mcfx-memory.log` 另记回收子阶段和 CPU 时间。并行工作线程取单个阶段最大耗时，不累加。不同类型的 GC 次数不可直接比较。零次回收只说明这段播放没有覆盖对应样本。
- 逐次告警中的 `concurrent` 只列与目标服务刻重合最多的并发阶段。起止使用 JVM uptime，存在约毫秒级的对齐误差。并发阶段与游戏同时运行，不能将重合时长直接计作停顿。`jitEvents` 只统计 JFR 命中该刻的编译事件。ZGC 分配等待使用 `jdk.ZAllocationStall`，与进程全局暂停分开统计。
- `sampleWeightBytes` 根据 JFR 分配采样的权重估算。命令解析栈、Netty、探针、其它和缺失栈分别列示。`before` 包含 JVM 启动、命令加载、进服和首轮开始前的其它活动。此值不能代表存活对象大小或归因单次停顿。
- `host.jsonl` 从服务端就绪起，每约 500 ms 记录一次 Linux 进程 RSS、换出、缺页、CPU 时间和全系统压力累计值。Windows 客户端帧单独测量。系统压力并不指向某个进程，虚拟内存映射也可能影响不同收集器的 RSS 口径。


## 复算旧记录与查看单刻栈

采样结束后再运行分析，避免分析占用的 CPU 和磁盘影响实测。单组目录包含 `plan.json`、`lab.jfr`、`mcfx-memory.log` 与每一轮的实时回执。矩阵输出中，选择有 `completed.json` 的 `attempt-000` 或相应续测目录。以下命令使用工作区保存的 0.64.1 原始记录，路径仅适用于留有这些记录的工作区。

```bash
data=mc-tools/particle-engine/dist/studies/memory
reader=mc-tools/servers/observer/memory_report.py
python3 "$reader" --compare mc-tools/.research/memory-review "$data/endurance" "$data/generational"
python3 "$reader" --inspect 6:146 "$data/generational"
```

- `--compare` 完整复核并只写入指定的新目录，保留原始采集、历史摘要及原始告警。目录已存在或同组重复输入时拒绝覆盖。结果包含便携版 `summary.json` 和离线 `index.html`。向 Studio 导入摘要时使用该目录下的文件。原来的 `python3 "$reader" <单组目录>` 会更新单组的本地摘要，只对需更新的记录使用。
- `--inspect 6:146` 表示第六轮第 146 刻，轮号从 1 开始，刻号从 0 开始。程序核对 PID、对时锚点、原始回执和 JFR 覆盖，输出主线程时间、并发回收、主机和线程调度采样。在本机显示 JFR 中服务端主线程的 Java 方法名。栈按事件起始时刻分为当刻、之前和之后各一秒。执行与本地方法样本数单独统计，分配等其他事件也可能带栈。`firstOffsetMs` 表示该栈首次出现距本刻开始的时间。若当刻没有样本，不能用附近的栈补全。系统压力和调度累计量取包围该刻的前后采样，实际区间更大，不能逐项从刻耗时扣除。
- 0.65.1 长测将服务端 JFR 的滚动上限设为 3 小时、256 MiB。达到上限可能覆盖早期记录，此时报告会拒绝将该组计作完整结果。原有非长测的 JFR 窗口仍是 2 分钟。普通数据包运行不启用这些诊断。

### 单独复核意外中断前的完整轮次

长测被中断且已独立封存时，可将中断前的连续记录用于定位。需要在服务端进程尚在时核验服务身份与原包、封存覆盖相关轮次的 JFR，停服后保留各时钟、日志、回执及 `interrupted.json`。后者的 `plays` 记录实际完成并生成 `checked.json` 的连续轮数。不得改写原始计划或伪造 `completed.json`。封存凭证不能替代逐轮校验。

```bash
python3 mc-tools/servers/observer/memory_report.py --interrupted mc-tools/.research/memory-prefix "$attempt"
```

长测在专用实验副本内先尝试保存 `mcfx-session.jfr`，并让 JVM 在正常退出时另存 `mcfx-exit.jfr`。收尾会检查录制块边界、时钟进程号和回收日志，保留两份原始文件，`lab.jfr` 链接到优先选用的完整录制，`archive.json` 记录名称和摘要。归档失败会保留现场，完整的 JFR 时段覆盖仍由报告逐轮检查。客户端中断而服务端可正常关闭时，采集程序会为已完成的部分生成中断凭证。断电或进程被强制杀死时，无法保证存在退出录制。

此命令只接受一个中断组及全新输出目录。它检查从第 1 轮开始的全部完整回执、原包摘要、JFR 与主机采样，拒绝轮次缺失、收尾不全或同时被标为完整的组。单独报告标明实际完成和计划轮数，使用 schema 2，不能并入完整实验的 Studio 对照表。重新采集时仍需在新的服务端进程中完成整个组。

### 解读稳定性指标

1. **每小时告警**分别按超过 100 ms 的收包间隔和超过 50 ms 的客户端帧数计算，分母为本组包含尾段的实测刻数除以 20。短时间折算用于对照，保留原始次数和时长。追赶是超限间隔结束后的 20 ms 内额外处理的标记数，取所有超限窗口中的最大值。没有超限时为 0。单帧内处理的最大刻数独立统计。
2. **服务端暂停**分别读取 JFR 和详细 GC 日志。G1 的一次标记周期可能包括相同编号的 Remark 和 Cleanup，两段独立核对。类卸载与其内部的清理工作、对象搬迁与其中单工作线程最长复制时间各有包含关系。详细报告中的峰值取各播放窗口内出现的暂停，最大值可能来自不同轮。每次收包告警只关联与相邻两次服务端写入完成之间重叠的暂停。附近卸载类数按 JFR 最靠近暂停末尾的前后采样计算，采样间隔超过 3 秒时留空。时间重合只表示排查线索。
3. **内存趋势**中，进程常驻内存按 Linux 单调时钟取首轮开始、各轮结束时最近的先前记录。堆和元空间使用 JFR 回收后的样本，趋势图中的点是每轮内最后一次回收后的占用。首末差值取第一轮开始至末轮结束之间的首尾两个样本，可能包含轮间重载和等待。采样不足显示缺测。Full GC 单独区分开播前、首轮至末轮总计以及播放窗口内的次数。
4. **采集开销**展示实时窗口内归入探针调用栈的对象分配采样权重及比例。它无法直接反映 CPU 用时、JFR 开销或存活堆大小。检查采集干扰时，用独立副本、同一原包和相同机位，分别比较普通 Observer、仅启用 `--timing`、同时启用 `--timing --jfr` 的收包记录。所有重启之间保留对照，正式作品采集单独进行。
5. **每个包的 `countsSha256`** 取逐刻实际收到的粒子包数和请求量序列，包含尾段。相同指纹说明本次逐刻计数相同。参数、位置和顺序的等价性仍需要编译器展开对照验证。脱敏报告不嵌入原始 JVM 栈、命令行、用户名或本地目录。
