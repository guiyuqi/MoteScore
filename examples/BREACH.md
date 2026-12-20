# 实战基础特效合集Ⅵ · 破阵

Studio 0.24.0 · Minecraft Java 1.21.8

这组练习用一个收势图案和一道剑气，分别演示站位、时间、高度和重复命中。紫点标出训练目标，青白色标出攻击轮廓，金色闪光表示受击。要确定哪次攻击命中了谁，请看「调试」中的判定行。粒子可以持续到后续几刻。

## 先试一次断点

1. 在首页打开「破阵 · 技能调试 → 交叉攻击」。把播放头移到第 16 刻，选择「调试 → 第 2 路」。T1、T3、T4 命中，T2 在范围外。
2. 把条件换成「重复保护」，点「下一处断点」。第 20 刻再次扫到 T1，保护生效。切换施法者，对照同一目标在其他路的记录。
3. 勾选「断点」，按空格继续，播放会在下一个匹配刻暂停。按左右方向键逐刻检查。可加「仅选中轨」和「指定目标」缩小范围。点时间轴下方的目标行可定位。
4. 切到「及时撤离 → 目标」。把 T1 的终点从 Z = 7 拖回 Z = 4，或输入数值。回到第 16 刻，T1 从范围外变成命中。Ctrl+Z 撤销整次拖动。拖动默认吸附 1/64 格，按住 Shift 为 1/16 格。高度用 Y 调整。

断点只影响编辑器播放，保存和导出时不会暂停游戏。调试器也能检查「霜印」的飞行命中、撞墙、丢失、打断和强度不足。某个条件在整段排练中都不成立时，「下一处断点」不可用。

## 五个可单独编辑的样例

每行统计一次完整排练。前四行各一轮，交叉攻击共六轮。判定数包括范围外、高度差和重复保护。

| 样例 | 文件 ID | 判定 | 命中 | 保护 | 观察重点 |
|---|---|---:|---:|---:|---|
| 正面群击 | `brfront` | 4 | 3 | 0 | 三名正面目标，背后有一名对照 |
| 及时撤离 | `brexit` | 2 | 1 | 0 | T1 在第 16 刻已走出剑气，T2 留在原地 |
| 边界判定 | `bredge` | 5 | 2 | 0 | 半径 5 格和高度差 1.5 格均含边界，各超出 1/64 格就失败 |
| 多段保护 | `brmulti` | 8 | 4 | 3 | 第 16、20、24、28 刻检测，冷却 8 刻，第二名目标中途进入 |
| 交叉攻击 | `brcross` | 288 | 54 | 78 | 四路同时扫过四个目标。每路只命中同一目标一次，各路独立 |

Windows 工具包中的 `examples/breach/` 保存带素材副本的技能文档，`demo-project/content/mcfx-skills/` 中的工程版引用同一工程素材。`samples/breach/` 下的 ZIP 可分别放进测试世界的 `datapacks`。重载后站在空地运行对应的指令。

```mcfunction
/function fxbrfront:spawn
/function fxbrexit:spawn
/function fxbredge:spawn
/function fxbrmulti:spawn
/function fxbrcross:spawn
```

## 从头搭建

1. 在技能编辑器中加入图案 `brfocus` 作收势，持续 15 刻。选「素材 → ＋ 区域」，事件来源选收势结束，相对延时 2 刻。时间从 0 开始，收势在第 14 刻结束，横扫在第 16 刻启动。
2. 选择扇形，半径 5，张角 100°，高度差 ±1.5 格，高度偏移 0。圆形适合落点，直线适合前方走廊。区域从第 0 个局部刻开始检测，持续 13 刻、间隔 4 刻可产生四次检测。取消「每个目标只命中一次」可设置冷却。
3. 在「目标」添加静止或移动对象。坐标相对施法队列中心，Z 正向朝前，起终点间按移动时长做直线插值。复现交叉攻击时用 4 名施法者、间距 3 格、内收 38°、持续 9 刻、间隔 4 刻、每目标一次。排练设 6 轮、轮长 44 刻。
4. 在「调试」检查第 16、20、24 刻。关闭「绘制轮廓和受击闪光」或降低粒子预算，比较判定行。测试发布时可再次采集，或把匹配的 `profile.zip` 直接拖入技能窗口。出现差异时，优先检查第一处有刻号的差异。

## 游戏接入

- `spawn` 使用排练目标，`external` 把判定交给外部战斗系统，两者都不会执行区域受击函数。五份样例没有伤害函数。
- `live` 由施法实体执行。以 `fxbrmulti` 为例，给候选实体加 `fxbrmulti.hurt`，运行 `execute as <施法实体> at @s run function fxbrmulti:live`。施法者和运行时自有实体会被排除。每个有效受击者分别执行已配置的函数。`@s` 是受击者，`#victim fxbrmulti.b` 是它的绑定编号。函数的执行位置在区域中心，需要在目标脚下执行时用 `execute at @s`。只使用可信函数。
- 新的 `zone` 取目标脚下坐标，沿用「追猎」的 1/64 格判定网格，先检查高度，再检查平面范围与冷却。冷却独立于其他施法、其他区域和其他目标。0 表示本次片段只允许命中一次。旧 `area` 仍按原来的球形判定工作。需要逐目标记录时，选择「改用平面圆形判定」，再确认高度差。
- 最多 16 路、12 个排练目标、每轮 16,384 次区域检查。服务端每次排练最多保留 4,096 条明细。若记录截断，请分批采集。实机对照核对包摘要、每刻粒子包与请求量、事件计数以及每条区域结果。只要记录不完整就无法判为一致。任意外部函数的副作用和客户端像素不在此项比对内。

## 复现实测

在引擎仓库运行 `cargo run --locked --example breach` 可从预设重建五份独立文档。用命令行查看第一轮事件与区域明细，或核对对应批次的回放。

```text
mcfx skill examples/breach/brmulti.skill.json --timeline
mcfx skill examples/breach/brcross.skill.json --profile observation/breach/stress/profile.zip
```

以下命令从已配置 Observer 客户端和专用测试服的 Minecraft 工作区根目录运行。可先用 `python3 mc-tools/mc.py engine examples` 构建示例数据包。

```bash
python3 -u mc-tools/mc.py server lab profile mc-tools/particle-engine/dist/breach/brfront-1.21.8.zip mc-tools/particle-engine/dist/breach/brexit-1.21.8.zip --views detail,top --aim 0.8 --ticks 0,6,12,15,16,17,20,24,28,34,43,143 --tail 100 --runs 1
python3 -u mc-tools/mc.py server lab profile mc-tools/particle-engine/dist/breach/bredge-1.21.8.zip mc-tools/particle-engine/dist/breach/brmulti-1.21.8.zip --views detail,top --aim 0.8 --ticks 0,6,12,15,16,17,20,24,28,34,43,143 --tail 100 --runs 1
python3 -u mc-tools/mc.py server lab profile mc-tools/particle-engine/dist/breach/brcross-1.21.8.zip --views top,wide --aim 0.8 --ticks 0,6,12,15,16,17,20,24,28,36,43,60,112,196,263,363 --tail 100 --runs 1
```

2026-12-20 的三批记录分别为 `20261220-122858-262622`、`20261220-123016-005251` 和 `20261220-122554-811829`。每个样例用两个机位，各做一次精确回放和一次实时回放。合计 20 次回放、3,760 刻（含每次 100 刻余辉）、1,228 条区域明细，未发现差异。交叉攻击单次排练有 24 次施法、7,662 个粒子包。俯视与广角精确回放的存活峰值分别为 814 和 834，余辉段结束后均已清空。

原始回放与离线图表保存在本地工作区 `dist/studies/breach/`，单独随实测记录交付。桌面本地安装版从 `observation/breach/index.html` 进入，选择案例、机位和施法者，点刻号即可对照。
