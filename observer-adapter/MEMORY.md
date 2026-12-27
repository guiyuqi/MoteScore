# Observer 0.64.1 · 实验场地与服务端内存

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
- `--minutes` 接受 1 到 30 分钟，默认 5 分钟。单独测量可以直接指定 `--mode clean --jvm latency`。比较时应保持客户端、相机、输入包、时长、存档策略等其它条件一致，交换顺序并多轮复测。

| 配置 | 初始堆 / 上限 MiB | 用途 |
|---|---|---|
| default | 512 / 3072 | 当前默认值 |
| warm | 1536 / 3072 | 较大初始堆 |
| fixed | 3072 / 3072 | 固定大小 |
| pretouch | 3072 / 3072 | G1，启动时预触碰堆内存 |
| latency | 512 / 3072 | G1，暂停目标 40 ms |
| zgc | 3072 / 3072 | Java 21 普通 ZGC |
| generational | 512 / 3072 | Java 21 显式启用分代 ZGC |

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
