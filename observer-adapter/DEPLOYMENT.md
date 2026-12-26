# 0.63.1 · 常驻部署和播放诊断

从工作区根运行，使用专用 1.21.8 实验服和 Windows Observer。仅在原服已正常停机时选择 JVM 配置。实验服启动时会验证原版 JAR，诊断专用参数不随作品导出。

```sh
python3 mc-tools/mc.py server lab start --timing --jfr --jvm default
python3 mc-tools/mc.py server lab client
python3 mc-tools/mc.py server lab join
d=mc-tools/particle-engine/dist
python3 mc-tools/mc.py server lab profile "$d/pour_a-1.21.8.zip" "$d/pour_b-1.21.8.zip" \
  --deployment resident --view side --aim 3.15 --lighting studio --runs 2 \
  --timing --avoid-save --tail 80 --compact
```

每组使用相同版本、工作区构建锁、场地、视角、尾段和客户端设置。只接收自己构建或明确受信任的数据包。实验期间会切换 `mcfx.zip`，完成后恢复原包。中断时在同一台机器上通过 `profile --resume 批次目录` 恢复，不重复传入部署参数。

| 部署策略 | 发生重载的条件 |
|---|---|
| `auto`（默认） | 新部署内容与服务器当前 ZIP 不同时重载。相同包直接复用。 |
| `reload` | 每个机位和每轮开始前都请求重载并等待实验服确认。 |
| `resident` | 将两个或三个命名空间不同的独立 baked ZIP 合成一个临时常驻包。保留每个原始函数，只合并 load 与 tick 标签。作品切换时仅选择入口。 |

多包常驻会让各自的调度入口都被调用。与单包常驻对照时需要记录空闲调度开销。实验合成包只用于实验室，不能替代工程发布。不能混合场景、战斗或自定义标签。每个作品的源包 SHA-256 留在原计划中，恢复前需按初始输入重建常驻包并核对指纹。

### 如何读数

每轮 `raw.json` 中的 `deployment` 记录 `policy`、作品 `id`、原包 `sourceSha256`、实际部署包 `sha256`、`changed`（是否换包）、`force`（是否强制）和 `reloaded`（是否真实执行并确认重载）。`reloadMs` 从发送命令前计至日志和启用状态确认后，包括轮询与通信开销。未重载时为 null。使用新版时钟探针后，`sinceReloadMs` 记录这一批次中最近一次已知重载完成至服务端首个采样刻开始的间隔，无法确认时为 null。重载发生在采样窗口外。不能将其与帧耗时相加。

### JVM 对照

| 启动参数 | 初始堆 | 最大堆 | 回收器 |
|---|---:|---:|---|
| `--jvm default` | 512 MiB | 3072 MiB | JVM 默认 |
| `--jvm warm` | 1536 MiB | 3072 MiB | JVM 默认 |
| `--jvm fixed` | 3072 MiB | 3072 MiB | JVM 默认 |
| `--jvm zgc` | 3072 MiB | 3072 MiB | ZGC |

实验参数仅限单独的 `start`。已有进程会拒绝切换，测完后先保存实验日志，核实专用环境空闲再执行 `server lab stop`。默认操作不会主动回收或替换 JVM 参数。滚动 JFR 仅供受控性能复核，含本机进程信息，请保存在本地，不随作品交付。

### 控制包复用边界

每次开始采集前，Observer 会核对专用实验服的 JVM 进程、启动时刻、当前系统启动 ID、控制包源文件与部署文件。只有上一轮已成功加载，且文件内容、清单、部署文件变更时间与进程身份均一致，才跳过这次准备阶段的重复重载。切换作品仍按上表处理。

无法识别进程、控制包有改动、加载失败或缺失加载记录时，会重新复制并重载。要强制刷新控制包和每轮的作品，使用 `--deployment reload`。实验期间只允许专用工具操作此服，不能与手动替换文件、外部重载或其他玩家并行。控制包准备耗时与恢复原部署耗时不属于播放窗口，不能计入 `deployment.reloadMs`。

### 复测条件

使用相同的 A 和 B，先校验各自的逐刻回放，再比较四组实时播放。每组先选 B，等待 2 秒，然后在各次选择完成后再等 2 秒开播，录 240 刻，停发后续录 80 刻。使用侧面机位、3.15 格瞄准高度、统一灯光、独占构建锁，并避开临近的自动存档。

| 组别 | 预载后顺序 | 策略 | 采集中应观察到的重载次数 |
|---|---|---|---:|
| 单包常驻 | BBBB | auto | 0 |
| 同包重载 | BBBB | reload | 4 |
| 双包常驻 | ABAB | resident | 0 |
| 交替换包 | ABAB | auto | 4 |

四组都使用同一个默认 JVM。另在四种 JVM 配置下，分别启动全新服务端，预载 B 后按 auto 连播两轮 B。预载、切换和播放分别统计。采样次数和条件有限，不能据此断言某种回收器一定更适合用户环境。
