# Observer 后台长测与异常留档

在 WSL 内从 Minecraft 工作区根目录操作。准备受信任的 1.21.8 作品包，退出预览模式，停止空闲的专用实验服。运行前完成编译。开始采集后，Observer 会独占工作区的构建锁和实验服。后台模式仍需要图形客户端。

## 找回一次停顿

从 0.75 起，通过 `jobs start` 运行的客户端与服务端实验会在每轮校验完成后检查异常。在进度页查看本批次的异常窗口，或在工作区根目录核对清单。将下方编号换成启动命令返回的 `job`。

```bash
python3 mc-tools/mc.py server lab jobs incidents 20261227-155929-930808
```

- 相邻收包标记间隔 **大于 100 ms** 或呈现帧间隔 **大于 50 ms** 时记录。客户端本地回放没有网络传输，只检查长帧。标记间隔可以包含服务端慢刻和客户端调度延迟，不能单凭它认定网络故障。
- 每个有异常的轮次生成一份 `incidents/<摘要>.json`。事件列出类型、刻和毫秒数，`ranges` 合并相邻的前后 40 刻窗口，左闭右开。记录只摘取采集到的时钟、帧、粒子存量和主机负载等数值，同时保留任务代次、轮次路径及原始文件的 SHA-256。
- 查询清单时重新核验异常文件摘要。暂停再继续会保留早期代次的记录。重新测量不会消除原始告警。进度页在轮次边界刷新，终端查询可以找到尚未显示在页面上的已写记录。
- 未结束的轮次、旧任务和单独运行的 `lab profile` 不自动补录。空清单仅表示没有已留档的异常。判断一次实验是否完成还应查看 `jobs status` 和封存报告。

「纸鸢」的离线对照报告也会对原始回执运行同一个提取器。在 Windows 工具包中打开 `observation/kite75/incidents.json`。它按采集组、首测或复测、作品、机位和试次标识轮次，`raw` 提供原始数据摘要，`path` 指向对应采集包内的文件。以播放记录中的同一组和试次交叉核对，避免把复测和首测相互替换。

## 新建

两种实验任选其一。命令完成计划校验和输入快照后立即返回 JSON。记下 `job` 编号，在本机打开 `page` 指向的离线进度页。运行期间每 15 秒刷新，实际进度在轮次边界更新。终端可以关闭，需保持 Windows 登录、WSL 运行和客户端可见。关机、睡眠和强制退出 WSL 可能中断任务。

**客户端对照**按[客户端 JVM 指南](CLIENT-JVM.md)准备等长的零粒子包和非空作品，使用不同命名空间。关闭原有专用观察窗口，任务会为每组启动独立观察客户端。可用 `--server-jvm` 固定隔离服配置。

```bash
unset MCFX_PREVIEW
blank=mc-tools/.research/client-control/p0.zip
pack=mc-tools/particle-engine/dist/deng66-1.21.8.zip
python3 mc-tools/mc.py server lab jobs start client-study --blank "$blank" --pack "$pack" \
  --server-jvm default --matrix default,generational --minutes 30 --full
```

**服务端内存对照**按[内存实验指南](../observer-adapter/MEMORY.md)准备已有 Observer 客户端。每组重启隔离服，保留逐组复核和报告生成。两种实验的参数都沿用原命令，加 `--help` 可查。

```bash
unset MCFX_PREVIEW
pack=mc-tools/particle-engine/dist/deng66-1.21.8.zip
python3 mc-tools/mc.py server lab jobs start memory "$pack" --level quick \
  --matrix clean:default,clean:defer --view detail
```

## 查询、暂停和恢复

把下方编号替换成实际的 `job`。任务编号与原实验的批次编号相同。查询与日志查看无需连接游戏。

```bash
id=20261227-155929-930808
python3 mc-tools/mc.py server lab jobs list
python3 mc-tools/mc.py server lab jobs status "$id"
python3 mc-tools/mc.py server lab jobs log "$id" --lines 30
python3 mc-tools/mc.py server lab jobs pause "$id"
# 确认状态已经变成 paused 后再续测
python3 mc-tools/mc.py server lab jobs resume "$id"
```

- `starting` 包含等待构建锁的时间。`running` 包含逐刻基准、预热、正式播放与归档。初始几分钟可能仍显示零轮。查看每组的 `attempts` 和最近日志确认阶段。
- `progress.completed` 统计已封存组及本次连续采集的正式轮数，预热和未完成轮次单列。`etaSeconds` 按剩余刻数及本组实测速率估算，不含启动、预热和归档。两轮之后用同一进程首末正式回执的时间差更新本组速度。
- `pausing` 表示已申请暂停。采集进程在安全边界处理请求，等待本轮完成、保存 JVM 记录再进入 `paused`。若已经进入最后的归档，可能直接到 `completed`。所有进程组封存后仍需查看性能告警。
- 每次续测复核计划摘要、数据包快照和原实验规定的封存凭证。已封存组跳过播放。未封存组留下原始记录，从新的 JVM 完整重测。暂停后进度可能回落，旧进程和新进程的轮数分别列出。
- `failed` 记录异常，`error` 提供摘要。`history` 保存每次结束时间、状态和独立日志。若进度页长期未变化，运行 `jobs status` 检查后台锁。失去工作进程的任务会转为 `interrupted`。先核对专用服务和客户端已退出，再处理失败原因并续测。不要手动补写完成标记。

此前从普通命令创建、目前已停止的批次也可以纳入管理。两条命令分别对应各自的批次类型。首次纳入只给 `--resume` 和批次编号，之后使用 `jobs resume`。

```bash
python3 mc-tools/mc.py server lab jobs start client-study --resume "$id"
python3 mc-tools/mc.py server lab jobs start memory --resume "$id"
```

## 数据与复核

管理文件位于 `mc-tools/.research/particle-lab-1.21.8/jobs/<编号>/`。后台进程独立于终端，继承本任务的文件锁。暂停只写入本次运行专用的请求文件。管理器不读取外部命令行、不按 PID 发信号，也不代替原实验的 JVM 身份检查。

输入快照、回执、原始日志和 JFR 仍保存在同级 `client-studies` 或 `memory` 下，留在本机。进度页只显示最近一轮的简要指标。客户端长测完成后可在没有其它采集任务时完整复算。

```bash
python3 mc-tools/mc.py server lab client-report "$id" --out "mc-tools/.research/client-reports/$id"
```

离线回归使用临时目录、模拟采集和独立 Python 子进程，无需启动游戏。

```bash
python3 -m unittest discover -s mc-tools/servers/observer -p 'test_jobs.py'
```
