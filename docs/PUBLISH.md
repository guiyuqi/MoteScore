# 按场景发布游戏包

星图工坊保存了「天陨」、「双星陨」三版、「双星陨 · 共鸣」、「万象 · 星律」和「万象 · 星裁」。只想让玩家看到最终的智能版时，勾选 `twins_smart` 即可。发布器从工程源文件重新编译，保留原稿、对照稿和完整工程的构建结果。

选中 `verdict` 即可同时发布「星裁」的三条演示路线和手动入口。例如 `/function constellation:mcfx/scenes/verdict/demo/long`。阶段回调如填写了外部函数 ID，请另外提供相应的数据包或在目标工程中保留该函数。精简包只收集粒子系统的依赖。星裁自带的回调只记录信号。

## 发布共享战场

打开「交刃」后在「验证与发布」导出。选 `game` 时只收集已启用的完整技能、状态规则、依赖和游戏入口。选 `practice` 时按战场输入生成测试角色并调用相同的施法入口，测试包隔离外部游戏回调。测试用独立世界和未占用的命名空间。

```bash
mcfx trial examples/clash/csplitf.trial.json --timeline --record duel.replay.json
mcfx trial duel.replay.json --timeline
mcfx trial examples/clash/csplitf.trial.json --mode game --namespace duel --out duel.zip
mcfx trial examples/clash/csplitf.trial.json --mode practice --namespace jcsplitf --out rehearsal.zip
```

`--record` 新建文件，校验现有文件时可与 `--out`、`--check` 合用。`--profile` 必须选择采集时的源文件、输出环境和编译版本。录像使用冻结引用，修改引用方式也会改变包摘要。

## 发布完整技能组

打开 `content/mcfx-trials/*.trial.json`，在「验证与发布」检查所有启用的技能及外部回调。正式 ZIP 包含已装备技能的执行程序、入口和命名空间隔离的调度器。浏览器里未装备的技能、取消勾选的槽位与测试专用的函数不会进入包。禁用槽位仍随可编辑工程保存。切换到其他工程前，建议保存副本或导出带快照的发布目录。

```sh
mcfx trial demo-project/content/mcfx-trials/tduelf.trial.json --project demo-project --mode game --namespace sword --out sword.zip
mcfx trial demo-project/content/mcfx-trials/tduelf.trial.json --project demo-project --mode game --namespace sword --out sword.zip --check
```

`solo` 用独立技能核对单次默认位置的释放，`score` 使用联合时间轴，`practice` 从游戏施法入口进行多实例排练。三份测试包都支持 Observer。请分开安装同一命名空间的测试包和正式包。完整操作见 `examples/TRIAL.md`。

## 实战作品的发布范围

「流矢」通过「发布 → 构建并校验 ZIP」生成独立包。保存文件、实际打包内容和成本摘要在同一个新目录。外部回调函数需要另行提供。详见 `examples/VOLLEY.md`。

追猎的锚定、锁定、连线和判定都属于战斗实例。发布时从作品页或战斗模拟器导出，命令行使用 `mcfx battle`。单独发布场景只能得到局部图案。命中回调需要另外提供对应函数。详见工具包的 `examples/HUNT.md`。

新建作品后可直接选择「发布 → 导出单个效果 ZIP」。并发数量、保障点数和共享预算保存在测试配置里。要复现实战排布，另存测试包。两个包共用命名空间，请分别测试。启用轮廓保障且预算不足时，Studio 会指出首个失败槽位并阻止该测试包发布。

在多轨场景中改动源效果后，从当前场景发布。此前的 `.practice.json` 是转入多轨前的独立副本。完整步骤见 `examples/PRACTICE.md`。

## 从桌面端开始

1. 打开「随附的星图工坊工程」，在 `twins_smart` 旁点「发布」。编辑时也可以从顶部「5 导出」进入。独立场景仍有单独的导出流程。
2. 左侧默认只勾选当前场景。需要一起交付的场景可以多选，合包后每个场景仍有独立的播放入口。第一次试用建议勾选「对比整个工程的粒子函数」。
3. 将参考堆上限设为测试服使用的 `-Xmx` 等值 MiB，点「预检发布内容」。如果选中了有修改的当前场景，按钮会提示先保存。其他场景从磁盘读取。
4. 检查右侧的堆用量、命令量和引用列表。展开「已排除」查找留在工程里的草稿。点「导出游戏 ZIP」，等待底栏显示「已导出并校验」。点「复制路径」获取文件位置。
5. 将 ZIP 放入测试世界的 `datapacks`，执行 `/reload`，在空旷处执行 `/function constellation:mcfx/scenes/twins_smart/spawn`。后退约 8 格观看。要播放其他场景，点对应的「复制播放命令」。

同一命名空间的工程包和多个精简包共享函数路径。每个世界只启用其中一份。需要同时使用多个场景时，一次勾选后合并发布。需要物品、盔甲架或手写逻辑时，展开左下角「场景另存、刷新引用与完整构建」使用完整工程。

工具包提供 `workflow/release.png`、可直接安装的 `publication/constellation-twins-smart-1.21.8.zip` 以及作者用的 `publication/report.json`。后者包含草稿名称，分发给玩家时只需游戏 ZIP。

## 哪些内容会进入 ZIP

| 来源 | 发布时的处理 |
|---|---|
| `content/mcfx-scenes/<id>.scene.json` | 只选已勾选的场景，每个场景只编译启用的片段 |
| `content/mcfx/<id>.mcfx.json` 与同名 `.budget.json` | 自动收集引用并应用预算和距离分档。相同源只读取一次，等价帧跨场景共享 |
| 运行时 | 写入格式 81 的 `pack.mcmeta`、`load` 和 `tick` 标签、调度与播放函数、`mcfx-manifest.json` |
| 其他内容 | 省去单效果独立入口、未使用的场景和效果、编辑器真源、物品、姿势、旧矩阵、自定义函数和资源包 |

禁用片段仍需符合场景文档格式。仅禁用片段引用的效果缺失时，发布编译器会跳过它。完整编辑器打开该场景仍需要可读的引用。选中内容存在错误会阻止导出。若仅全量对比失败，`comparison_error` 会解释原因，仍可导出已完成预检的选择。

桌面端与 MCP 将 ZIP 放入工程的 `dist/mcfx/`，文件名包含命名空间、场景 ID 或场景数、内容摘要前 12 位及游戏版本。重复导出会核对已有包。若同名 ZIP 的内容不同，发布器会报错并保留原文件。预检后更改所选源文件或预算配置会触发版本检查。先确认改动，再重新预检。

## 如何读加载成本

**先看静态命令数，再看播放峰值。** 游戏加载数据包时需解析包里的函数，包括还没有执行的帧和各个距离档。播放时只执行当前帧与对应分档。少执行一些命令不一定会减少加载量。ZIP 压缩率也无法反映解析后的堆用量。

0.18 星图工坊全量预检为 14,632 个函数、1,919,951 条静态命令，预计 2,682 MiB，超出默认参考堆。建议选择需要的场景单独发布。下表保留 0.14 四场景工程的历史实测作参考。

| 发布范围 | 函数数 | 静态命令数 | 其中粒子命令 | 预计堆 MiB | 实测堆 MiB |
|---|---:|---:|---:|---:|---:|
| 整个星图工坊的 MCFX 部分 | 8,807 | 1,194,118 | 1,173,871 | 1,715 | 1,715.5¹ |
| 四场景合包 | 7,567 | 797,960 | 781,305 | 1,186 | 1,192.8 |
| 双星陨原稿与错峰版合包 | 4,446 | 466,605 | 456,632 | 745 | 747.6 |
| 仅双星陨智能版 | 3,391 | 305,338 | 299,168 | 530 | 529.2 |

¹ 全量对比只编译 MCFX 管理的函数。整包实测还包含物品、盔甲架等 11 个函数、17 条命令。完整工程与四场景包的实测堆上限是 3,072 MiB，另两组是 1,500 MiB。

- `load` 是本次发布，`full_load` 是可选的全量对比。命令数逐文件统计，跳过注释和空行。`function_bytes` 为函数字节总数，`uncompressed_bytes` 还包括标签、元数据和清单。两版合包共享 456,632 条粒子命令，保留各自的时间轴。
- `estimated_heap_mib` 估算服务器回收后的总 Java 堆。取原版 1.21.8、Java 21、超平坦空世界、无玩家的样本，以 122 MiB 为基线，每 750 条静态命令约增加 1 MiB，增量向上取整。`additional_heap_mib` 只计增量。超过实测最大样本 1,194,135 条会标记 `extrapolated`。
- 默认参考上限 1,500 MiB。`within` 表示预计占用至多 75%，`tight` 表示超过 75%，`over` 表示达到或超过上限。警告不会自动删帧或拒绝导出。该模型只适合估算同类粒子包。启动瞬时峰值、其他数据包、模组、玩家和世界都可能显著改变实际需求。无法据此承诺最低内存、加载时间、TPS 或客户端帧率。

在隔离服用近景观察者分别播放三个版本 220 tick。原稿、错峰、智能版的单 tick 峰值依次为 5,184、3,096、2,000，全程收到 227,764、227,764、149,056 个粒子包，均与原工程一致。游戏客户端观感仍需实机确认。

## 命令行与自动化

在 Windows 工具包目录打开 PowerShell。以下第一条命令只做预检。

```powershell
$plan = .\mcfx.exe publish --project demo-project --scene twins_smart --compare --heap-mib 1500 | ConvertFrom-Json
$plan.load
$plan.patterns

.\mcfx.exe publish --project demo-project --scene twins_smart --revision $plan.revision --out smart.zip
.\mcfx.exe publish --project demo-project --scene twins_smart --out smart.zip --check

.\mcfx.exe publish --project demo-project --scene twins --scene twins_shift --out pair.zip
```

源码检出时可把 `.\mcfx.exe` 换成 `cargo run --locked --release --`，并提供自己的工程路径。仓库自带的 `examples/` 是效果和场景源文件集合。0.21 工具包的 `demo-project` 包含十四个场景。三份飞行文档保存在 `content/mcfx-flights`，通过飞行工作区的「发布」或 `mcfx flight` 独立导出，事件图案已嵌入文档。三份 `.battle.json` 作为创作源文件保留，单独从「战斗模拟」或 `mcfx battle` 导出。场景发布不包含战斗调度器。0.13.0 稳定版的四场景示例也可在新版打开。

- `--scene` 可重复，支持 1 至 64 个不同的场景 ID。`--compare` 会多编译一次完整工程的粒子部分，默认关闭。`--heap-mib` 接受 256 至 131072。
- `--out` 支持 ZIP 或独立目录。目录再次生成时只替换由发布器管理的同命名空间输出。`--check` 只核对现有产物。首次写入 ZIP 需使用支持硬链接的本地文件系统，其他介质可先导出到本地再复制。
- `--revision` 固定预检返回的内容摘要。它覆盖发布所需的源、编译版本和输出，不受场景勾选顺序、参考堆和全量对比开关影响。MCP 使用 `publish_plan` 与 `publish_zip`，详见 [Agent 接入](MCP.md)。
- 在配有工作区隔离测试服的开发环境中，可用 `python3 tests/load_probe.py empty smart.zip pair.zip` 复测。它会重置专用测试世界，等待服务端加载完成，再对本次启动的进程执行 `jcmd GC.run` 和 `jstat -gc`。与其他真服测试串行执行。
