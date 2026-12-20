# 实战基础特效合集Ⅸ · 藏锋

MoteScore Studio 0.27.0 · Minecraft Java 1.21.8

首页选择「藏锋 · 画质优化」，每行有原始、静态优化、动态调度三个入口。三份版本共用同一套视觉源、命中时序、样式和目标。修改时请另存自己的版本。

## 先看一次急弯

1. 选「曲刃 → 动态调度」，点技能上方的「画质优化」。拖到第 16 刻，拖动任一画面旋转，滚轮缩放，双击复位。按左右键观察出刀和消散。
2. 左边按源图案重演，右边为试调。点「命令」「请求颗数」切换曲线。单刻命令表示发射位置数，一次带数量的碎星可能发出多颗。存活数还取决于寿命、移动和客户端队列。
3. 把命令上限调到 8，颗数上限调到 10，观察主体。再让其中一个上限降到 1，定位第一处超支。此时仍按原规则判定命中，但关键轮廓已无法保证，应用和发布会被阻止。
4. 恢复 24 条、34 颗，试试静态的五档和动态的最高档。点「应用到技能」后再保存或运行 Observer。「重置试调」只丢弃本次试调，Ctrl+Z 可撤回一次应用。常规 F6 预览读取已应用版本。

## 五种演示，各存三版

下表是每个技能完整播放一次的粒子命令总量。末列为动态版实测单刻峰值，命令数和请求数各自取峰值。前三种单人单轮，后两种每轮 44 刻，共六轮。命中轨在第 12 刻的视觉轨启动后延迟 3 刻进行判定。

| 案例 | 原始 | 静态优化 | 动态调度 | 峰值，条 / 颗 |
| --- | ---: | ---: | ---: | ---: |
| 轻斩 | [83](veil/vlightr.skill.json) | [70](veil/vlights.skill.json) | [70](veil/vlightd.skill.json) | 9 / 11 |
| 曲刃 | [430](veil/vcurver.skill.json) | [188](veil/vcurves.skill.json) | [219](veil/vcurved.skill.json) | 23 / 32 |
| 断空 | [373](veil/vbreakr.skill.json) | [158](veil/vbreaks.skill.json) | [209](veil/vbreakd.skill.json) | 37 / 39 |
| 剑雨，4 路 | [7,584](veil/vrainr.skill.json) | [3,576](veil/vrains.skill.json) | [3,786](veil/vraind.skill.json) | 72 / 94 |
| 八方交锋，8 路 | [14,424](veil/veightr.skill.json) | [6,780](veil/veights.skill.json) | [8,238](veil/veightd.skill.json) | 170 / 202 |

`r` 版保留原图，`s` 版开启自适应并固定高档，`d` 版开启自适应并允许升至原始档，按当刻余量添加细节。动态版在空闲时可以比固定高档发出更多细节。预算只管命令和请求，无法承诺固定帧率。

- **轻斩**用[单排圆弧](veil/vthin.mcfx.json)减少视觉干扰。弧长角度 72°，观察刀尖。单人偶尔挥刀时可以直接用原始版。此次只省 13 条粒子命令，而整段进入函数的行数估计从 3,793 增至动态版的 5,199。
- **曲刃**用[多段曲线](veil/vbend.mcfx.json)观察急转与宽度变化。通过工程打开图案，进入形状页，勾选自适应采样。先用默认误差 0.02 格和点距倍数 2.2，再缩小误差看弯折。若原始点数太少，先缩小点距。
- **断空**用[反向弧](veil/vrush.mcfx.json)在三刻内快速挥出，留下五刻拖尾。把这一轨主轮廓保底调到 5，优先级调到 2。降低装饰层预算时仍能看清方向。
- **剑雨**让四个施法槽复用[下落飘带](veil/vfall.mcfx.json)，每条轨只在对应槽发射。六轮的三版均有 96 次目标检查、24 次命中。三版逐刻存活峰值为 964、459、430。动态版每刻设置 72 条、94 颗，适合把多颗火花也计入额度。
- **八方交锋**按剑雨、曲刃、轻斩、断空镜像排开，间隔 3.35 格。每轮 8 位施法者各检查 8 个目标，六轮均为 384 次检查、48 次命中。静态版适合固定人数演出。动态版每刻上限 172 条、204 颗，适合并发量会变化的场合。

### 八方交锋的实机成本

| 正面机位 | 原始 | 静态优化 | 动态调度 |
| --- | ---: | ---: | ---: |
| 请求颗数 | 15,036 | 7,392 | 8,850 |
| 逐刻回放存活峰值 | 1,688 | 812 | 939 |
| 估计函数总行数 | 402,612 | 381,756 | 398,532 |
| 估计单刻函数行数峰值 | 6,955 | 6,831 | 7,172 |

动态版减少约 42.9% 的粒子命令，但单刻函数行数峰值增加约 3.1%。固定表演若已知最多八路且高档观感合适，优先试静态版。人数变化或多技能共享时再使用动态版。

## 与掠影对照

在「藏锋」下方选择「与掠影同源对照」。[同源动态版](veil/vproof.skill.json)从[四式合练](shade/shfour.skill.json)复制，替换名称和画质策略。保留旧版 0.26.0 的原包作为基线。同一首领场地、相同四人六轮和 96 次判定，比较正面与俯视。另保留横斩与轻斩的同机位画面，两者图案不同，只作风格参照。

| 四式合练 | 0.26 原包 | 0.27 同源动态 |
| --- | ---: | ---: |
| 命令总量 | 3,612 | 2,586 |
| 请求颗数 | 3,972 | 2,868 |
| 每刻峰值，条 / 颗 | 90 / 128 | 56 / 81 |
| 命中 | 24 | 24 |

如需检查一次临界变化，打开 `shfour`，在旧规则下设 89 条命令。原来峰值需要 90 条，整轨放不下时六轮会漏发 120 点。再到画质优化关闭强制自适应，用动态原始档、89 条和充足请求预算，观察第 16 刻只让出细节。保底先分配到所有视觉轨，调换它们的列表顺序也保留相同的点位。

## 实战使用

Windows 包里 `samples/veil/` 的文件名为 `<技能 ID>-1.21.8.zip`。例如装入 `veightd-1.21.8.zip` 后执行 `/reload` 和 `/function fxveightd:spawn`。同样的技能可在 `demo-project` 中打开，图案与样式为跟随工程的引用。

### 两个不同的技能共用额度

打开工程技能 `vcurved`，进入「画质优化 → 多技能共享预算」，勾选 `vbreakd`。输入每刻 23 条、30 颗并导出共享包。也可直接用 `samples/veil/fxteam-1.21.8.zip`。安装后用 `/function fxteam:spawn` 联合排练，或分别调用 `fxteam1:spawn` 和 `fxteam2:spawn`。本组保底峰值之和为 17 条、19 颗，隔离服同时运行实测峰值 23 条、27 颗，两次判定均命中。独立导出的数据包各有预算，跨技能必须合包。

```sh
mcfx ensemble fxteam 23 30 team.zip examples/veil/vcurved.skill.json examples/veil/vbreakd.skill.json
mcfx skill examples/veil/veightd.skill.json --timeline
mcfx skill examples/veil/veightd.skill.json --namespace fxveightd --out veightd-1.21.8.zip
```

## 重建与复测

引擎仓库中 `cargo run --locked --example veil` 写出四份图案、十五份技能和一份同源对照。工作区根执行 `python3 mc-tools/mc.py engine examples`。需保留旧编译器和旧的 `shcut`、`shfour` 数据包。采集时使用专用 Observer 客户端，原版游戏使用这些技能时只需数据包。

```sh
python3 mc-tools/mc.py server lab profile A.zip B.zip --views front --aim 1 --ticks 0,8,11,12,13,14,15,16,17,18,19,20,22,28,34,43,60,104,192,235,263,373 --tail 110 --runs 1
```

| 批次 | A | B | 机位 |
| --- | --- | --- | --- |
| p0 | shfour | vproof | front,top |
| p1 | veightr | veightd | front |
| p2 | veights | vrains | front |
| p3 | vrainr | vraind | front |
| p4 | shcut | vlightd | detail |
| p5 | vlightr | vlights | detail |
| p6 | vcurver | vcurves | detail |
| p7 | vcurved | vbreakd | detail |
| p8 | vbreakr | vbreaks | detail |

短场 p4–p8 换成 `--ticks 0,8,11,12,13,14,15,16,17,18,19,20,22,28,34,43,153`。在引擎仓库把旧包放入 `dist/studies/veil/legacy/`。新包来自 `dist/veil/`。文件名统一为 `<ID>-1.21.8.zip`。传入两个编译器和九个批次目录，程序检查哈希、区域判定和发包计数后生成离线对照页。

```sh
python3 examples/veil_report.py ./mcfx027 ./mcfx026 P0 P1 P2 P3 P4 P5 P6 P7 P8
MCFX_VEIL_STUDY="$PWD/dist/studies/veil" cargo test --locked --test veil
```

每个机位逐刻、实时各一次，实时帧耗时受机器、后台负载和场地影响。对照页的存活数是 Observer 从客户端队列读取的值，命中由服务端区域判定独立决定。函数行数按函数进入次数与长度估计，提前返回也按全长计算。
