# 让 Agent 与 Studio 在同一工程工作

MCFX 0.73.0 内置本地 MCP 服务。客户端启动 `mcfx.exe mcp` 子进程，经标准输入输出交换 JSON-RPC 消息。它调用 Studio 共用的工程、采样和编译代码。无需启动图形窗口或开放端口。服务读取指定工程中的文件，也能接收明确传入的草稿文档。它无法自动访问窗口里尚未保存的内容。首次使用请看[连接步骤](#首次连接)。

## 0.73 让 Agent 试画几种鱼尾

### 直接试画手头的草稿

在 Studio 里画到一半也能试算。原稿留在窗口中，Agent 用默认的只读连接即可。

1. 打开「形状 → 书写笔 → 编辑已有 → 节奏 → Agent 协作」，点「复制本次草稿」。复制内容包括当前图案的完整文档和预算，请只交给可信任的 Agent。
2. 请 Agent 把剪贴板上的整个 JSON 对象作为 `cadence_compare` 的 `draft` 参数，保留 `document` 字符串原文，按下文的方法试算。选好后调用 `cadence_preview`，单独返回 `studio_patch` 对象。该对象只含作品 ID、格式、摘要和变更图层的节奏。
3. 把这个对象粘贴回原窗口，点「预览候选」。展开参数变更核对设置。转动主视口、拖动播放头，左右查看同一视角下当前与候选的发射点。这里只画变更图层的新点，每侧最多显示 1,024 点，历史余辉可在采纳后按 F6 查看。
4. 选「采纳节奏候选」会把所有图层的节奏改动合为一次编辑。Ctrl+Z 可撤销，Ctrl+S 才保存。也可粘贴另一份候选继续对照，或点「清除交接」结束。

Studio 会核对本次复制的摘要、工程、图案、预算和候选内容。更换作品、重新复制或修改原稿后，请用新草稿试算。每次回传限 64 KiB 和 16 个变更图层。预算超限时查看 `studio_blocked`，未形成补丁时查看 `studio_note`。草稿的 `eligible` 始终为 `false`，即便连接具有写权限也不能由 `cadence_apply` 写入同名工程文件。

### 在已保存的工程上试画

先使用默认的只读连接。试着给 Agent 这样的任务。

> 在星图工坊打开“点睛 · 随势” edge_a，保留原稿。用四点保底和轮廓模式分别试画两条尾线，峰值不超过 42，全程不超过 4,546 条粒子命令。检查第 254 和 258 刻，特别留意侧面和出借预算的时刻，再给我一个值得去 Studio 看看的方案。不要保存、构建或安装。

### 第一步　从同一份原稿试画

在 `tools/call` 的 `params` 中传入下列内容。`emitters` 只选择尾线。每个 `settings` 只覆盖指定字段，保护段、画笔、其他图层和动画都会保留。传入 `pins` 或 `boundaries` 会替换对应数组。

```json
{
  "name": "cadence_compare",
  "arguments": {
    "id": "edge_a",
    "emitters": ["tail_high", "tail_low"],
    "limits": {"peak": 42, "total": 4546},
    "variants": [
      {"name": "四点保底", "settings": {"minimum": 4}},
      {"name": "衡锋", "settings": {"mode": "contour"}}
    ]
  }
}
```

这两组参数分别对应随包 `edge_b` 和 `edge_c` 的图层，试算期间工程里不会多出新文件。返回的 `baseline` 为此次输入的指标，`variants` 按输入顺序逐项返回 `metrics`、`proposal` 及能否采纳的 `eligible`。参数错误的方案只返回 `index` 和 `error`，不会取消其他方案。每次可试 1 到 6 组参数，选择 1 到 16 个不重复的图层。用 `schema_get` 的 `pattern` 查询 `$defs.cadence` 下的可用参数。

| 要比较的内容 | 读哪里 |
|---|---|
| 作者设定的预算与发布差异 | `source` 是单实例发布筛选前的需求。`near` 应用该图案的近景预算。分别核对 `peak_sites`、`particle_commands`、`requested_particles` |
| 存活数量 | `lifetime` 给出筛选前的预计峰值 `expected`、90% 模型区间 `lower` 至 `upper` 和建议余量 `reserve`。`stress` 另算下一批提前到达的压力情景 |
| 运动与借点 | `layers` 中的 `empty_after`、`borrowed`、`worst_lag_tick`、`speed_peaks`。查看每层 `note` 与全局 `warning`，尤其注意未参与调配或回退的区间 |
| 轮廓预测 | 支持轮廓检查时，`layers[].contour` 分列 `world`、`front`、`side`、`top`。`gap_before` 是该方案启用调配前的固定排程平均缺口，`gap` 和 `variation` 为活动刻的优化后平均缺口及相邻波动。`longest` 和 `worst_tick` 标出最长连续缺口和出现时刻 |

预测值是轮廓长度的比例，不能直接当作 Observer 实拍的像素缺口率。用这个结果筛选候选，再到 F6 及实机查看。`eligible` 只表示该方案可交给有写权限的会话采纳，不能代替视觉判断或授权。

### 第二步　检查单刻，继续迭代

```json
{"name":"cadence_preview","arguments":{"proposal":"填入衡锋的 proposal","tick":258}}
```

`metrics.frame` 返回该刻近景实际发射量和至多 128 个落点。`layers[].contour.frame` 中的数组依次为世界、正面、侧面、俯视。`moves` 展示该刻涉及的至多 16 笔调配，带出借刻 `from`、接收刻 `to`、数量、收益和代价。`truncated` 表示还有未列出的条目。改查其他刻时复用同一个 `proposal`。

若侧面出现明显断线，可以沿用刚才的候选，只调观察方向与前瞻。下一轮的 `baseline` 就是上一轮选中的方案。

```json
{"name":"cadence_compare","arguments":{"proposal":"填入衡锋的 proposal","emitters":["tail_high","tail_low"],"variants":[{"name":"保护侧面","settings":{"view":"side","forecast":6}},{"name":"保护最差角度","settings":{"view":"worst","balance":0.65}}]}}
```

- 输入从 `id`、`proposal`、`document` 和 `draft` 中选一。传入 `id` 时可附 `pattern_get` 的 `revision`，确保从已读到的版本开始。若从 Studio 复制了草稿，请把示例中的 `id` 换成 `draft`，并根据实际图案调整 `emitters` 与 `limits`。
- `document` 接受由创作者明确提供的完整图案草稿，按默认发布策略试算。可以对候选调用 `cadence_preview` 并设置 `include_document` 为 `true`，取得可另存为 `.mcfx.json` 的完整文档。草稿及其后续候选只能试算，不能通过 `cadence_apply` 覆盖同名原稿。
- 采纳时默认限制原稿的命令数和粒子请求数，各自的总量与峰值均不能增加。`limits.peak`、`limits.total` 可收紧命令预算，另可设置预计在场上限 `alive` 和压力上限 `stress`。从候选继续试算时继承原限制，只允许收紧。超限仍可检查，`blocked` 会列出原因。

### 第三步　采纳或撤销

只读阶段可随时结束。准备写回时请先在 Studio 保存手上的改动，再用[授权编辑](#授权编辑)连接重新试算。仅在确认要采用该候选后运行下面的调用。

```json
{"name":"cadence_apply","arguments":{"proposal":"填入选中的 proposal","revision":"填入 cadence_compare 顶层 revision"}}
```

写入只涉及已保存的源图案。原始文件、解析共享行为与子图案后的版本、独立预算文件都要与试算时一致。遇到冲突，请重新读取最新图案并试算。采纳后重新在 Studio 打开作品核对。`built=false` 表示尚未重建游戏文件。

```json
{"name":"cadence_undo","arguments":{"undo":"填入 cadence_apply 返回的 undo","revision":"填入同一次采纳后返回的新 revision"}}
```

撤销会检查采纳后的版本，再按原字节恢复源图案。若连续采纳多个方案，按相反顺序撤销。不会回滚已导出的文件。会话只保留最近 12 个有效候选及最多 8 个撤销记录。关闭进程、重连或记录过期后，这些凭据随之失效，已保存的工程改动会保留。

## 0.41 工程行为

在星图工坊调用 `project_list`，查看 `behaviors`。用 `behavior_get` 传入 `{"id":"current"}`，会返回共享动作、引用图案 `users` 和版本摘要。用 `asset_catalog` 查看 `行为/current` 与 `图案/river`、`图案/reed` 的双向关系。结构可查 `schema_get` 的 `behavior` 与 `pattern`，行为定义复用后者的 `$defs.behavior`。

`pattern_get` 会加载共享动作并保留局部参数。编辑局部运动只改 `emission.behaviors`，保留 `behavior_link.base`。允许写入时用原修订号提交 `pattern_put`。其他人更改共享动作后，旧修订会失效。要修改共享动作本身，请在 Studio 工程的「发射 → 行为 → 资产」里查看引用并确认更新。

## 0.38 拼接与整笔编辑

示例工程的 `fan`、`silk` 和 `halo` 是独立图案。读取 `pattern_get` 后保留源面的 `seam`、文档级 `routes` 和各段的原始顺序。改整笔时编辑对应 `style`，改局部时只改 `parts` 中对应的路径和遮罩。`branch.parent` 指向纹路 ID。不要把求值后的局部色层和折算后的分支时钟写回源面。预览第 76 或 80 刻的峰值分别为 448、240、449。连续性检查入口位于 Studio 的「绘色 → 检查」。

## 0.37 曲面绘色与流光

用 `pattern_get` 读取示例工程的 `glow`、`glint`、`pollen`，通过 `schema_get` 的 `pattern` 检查颜色图层。源面上的 `source.settings.paint` 自下而上合成。编辑特定色层时保留其余图层、遮罩、曲面参考网与关联副本。向预览请求第 72 或 105 刻，核对图案包的峰值分别为 449、243、415。只有可见描线需要从面点数中预留采样。要维持预算，先试着加宽光带或调节描线分配。

## 0.36 组合造型

Schema 1 图案可以包含关联副本、共边和控制点权重。通过现有工程、分析、帧预览和发布接口读取时，给出未展开的源面和 copies，预览及负载由相同引擎展开。只在明确要独立编辑时解除关联。结构、时间范围和数量边界见 EFFECT-SCHEMA.md。样例 ID 为 wing、airwing、flora。

## 0.35 形变曲面

在示例工程用 `pattern_get` 读取 `petal` 或 `petal_s`。图层的 `source.kind` 为 `surface`。可通过 `schema_get` 的 `pattern` 查看控制网、采样方式与形变帧。移动花瓣时编辑 `settings.keys` 中对应 tick 的 net，保留 `reference` 以维持采样点身份。写回时遵守原有 revision 校验。相同点数的点云目标可用每帧的 offsets 表示。

## 0.34 碰撞与视觉回归

`trial_plan` 的 `collisions.frames` 仅列含飞行物的刻。每支箭给出起终点、半径、障碍时刻、停止时刻和候选目标。用 `entry / subticks` 读取该刻内的首次接触比例。受击对象的 `actor` 是战场角色的零基下标，`target` 是这一箭的一基靶号。预算峰值、逐刻估算和超限时刻在 `collisions.budget`。

可选布尔参数 `visual_check` 会在临时副本上跑十组视觉回归。成功返回 `visual_check.variants` 和事件摘要，失败返回出错参数组。适合在保存作品前或发布前调用。大工程建议按需开启。

## 检查预警与区域结算

在「星图工坊」给 `trial_plan` 传入 `{"id":"bwallf"}`。查看 `warning_checks` 中每次触发的起点、锁定、预计结算、实际检查刻、位置误差、转角、命中和末帧覆盖。逐刻的 `warning_ticks` 按轨道汇总边界、屏蔽、实发和预算数据，`summary.warnings` 汇总全场。无预警时两个数组为空。这里的检查是本地模拟。实机数据请在 Studio 载入对应的 Observer 档案，或为 CLI 增加 `--profile`。

修改时只需更改 `zone.region`。预警轨 `action.area` 引用区域 ID，区域轨的 `after` 指向预警，`on` 为 `end`，`delay` 为 0。绑定写在预警轨上。只调装饰时使用 `warning.scale` 或视觉轨上的 `fit`，后者引用区域 ID。

## 读取走位和空间判定

`trial_plan` 对共享战场还返回 `spatial`。在星图工坊试 `{"id":"ewallf"}`，定位第 15 刻撞墙的记录。传入完整文档时可编辑 `field.actors[].keys`、`field.actors[].face`、`field.space.obstacles`、`field.space.bindings` 和 `field.rules`。绑定先按技能 ID，再按轨道 ID 查找。时刻使用整数游戏刻，角色和障碍下标从 0 开始。结构以 `schema_get` 的 `trial` 为准。采集真实场地使用本机 Observer。

## 读取战场、角色与事件

`trial_plan` 仍然接受工程 ID 或完整文档。传入 `{"id":"csplitf"}`，检查 `battle.receipts` 的 `index`、`result`、`tick`、`target`、`ready`，可看到 `cast, state, cast, state`。`battle.changes` 记录第 20 刻附加和第 22 刻消耗。`battle.accepted` 把 `lanes` 映射回原始请求，`battle.targets` 把每条技能的局部靶标映射回角色。输入与角色下标从 0 开始，状态通道 1–4，0 表示无条件。`schema_get` 的 `trial` 包含可选的 `field`。原来的独立技能组省略这个字段即可。

## 查找技能与预演技能组

`project_list.trials` 列出技能组。`asset_catalog` 返回按类型和标识索引的素材、工程直接引用 `uses`、反向引用 `used_by` 及异常 `problem`。`trial_plan` 接受 `id` 或完整 `document`，返回 `summary`、`revision`、`dependencies` 和逐次施法的 `lanes`。两者都是只读工具。星图工坊可用 `{"id":"tduelf"}` 测试，预期 8 路、16 次区域判定，其中 12 次命中。`schema_get` 支持 `trial`。

## 预演多人自由施法

使用 `schema_get` 查询 `melee`。只读工具 `melee_plan` 接收完整战斗工程或录像对象 `document` 和可选的绝对 `tick`，返回 `digest`、`summary`、事件名称表 `events`。指定刻数后还会返回 `tick.actors`、`marks`、`casts`、`order` 和 `events`，可按施法编号定位当刻分配或碎印。传入录像时会重新模拟，拒绝与输入不一致的逐刻结果。

把 `examples/melee/micef.melee.json` 的对象作为 `document`，传入 `"tick":13`，应看到针对角色 3 的命中和碎印。输入中的施法者、目标和技能数组下标从 0 开始，事件的 `target` 从 1 开始，0 表示无具体目标。`marks` 为到期刻，到期当刻即失效。此工具只做预演，不向服务器提交命令。

## 检查联合编排

`schema_get` 支持 `accord`，其中的 `skills` 按同目录 `skill-v1.schema.json` 解析。只读工具 `accord_plan` 接收完整 `document` 对象和可选的绝对 `tick`、`stagger`（0–64 刻）。例如以 `examples/accord/araidf.accord.json` 内容为 `document`，请求第 16 刻。`summary` 包含峰值和首次保底不足刻，`cues` 给出调整后的时间。`allocation.lanes` 与 `summary.members` 同序，`order` 给出当刻调度顺序。联合预演只读取所连工程中的引用，不会写回文件。

## 读取轨迹和样式

先从 `project_list.styles` 查找共享 ID，使用 `{"name":"style_get","arguments":{"id":"ivory"}}` 读取文档和文件摘要。`schema_get` 支持 `style`。共用样式随技能解析为快照，`skill_plan` 返回的依赖中包含样式版本。

在示例工程读取 `pattern_get` 的 `shlift` 可见 `source.kind = "trajectory"`。轨迹直接填写 `settings` 中的数值、颜色和造型帧。读取 `shfour` 第 17 刻可以核对四路结果。`paint_slot` 从 1 开始，调试输出中的 `slot` 从 0 开始。共享样式在 Studio 内保存，MCP 提供只读查询。

## 查找可用粒子

`particle_catalog` 是只读工具。无参数返回 114 项。`{"name":"particle_catalog","arguments":{"query":"渐变","writable_only":true}}` 可按中文名称、分组或 ID 检索。可输出的 20 种带有可直接使用的 `output`、所属队列和可选资源。`writable=false` 仅可查阅。

调用 `skill_plan` 查询 `txfour` 的第 17 刻，可从 `summary.particles.types` 和 `summary.particles.queues` 读取整场各类型的命令、请求和队列峰值。`summary.area_hits` 统计的是范围命中。

## 检查技能画质

调用 `skill_plan`，参数为 `{"id":"vcurved","tick":16}`。`summary.quality` 给出全程保底批数、首次不足的轮内刻、保底峰值和分级减少的点数。`quality.levels` 依次列出本刻极简到原始的五组新增视觉命令。该例为 `[4,1,5,9,0]`，加上判定与目标等固定开销，本刻共 23 条。`source_sites` 在曲率采样后统计。若要计入采样本身的收益，另读 `vcurver`。旧技能没有 `quality` 字段。

## 检查技能

用 `project_list.skills` 发现技能，`schema_get` 的 `kind` 填 `skill`。`skill_plan` 读取磁盘上的素材，解析锁定版本与场景图案，接受整段排练的绝对刻号，按轮内时刻返回轨道事件。`summary` 覆盖全部排练轮次，`summary.revision` 标识解析后的版本。仿真中的实体编号只在该次预演内有效。

例如查询 `{"name":"skill_plan","arguments":{"id":"brcross","tick":64}}`，得到第二轮第 20 刻的 16 条 `area_decisions`。`slot`、`track` 和 `target` 从 0 开始，分别指施法者、轨道和目标。`feet` 表示脚下位置，`pivot` 为判定原点和朝向，`verdict` 取 `hit`、`outside`、`height` 或 `repeat`。`power_skips` 给出强度不足而跳过的轨道。

```json
{"name":"skill_plan","arguments":{"id":"icemove","tick":24}}
```

`events` 中应有 `arrow` 的 `hit`，`tick` 包含分段、接触与命令统计。改查第 34 刻可见区域与冰刺开始。该工具只读。

## 检查连锁

```json
{"name":"flight_plan","arguments":{"id":"chain","tick":8}}
```

用 `document.shots[].links` 查触发入口，`document.chain.assets` 中的 `links` 表示后续事件。`summary.chain` 返回整轮或全程统计，`tick.chain` 只在该刻有活动时出现。`tick.chain.traces` 给出本刻实际播放项的路号、素材、局部时刻、起止位置与结束原因，可用于检查子弹路径。示例第 8 刻预订 7 个子效果，其中包含尚未亮起的延迟项。全程应完成 17 个。`blocked` 是限额拦截，`skipped` 是概率跳过，两者均不计入 `dropped_sites`。`flight_plan` 只读，编辑请使用 Studio 或修改工程中的飞行文档副本。

## 检查飞行物

`project_list.flights` 列出 `content/mcfx-flights/*.flight.json`。示例工程提供 `chain`、`seeker`、`volley` 和 `range16`。用 `schema_get` 读取 `flight` 格式，再通过只读工具 `flight_plan` 检查指定刻。多轮测试可传入整个播放区间内的零基刻数。

```json
{"name":"flight_plan","arguments":{"id":"volley","tick":0}}
```

`document` 返回作品，`summary` 给出全程粒子指令、事件与检测总量。`tick.contacts` 返回从 1 开始的路号、接触点与靶序号。例子中第一刻应有六路活跃和一次射线撞墙。`probes` 是分段检测数，`commands` 是视觉指令数。实战碰撞取决于游戏世界。

## 检查战斗编排

0.20 随附的 `demo-project` 可以直接试算十实例的 `hunt`。用下面的参数调用 `tools/call`，将 `tick` 分别换成 19、20、30，比较 `tick.anchors`。`slot` 从 1 开始，`sample` 包含排练施法者、目标、判定坐标系和锁定状态，位置包含实例偏移。`hit` 仅在有区域判定的时刻返回布尔值，其余为 `null`。实机采样时的活动实体以游戏端为准。

```json
{"name":"battle_plan","arguments":{"id":"hunt","tick":30}}
```

0.19 的 `battle_plan` 在 `summary.visibility` 给出逐实例覆盖率所需的计数。先检查 `guard_failed` 和 `missed_frames`，再按 `first_miss` 取对应 `tick`，查看 `missed`、`culled` 与 `reserved`。`casts[].min_points` 只对动态版生效。`.practice.json` 供 Studio 继续编辑，Agent 使用旁边的标准效果、场景和战斗文档。

`project_list` 的 `battles` 列出工程内 `content/mcfx-battles/*.battle.json`。用 `battle_plan` 比较同一份文件的原始版、静态优化版和动态调度版。只读试算按近景处理。工具返回 `document`、`summary` 和可选的 `tick` 记录。`tiers` 在逐刻记录中按槽位列出当前档位，0 表示停发，1–4 表示轮廓到完整，空值表示本刻无粒子点。示例应得到五个同时活跃的实例。

```json
{"name":"battle_plan","arguments":{"id":"eclipse","mode":"dynamic","tick":88}}
```

## 检查交互式场景

在星图工坊对 `verdict` 调用 `scene_plan`，查看 `runtime.demos` 中各条路线的时长、发射量与事件计数。用 `scene_frame` 复核单帧。省略 `demo` 时按主轨时刻和默认参数采样。指定 `demo` 后，`tick` 表示实播时刻，返回的 `position` 是主轨位置，`callbacks` 是这一刻触发的回调 ID。服务不执行游戏函数。

```json
{"name":"scene_frame","arguments":{"id":"verdict","demo":"long","tick":310}}
```

此时主轨应在第 70 t。改为第 468 t 时应看到 `impact`。改用 `break` 的第 78 t，主轨直接进入第 240 t 的打断段。

## 首次连接

1. 解压整个工具包。双击 `mcfx-studio.exe`，在首页点「打开随附的星图工坊工程」，或打开自己的 `project.json`。工程目标为 Java 1.21.8，数据包格式为 81。
2. 点「复制 Agent 配置 · MCP 只读」，将配置放入所用客户端的本地 MCP 设置。使用其他配置格式时，分别填入命令和参数。路径要能被运行 Agent 的系统访问。工具包移动后重新复制。
3. 重连后先让 Agent 调 `project_list`，应返回 `writable=false`。星图工坊的图案、场景、动作和战斗演示等内容以返回的工程清单为准。用以下任务试用。

> 打开 twins，试算智能分配。列出四个观察位置的命令峰值、降档的片段、预计单类存活和保守上界。用第 170 tick 确认落地时刻，保持所有文件不变。

下面的示例假定解压目录为 `C:\MCFX`。客户端自行启动服务，手动运行后等待输入属于正常行为。

```json
{
  "mcpServers": {
    "mcfx": {
      "command": "C:\\MCFX\\mcfx.exe",
      "args": ["mcp", "--project", "C:\\MCFX\\demo-project"]
    }
  }
}
```

## Pattern 与自动化

读取 `astral` 后查看 `clips[].automation`，再读取 `dial` 的 `parameters`。每条曲线使用源 tick 和数值，片段可提供常量或升序的关键帧。先预览第 122 tick，再比较改动前后的负载与画面。编辑一段时修改该 Clip 的参数。改源会影响所有引用，先核对其他场景。字段见 `examples/ASTRAL.md`。

## 编排事件与画质

读取 `scene_get` 后，编辑 `cues` 和各片段 `link` 时同时更新 `start`。它必须等于事件的 `tick` 加相对 `offset`，关联片段不能再设独立的 `window`。片段 `quality_keys` 按单次片段内的 `tick` 严格递增，`quality: null` 恢复基础画质。用 `scene_plan` 校验草稿，再用 `scene_frame` 比较节点前后。`resonance` 的地阵和星翼分别在片段内 35 t 和 22 t 切换，对应同一全局时刻。实机采样在 Studio 或本机 CLI 显式启动，MCP 不执行外部命令。

## 二十个只读工具

| 默认工具 | 输入与返回 |
|---|---|
| `project_list` | 空对象。返回工程、命名空间、版本、Pattern、场景、飞行和战斗 ID 列表、写权限 |
| `schema_get` | `kind` 取 `pattern`、`scene`、`battle`、`flight`、`skill`、`style` 或 `budget`。最后一个是单效果预算，场景预算在 `scene` 内 |
| `cadence_compare` | 在原稿、候选或草稿上试算多组节奏参数，返回候选和逐层指标 |
| `cadence_preview` | 按候选检查单刻和调配明细，可选返回可编辑文档 |
| `particle_catalog` | 按 `query` 搜索粒子，可用 `writable_only` 过滤 |
| `asset_catalog` | 列出工程级素材引用和缺失项 |
| `trial_plan` | 传技能组 `id` 或 `document`，可加 `visual_check` 检查视觉采样对判定的影响 |
| `melee_plan` | 验证多技能战斗文档或录像，可加 `tick` 检查单刻 |
| `behavior_get` | 输入 `id`，返回共享行为、引用者和版本 |
| `pattern_get` | `id`。返回 `document`、`revision` 和独立预算 `policy` |
| `style_get` | 输入 `id`，返回共享样式文档与文件摘要 |
| `accord_plan` | `document`，可选 `tick`、`stagger`。返回联合预算、片段时刻和分路占用 |
| `skill_plan` | `id`，可选 `tick`。返回技能、解析版本、依赖、单刻事件上下文、区域判定和强度跳过记录 |
| `flight_plan` | `id`，可选 `tick`。返回飞行文档、全程成本和单刻事件、候选与分段计数 |
| `battle_plan` | `id`，可选 `mode`（`full`、`static`、`dynamic`）和 `tick`。返回近景并发试算与回调统计 |
| `scene_get` | `id`。返回主轨 `document` 和 `revision` |
| `scene_plan` | `id` 与完整场景 `document` 二选一。可传 `"segments":true` 尝试分段恢复细节。返回 `before`、`staggered`、`after`、`observers`、`together`、依赖与两个候选文档 `scene` 和 `staggered_scene` |
| `scene_frame` | 同上，另传 `tick` 和可选的 `observer`，均从 0 开始。默认近景。返回单实例本帧命令数、请求数和最多 256 个发射点。`truncated` 指示截断 |
| `publish_plan` | `scenes` 为 1 至 64 个不同的场景 ID。可选 `heap_mib` 和 `compare`。返回引用关系、剔除项、静态加载成本、播放命令和发布摘要 `revision` |
| `project_check` | 空对象。检查工程生成物、依赖与函数标签，未构建或内容过期时会报错 |

例如在 `tools/call` 的 `params` 中检查智能版第三个观察点的落地一帧。

```json
{"name":"scene_frame","arguments":{"id":"twins_smart","tick":170,"observer":2}}
```

## 授权编辑

在 `args` 末尾加入独立参数 `"--write"` 并重连，才会增加六个工具。权限作用于配置指定的工程，建议首次用随附工程的副本练习。

- `cadence_apply` 和 `cadence_undo` 用于采纳与撤销当前会话里的节奏方案。
- `pattern_put` 和 `scene_put` 接收完整的 `document` 与 `revision`。新建传 `"new"` 并使用未占用的 ID，更新需传对应 get 工具返回的原文件 SHA-256。单效果预算文件保持不变。场景中的各个 `effect` 必须已经保存在同一工程。
- `project_build` 接收空对象。它重建工程中受 MCFX 管理的函数、清单与加载和每 tick 的标签，再检查结果。它不会安装到游戏或执行服务器命令。
- `publish_zip` 需要 `scenes` 和 `publish_plan` 的 `revision`，只写工程的 `dist/mcfx/`。返回的 `output` 相对工程根目录，`checked` 表示已核对 ZIP。它不会修改完整工程包或直接对外上传。

### 让 Agent 发布智能版

先在 `tools/call` 里预检，核对 `patterns`、`omitted_scenes`、`load` 和 `full_load`。

```json
{"name":"publish_plan","arguments":{"scenes":["twins_smart"],"heap_mib":1500,"compare":true}}
```

在启用写权限的服务中，把返回的 `revision` 原样传入下一步。若内容已变更，重新预检并检查差异。说明见 [按场景发布](PUBLISH.md)。

```json
{"name":"publish_zip","arguments":{"scenes":["twins_smart"],"revision":"替换为预检返回的完整摘要"}}
```

### 让 Agent 修改编排

推荐先用 `scene_get` 读取 `twins`，把副本 ID 改成 `twins_take2` 并调整预算，交给 `scene_plan` 试算。检查 `after.within_target` 和 `after.queue_risk`，再把返回的 `scene` 交给 `scene_put` 并传 `"new"`。需要重建整个工程时再调用 `project_build`。在 Studio 首页点「刷新工程列表」后打开新场景。只修改了源效果时，也可以在场景的「导出」页左下角展开「场景另存、刷新引用与完整构建」，点「刷新引用」，这会清空场景撤销历史。

若遇到版本冲突，重新获取最新文档，合并要保留的修改。场景版本只覆盖场景文件，依赖效果的摘要在试算结果 `dependencies` 中。跨文件编辑需逐个保存，中途可再次试算。服务没有删除、任意路径读写、执行脚本或修改客户端全局配置的工具。

## 对接细节

使用 [MCP 初始化流程](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle)、[stdio 传输](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) 和 [工具调用](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)。默认协商 2025-11-25，也接受 2025-06-18、2025-03-26 和 2024-11-05。`initialize` 后发送 `notifications/initialized`，再调 `tools/list` 与 `tools/call`。每行一个 UTF-8 JSON 对象，单条请求上限 8 MiB。客户端应同时检查 JSON-RPC 错误与工具结果中的 `isError`。返回值在 `structuredContent` 中，`content` 也提供文本副本。关闭标准输入即可退出。
