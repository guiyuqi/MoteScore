# 实战基础特效合集Ⅲ · 流矢

用 Studio 0.21.0 制作，适用于 Minecraft Java 1.21.8，数据包格式 81。六个练习各自专注一个动作。游戏内只显示弹体、拖尾和事件短闪，训练靶、手柄和轨迹线留在编辑器里。

## 先试追魂

1. 在首页点「流矢 → 追魂」。也可以把 [seeker.flight.json](volley/seeker.flight.json) 拖入首页。按空格播放，左右方向键逐刻移动，拖动底部图表定位。点击「1×」切换到半速或四分之一速度，只影响预演。
2. 选「弹道」。初速 0.54 格/刻，水平偏角 21°，转角上限 6°/刻。先看蓝色曲线，再把转角调到 1°，观察它能否追上横移的目标。
3. Ctrl+Z 撤销。用鼠标拖黄色终点，或在「碰撞」输入靶心的起点和终点。静止靶只有一个手柄，先在面板给它一个不同的终点就能分别拖动。青色手柄移动整路训练位置。
4. 初始参数下，第 18 刻命中移动靶。将红色墙从 12 格移到 6 格，点视口左上方的事件按钮跳到新的接触位置。试试关闭方块检测，再用 Ctrl+Z、Ctrl+Y 来回比较。
5. 选「拖尾 → 世界空间」，将间距由 0.28 提高到 0.5 格。按 F6 隐藏辅助线，比较转弯处的留白。双击空白处可重新取景。
6. Ctrl+S 写入一个新的编号目录。把里面的 `.flight.json` 拖回首页继续编辑。「发布」可以修改作品名称和 ID，再构建并校验 ZIP。想同时安装两份变体，请给它们不同的 ID 并核对发布页的命名空间。

## 六种基础动作

| 作品 | 复现参数 | 验收点 |
|---|---|---|
| [灵矢](volley/arrow.flight.json) | 直线，初速 0.72，每刻增加 0.025，靶距 10 | 加速后世界拖尾间距依然均匀 |
| [追魂](volley/seeker.flight.json) | 追踪，靶从 `[-1.8,1,9.5]` 移到 `[1.6,1.8,10]`，用时 20 刻 | 入口只锁定一次，目标离开后触发丢失 |
| [炎弹](volley/ember.flight.json) | 抛物线，俯仰 −43°，初速 0.7，重力 0.06 | 飞行后撞地，只有一次橙色短闪 |
| [贯星](volley/pierce.flight.json) | 初速 4.8，穿透上限 3，靶距 3、6.5、10 | 两刻内连续命中三个不同目标 |
| [回风](volley/recall.flight.json) | 折返点 11，寿命 24 刻，最多 2 次，同一靶冷却 6 刻 | 去程和回程各触发一次，冷却改 0 后只触发一次 |
| [断光](volley/ray.flight.json) | 射线，射程 13，间距 0.2，挡墙距 9，靶距 11 | 第 0 刻撞墙，墙后靶不触发 |

[六路合练](volley/volley.flight.json) 将六支箭沿 X 轴错开 4.6 格，共用每刻 640 条视觉指令的预算。切换右侧路号可逐路修改。「弹道 → 单路名称与预设」可以替换当前路并保留位置。另有三次贝塞尔和环绕发射。选贝塞尔后拖 A、B 两个控制点，面板的 Y 值控制曲线高度。折返和环绕使用起手时的固定参考位置。

## 拖尾和事件

世界空间模式按经过的距离放置粒子，每刻剩余距离会带到下一刻。局部尾迹在每个未结束的移动刻按当前切线回推最多 6 个点，适合短促的速度线。所有已发出的粒子均按游戏自身规则消散，不能逐个收回或绑在头部。射线在一刻内结束，沿途可见的点请选择世界空间。

「事件」可替换发射、弹体、拖尾、命中实体、撞击方块、到达终点和目标丢失的视觉反馈。选中事件后可以点坐标跳到发生的那一刻。要替换效果，选一个事件槽，再从文件管理器拖入 `.mcfx.json`。例如选择「命中实体」并拖入 `examples/wisp.mcfx.json`。工具自动找第一个适合的非空帧，允许改采样刻。文档嵌入 Pattern 快照，移动源文件后仍可重建。每次事件只发这一帧。拖尾最多 8 点，其余槽位最多 128 点。若要更新内容，请重新拖入。

## 从合练到实战

把 `samples/volley/volley-1.21.8.zip` 放进世界的 `datapacks`，执行 `/reload`。选择一处已加载的空地，正面留出约 14 格。排练沿世界 +Z 发射，宽度约 26 格。命令来自六路包，单独技能包使用自己的命名空间和 `live/1`。

```mcfunction
/function fxvolley:spawn
/scoreboard players get #hits fxvolley.b
/scoreboard players get #walls fxvolley.b
/scoreboard players get #probes fxvolley.b
```

等 30 刻再读三个计数，随 0.55 工具包重编的版本预期为 7、2、570。原始 0.21 版本为 7、2、465。训练场使用虚拟挡墙和地面，不调用玩法回调。正式接入时给受击对象加 `fxvolley.hurt`，给追踪候选加 `fxvolley.target`。以下例子只对最近的一副盔甲架打标签，建议在测试场放好一副靶架再运行。

```mcfunction
/tag @e[type=minecraft:armor_stand,sort=nearest,limit=1,distance=..16] add fxvolley.target
/tag @e[type=minecraft:armor_stand,tag=fxvolley.target,sort=nearest,limit=1,distance=..16] add fxvolley.hurt
/execute as @s at @s run function fxvolley:live/2
```

`live/N` 每次只发射选中的一路，以施法者为执行者。追踪优先消耗施法者的一次性 `fxvolley.pick`，未指定时选择 64 格内最近的候选。可以用 `execute as <目标> run function fxvolley:identify` 获取绑定 ID。无可用目标时发射失败。已发射后，目标消失或超出跟踪范围才触发丢失。直接命令使用时，测试结束可对同一靶架用 `tag … remove` 移除刚添加的两个标签。

`spawn` 和成功的 `live/N` 返回实例 ID。用 `execute store result score … run function …` 保存它。控制器 ID 管整轮排练，实战 ID 对应单支飞行物。以下以 ID 1 为例。

```mcfunction
/function fxvolley:pause {id:1}
/function fxvolley:resume {id:1}
/function fxvolley:kill {id:1}
```

默认不造成伤害。选「事件 → 命中实体」，输入 `my_pack:on_hit`，点「应用回调」，重新导出。你的数据包可以在 `data/my_pack/function/on_hit.mcfunction` 里写一条 `scoreboard players add @s my_hits 1`，提前建立 `my_hits` 计分项。此时 `@s` 是被命中的对象，执行位置是接触点。回调在超出粒子预算时依然执行。正式玩法的队伍筛选、伤害和免疫规则由外部函数处理。

## 判断成本

- 青色柱表示每刻实际发出的粒子指令。蓝色柱表示分段检测次数。黄色圆点包含发射、命中和结束事件。悬停看候选实体和路号。长测试的图表只画当前轮，轮次框可以跳转。
- 当前飞行物按每刻位移分段，每段至多 1/8 格。单路每刻上限 480 步，全组合计 880 步。世界拖尾独立按距离采样，修改间距不会改变判定步数。直线射程过长时，先考虑分摊到多个刻。
- 实战按所在方块格和脚部上方 1 格的球形范围判定。空气与水可穿过。薄方块、擦边和实体在两次采样之间的移动可能偏离原生碰撞箱。判定前不会自动加载远处区块。
- 服务端统计会在上次所有实例结束后、下次启动时重置。函数行估算与选择器次数用于定位热点，不代表精确执行条数。性能对照应看同一机位、同一设置的实时帧间隔和服务端耗时采样。

## 重建与复测

在解压后的 Windows 工具包根目录执行以下命令。`--timeline` 输出一个周期的逐刻记录和全程汇总。

```powershell
.\mcfx.exe flight examples\volley\volley.flight.json --timeline
.\mcfx.exe flight examples\volley\volley.flight.json --namespace fxvolley --out samples\volley\volley-1.21.8.zip --check
```

耐久文件 [1 路](volley/range1.flight.json)、[4 路](volley/range4.flight.json)、[8 路](volley/range8.flight.json)、[16 路](volley/range16.flight.json) 循环取六个预设，各发射 40 轮，每轮 30 刻。额外观察 100 刻余辉。不同档的技能构成有变化，数据不能直接外推到任意技能。

本地实验室可在「测试」填入工作区路径并采集，也可将已有 `profile.zip` 拖到飞行工作区。工作区根目录的复测命令如下。后两条可以在同一批次依次测量两档，`--runs 2` 自动交换实时采样顺序。

```bash
python3 mc-tools/mc.py server lab profile mc-tools/particle-engine/dist/volley/volley-1.21.8.zip --views top,wide --ticks 0,1,2,4,6,9,11,14,16,18,20,24,29,129 --runs 1 --aim 1 --tail 100
python3 mc-tools/mc.py server lab profile mc-tools/particle-engine/dist/volley/range1-1.21.8.zip mc-tools/particle-engine/dist/volley/range4-1.21.8.zip --views top --ticks 0,2,9,19,300,609,902,1190,1299 --runs 2 --aim 1 --tail 100
python3 mc-tools/mc.py server lab profile mc-tools/particle-engine/dist/volley/range8-1.21.8.zip mc-tools/particle-engine/dist/volley/range16-1.21.8.zip --views top --ticks 0,2,9,19,300,609,902,1190,1299 --runs 2 --aim 1 --tail 100
```

## 0.21 原始实测

下表保留首版实机记录。0.55 工具包已按当前判定逻辑重编，六路合练有 461 条粒子命令和 570 次探测。各组的编译统计见[飞行物统计](../samples/volley/estimates.json)。

Java 1.21.8 专用实验服，一个 Observer，1280 × 720，粒子全部，120 FPS 上限，关闭垂直同步。六路合练在俯视、广角各进行一次逐刻和一次实时回放，均收到 460 条粒子包。两机位精确回放存活峰值均为 268。四档耐久均完成一次逐刻采样与两次实时采样。

| 并发 | 发射并完成 | 命中 / 撞块 | 粒子包 | 分段检测 | 峰值估算函数行/刻 | 实时 FPS ① / ② | MSPT ① / ② |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 40 | 40 / 0 | 2,560 | 2,880 | 205 | 116.38 / 118.01 | 3.38 / 1.17 |
| 4 | 160 | 200 / 40 | 11,480 | 11,720 | 1,257 | 116.29 / 118.04 | 9.16 / 2.00 |
| 8 | 320 | 360 / 80 | 23,880 | 24,560 | 2,944 | 118.28 / 118.12 | 4.72 / 3.11 |
| 16 | 640 | 760 / 200 | 48,280 | 48,920 | 6,405 | 117.97 / 117.98 | 5.90 / 8.25 |

每项实时测试取 28 次 `tick query` 返回的平均值再求均值。第一轮递增并发，期间有开发和回归任务。第二轮暂停构建，按 16、8、4、1 路重测。两轮的逐刻粒子包都与预演吻合，预算丢弃为 0。精确回放的队列挤出和余辉结束时存活均为 0。16 路每刻粒子指令峰值为 334，说明只看这一项会漏掉大量判定开销。本次数据来自训练场，无法据此确定多人服务器的安全并发上限。
