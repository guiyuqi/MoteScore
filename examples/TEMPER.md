# 实战基础特效合集Ⅶ · 淬锋

Studio 0.25.0 · Minecraft Java 1.21.8

打开「淬锋 · 粒子材质 → 四相交锋」，将时间轴停在第 17 刻，按 F6。四路使用同一条剑弧。紫色小点是训练目标，挥剑时只替换粒子，不造成伤害。

## 五种演示

| 作品 | 刃光与碎星 | 游戏内播放 | 实测存活峰值，近景或正面 / 俯视 |
|---|---|---|---|
| [素刃](temper/txsteel.skill.json) | 暖白转浅蓝，暴击与附魔火花 | `/function fxtxsteel:spawn` | 101 / 100 |
| [炎刃](temper/txember.skill.json) | 金黄转橙红，火焰与烟雾 | `/function fxtxember:spawn` | 102 / 101 |
| [霜刃](temper/txfrost.skill.json) | 冰白转蓝，雪花与白烟 | `/function fxtxfrost:spawn` | 103 / 103 |
| [雷刃](temper/txstorm.skill.json) | 银白转紫，电火花与附魔火花 | `/function fxtxstorm:spawn` | 104 / 101 |
| [四相交锋](temper/txfour.skill.json) | 四个施法槽位各用一种样式，连续六轮 | `/function fxtxfour:spawn` | 422 / 421 |

实测峰值来自精确回放。Windows 包在 `samples/temper/` 提供对应 ZIP。把所选 ZIP 放入世界的 `datapacks`，重载后在空旷场地执行命令。单人样例均为 44 刻，四路为 264 刻。给正前方和左右各留约 10 格空间。

## 从一个 Pattern 做到四路合练

1. 首页点「淬锋 · 粒子材质 → 编辑剑弧图案」。打开[共用剑弧](temper/txarc.mcfx.json)，查看六层刃光。每层只出现一刻，共 74 个采样点。刃尖从局部高度 0.52 格升到 1.56 格，外缘半径从 2.55 格略微鼓起。中段增加一条稀疏内缘。
2. 选「刃光 3」，在图层检查器进入「粒子库 → 基础 → 渐变粉尘」。调整起始色、渐变终色和大小。试试「我的样式」，为当前输出取名并保存。切到别的图层，点该名称即可应用。Ctrl+Z 撤销。切换粒子保留兼容参数，重新指定样式会应用保存时的颜色和尺寸曲线。
3. 「受击火花」在图案第 3 刻请求 14 颗，「余烟」在第 4 刻请求 3 颗。它们各用一条正数量的粒子命令。要让方向固定，在普通图层的「数量与速度」中把数量调至 0，设置方向和速度。实际运动取决于粒子类型。
4. 进入「素刃」，点「轨道 → 挥剑」，在右侧选炎刃、霜刃或雷刃。轨道于第 12 刻启动，剑刃判定相对延迟 3 刻，半径 3 格，张角 86°。即使火花飞出扇形，命中范围也不变。若想保留原图案的每一处设色，选「原素材」。
5. 「四相交锋」在相距 4 格的四路同时施法。轨道使用「四路轮换」，第 15 刻判定，第 17 刻刃光完整。用「测试发布 → 粒子预算」查看逐类型请求。独立样例带素材副本，工程中的五个技能引用同一个 `content/mcfx/txarc.mcfx.json`。要同步修改，打开随附的 `demo-project` 并编辑该工程素材，再刷新技能引用。

## 渲染与负载

F6 进入独立渲染，左右键逐刻移动，空格播放，Esc 返回。程序材质无需游戏文件。也可以同时拖入本地客户端 JAR 和资源包 ZIP，靠后的包优先，最多 4 个。单独拖入一张方形 PNG 会替代所有预览图形。退出预览释放贴图，导出物只含原版命令。

单人一次 120 条命令，请求 135 颗，含训练目标。四路六轮合计 2,880 条命令、3,240 颗，单刻峰值 76 条、112 颗。9 种粒子共用两个队列。四路不透明队列估计峰值 401，实测正面 408，半透明队列估计与实测均为 14。不同队列的峰值可能发生在不同刻。两机位精确回放均无挤出，实时存活峰值分别为 416 和 425。实时帧间隔 P95 分别为 9.66 和 9.70 毫秒，仅代表本机当次运行。

## 校准与复测

两张 5 × 4 网格在第 4 刻同时生成粒子。静止组使用正数量，定向组使用数量 0、速度 1、方向 `[0.10, 0.05, 0]`。每种每组 128 颗，瞬间闪光和横扫剑气各 1 颗，共采集 4,612 颗。Observer 记录首批粒子的队列、寿命、位移、大小、透明度和颜色。仅保留数值用于预览。粉尘按实际尺寸估算寿命，末地烛使用原来的运动模型。透明混合、光照、资源包动画、地形碰撞和随机散射存在差异。

工作区根目录执行 `python3 mc-tools/mc.py engine examples` 生成技能和共享工程。要重建两张校准网格，可在引擎仓库运行 `cargo run --locked --example calibration`，再用 `mcfx build` 构建 `dist/temper/txbench.mcfx.json` 和 `txdrift.mcfx.json`，命名空间分别为 `txbench` 和 `txdrift`。ZIP 根目录须有 `pack.mcmeta`。

在已配置 Observer 的工作区运行以下四次采集。校准只做精确回放。每个技能各采两个机位，每个机位再做一次实时回放。

```bash
dir=mc-tools/particle-engine/dist/temper
python3 -u mc-tools/mc.py server lab profile "$dir"/txbench-1.21.8.zip "$dir"/txdrift-1.21.8.zip --calibrate --aim 1 --views top --ticks 0,4,5,7,10,14,20,32,50,76,108,151 --tail 140 --runs 0
python3 -u mc-tools/mc.py server lab profile "$dir"/txsteel-1.21.8.zip "$dir"/txember-1.21.8.zip --views detail,top --aim 1 --ticks 0,8,11,12,13,14,15,16,17,19,22,28,34,43,153 --tail 110 --runs 1
python3 -u mc-tools/mc.py server lab profile "$dir"/txfrost-1.21.8.zip "$dir"/txstorm-1.21.8.zip --views detail,top --aim 1 --ticks 0,8,11,12,13,14,15,16,17,19,22,28,34,43,153 --tail 110 --runs 1
python3 -u mc-tools/mc.py server lab profile "$dir"/txfour-1.21.8.zip --views front,top --aim 1 --ticks 0,8,11,12,13,14,15,16,17,19,22,28,34,43,60,104,192,235,263,373 --tail 110 --runs 1
```

本次校准、素刃与炎刃、霜刃与雷刃、四路合练的批次依次为 `20261220-130450-276513`、`20261220-131043-830330`、`20261220-131342-519032`、`20261220-130857-388670`。五个技能共回放 20 次，含每次 110 刻余辉共 3,960 刻。400 条判定与发射时序核对无差异。四路合练单次 96 次判定，24 次命中、72 次范围外。可用以下方式重查。

```text
mcfx skill examples/temper/txfour.skill.json --timeline
mcfx skill examples/temper/txfour.skill.json --profile observation/temper/stress/profile.zip
```

原始记录与截图单独存放在工作区 `dist/studies/temper/`，本机桌面安装版打开 `observation/temper/index.html`。重建离线报告时，在引擎仓库运行 `python3 examples/temper_report.py <mcfx路径> <素炎批次目录> <霜雷批次目录> <四路批次目录> <校准批次目录>`。各批次的 ZIP 必须与原采集时完全相同。
