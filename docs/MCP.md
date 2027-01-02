# 让 Agent 与 Studio 在同一工程工作

MCFX 0.93.0 内置本地 MCP 服务。客户端启动 `mcfx.exe mcp` 子进程，经标准输入输出交换 JSON-RPC 消息。它调用 Studio 共用的工程、采样和编译代码。无需启动图形窗口或开放端口。服务读取指定工程中的文件，也能接收明确传入的草稿文档。它无法自动访问窗口里尚未保存的内容。首次使用请看[连接步骤](#首次连接)。

## 0.93 挂点、运动事件与智能复测

打开带有示例的工程。先看「剪水」第 61 刻到第 91 刻，`wake` 指向组件。返回的 `hits` 列出全片触发点、成员、响应区间和兑现量，`frames` 只显示采样刻实际使用的序号。一次触水可同时启动水纹和水珠。

```json
{"name":"ride_read","arguments":{"id":"skim93","wake":"swift","ticks":[60,61,73,90,91]}}
```

在「燕阵 · 错影」加一道水纹。第 120 刻应当触水。使用相同规则名会整体替换该规则。删除时用 `remove_wake`，`rule` 只填规则名。完整参数见[运动事件](WAKE93.md)。

```json
{"name":"ride_edit","arguments":{"id":"yz93_b","wake":"swift","ticks":[119,120,121,127],"edits":[{"op":"wake_rule","id":"swift","rule":{"id":"glaze","members":["jade"],"kind":"plane","center":[0,2.2,0],"start":84,"end":136,"duration":28,"pattern":"ring","points":5,"size":1.42,"scale":0.53,"color":[0.21,0.95,1]}}]}}
```

复测已保存的工程时直接填 `id`。比较新提案时用 `ride_preview` 审阅，然后把下例的 `id` 换成 `proposal` 和返回的令牌。将 `renderer` 改为 `complementary` 可生成独立的光影计划。相同 tick 的多次接触共用一张照片。

```json
{"name":"ride_retest","arguments":{"id":"skim93","wake":"swift","views":["front","side","top"],"renderer":"vanilla","shot_budget":12}}
```

- `mcfx-motion-plan-v1` 先找原稿与候选中的接触前一刻、接触刻、响应起止、中段、粒子调配峰值和余辉。优先保留无预算的响应、局部退化和混叠高峰。`shot_budget` 为 1–48 个不同采样刻。每个机位执行原稿 → 候选 → 原稿三轮。`include_inputs` 可携带编译用的两份源文。
- MCP 只排计划，不启动游戏。若有外部测量，重发同一请求并带上 `measurements`。填 `format=mcfx-motion-observations-v1` 和计划中的 `plan_sha256`、`renderer`、`input_sha256`。在 `rows` 中每个 `view` 和 `tick` 组合各一行，含按 `schedule` 排列的三个 `shots`。每张填 `source`、可见像素数 `visible`、其中混叠数 `ambiguous`、图像 SHA-256 十六进制串 `image`。服务校验计划、版本、行数、顺序及取值范围，按提交的计数复算比例。调用方负责图像与计数的真实性。候选高于两轮原稿或仅候选消失时标为回退。若占比未超过两轮原稿的较大值，混叠像素数却超过两轮原稿，标记 `more_overlap_pixels` 并置 `needs_review`。逐行保留两组计数与比例，`review_count` 汇总回退、口径分歧与无法比较的行。空白帧两个计数均填 0，对应比例为空，原稿缺失时标为无法比较。`estimated` 表示计划依据几何预测生成，回执统计单列在 `measured`。
- 命令行可运行 `mcfx wake examples/skim93.mcfx.json swift` 查看全部触发和分配。

## 0.92.1 局部余辉与运动优化

在「双燕」的 B 版只改副本。这里的 14–34 是修正时窗，分析还会延续到第 45 刻。焦点第 33 刻的 `counts` 依次区分近三刻、本方残影、参照残影、双方残影。`origins` 能定位产生这些残影的发射刻。详见[读数口径](TRAIL921.md)。

```json
{"name":"ride_read","arguments":{"id":"sy92_b","trail":{"id":"swift","member":"wingmate","other":"swift","view":"side","start":14,"end":34,"tick":33}}}
```

```json
{"name":"ride_optimize","arguments":{"id":"sy92_b","trail":{"id":"swift","member":"wingmate","other":"swift","view":"side","start":14,"end":34,"tick":33,"limit":0.5,"retime":false}}}
```

把同一份 `trail` 交给 `ride_retest`，`views` 要含焦点机位。可与相同组件的 `wake` 一起复测。下例演示手调。省略 `slot` 追加修正，填写从零开始的序号替换一段。`remove_nudge` 使用同样的 `id` 和 `slot`。检查 `eligible`，处理完 `blocked` 提示、预览且取得使用者同意后才能通过写服务采用。自动试算保留已有响应的时刻、成员和实发总量。手调可能令其他事件提前或错过，需复查接触时刻和实发量。

```json
{"name":"ride_edit","arguments":{"id":"sy92_b","edits":[{"op":"nudge","id":"swift","edit":{"member":"wingmate","start":14,"end":34,"offset":[0,0,0.5]}}]}}
```

在命令行传入上述 `trail` 对象时去掉内层 `id`，它已在 `mcfx trail FILE ID JSON` 中单独传入。末尾加 `--optimize` 查看试算，无需写回源文件。

## 0.92 分组、换阵与智能复测

先同时读 `formation` 和 `flight`。前者显示片段成员、每个造型帧对应的槽号和采样刻正在生效的组，后者给出实际支点轨迹。这里第 72 刻仍是五只一队，第 73 刻分为两队。一个成员可以跨段换队，不能同时参加两个片段。`formation.clips[].assignments[].tick` 是作品时间，`formation.score.clips[].keys[].tick` 是片段相对时间。

```json
{"name":"ride_read","arguments":{"id":"wing92","formation":"swift","flight":"swift","ticks":[72,73,105,191,192]}}
```

试着把左队中间的造型提起半格。先读原帧再改，`formation_key` 会替换一整帧。示例在左队第 32 刻使用两个自定槽位，换算为作品第 105 刻。编辑只产生候选。

```json
{"name":"ride_edit","arguments":{"id":"wing92","formation":"swift","ticks":[73,105,191],"edits":[{"op":"formation_key","id":"swift","clip":"west","key":{"tick":32,"form":"custom","points":[[-4.4,5.05,-0.87],[-2.51,2.97,0.63]]}}]}}
```

创建或替换单段用 `group_clip`，删除用 `remove_group_clip`。`formation` 整体替换 `score.clips`，适合一次性拆分或合并相邻片段。`remove_formation_key` 不能删掉段首帧。`clear_formation` 只清除队形，已有避让修正要另用 `clear_encounter`。导出整组时传 `ensemble`，安装会重映射源成员和固定槽位。

```json
{"name":"ride_edit","arguments":{"id":"sy92_a","formation":"swift","ticks":[84,120,156],"edits":[{"op":"group_clip","id":"swift","clip":{"id":"pass","members":["swift","wingmate"],"start":84,"end":156,"matching":"short","pins":{"swift":0},"keys":[{"tick":0,"form":"offset"},{"tick":36,"form":"guide","points":[[-2,3,0],[0,4,0],[2,3,0]]},{"tick":72,"form":"offset"}]}}]}}
```

自动试排只比较对应关系，保留引导线、片段时长、发射排程、颜色与固定槽位。省略 `clip` 时对可编辑片段统一尝试六种策略。`visual.choices` 给出代价与筛选结果。四机位裁切、平均空间冲突、发射或存活预算退化的方案不能采用。同分保留原稿。试排不会覆盖几何关键帧或重烘焙交会轨道。

```json
{"name":"ride_optimize","arguments":{"id":"wing92","ticks":[73,105,191,192,228],"formation":{"id":"swift","clip":"horizon","settings":{"view":"front","preference":"balanced","margin":24}}}}
```

在已保存稿上请求拍摄计划，或者把作品 `id` 换为经过 `ride_preview` 的合格 `proposal`。`budget` 限制不同拍摄时刻的数量，取 1 到 32，默认 12。`ranked` 标明优先机位、原因、采样窗和风险上升标记，`ticks` 为升序去重后的实际目标。即使全片峰值下降，local_risks 仍保留每个机位各窗口中同一刻增幅超过 0.01 的最大回退。先争取覆盖有风险的各机位，再拉开采样时间，最后才补邻帧。`input_sha256` 绑定原稿和候选的有效输入。`plan_sha256` 对回包去掉 `plan_sha256` 和可选 `texts` 后的紧凑 JSON 计算。方案不自动开服、启游戏或写入作品。

```json
{"name":"ride_retest","arguments":{"id":"sy92_c","formation":{"id":"swift","budget":6},"views":["side","front","detail","top"],"renderer":"complementary"}}
```

要复用实测，把[播放台账](playback-0920.json)的 `framing` 对象作为同级的 `measurements` 传入。`sy92_a`、`sy92_b`、`sy92_c` 各有独立的文件摘要。复测检查保存稿和依赖的版本、组件、机位、画幅、阈值、窗口与像素计数。原版选 `vanilla`，光影选 `complementary`。`measured.rows` 是原作实拍统计，`diagnostics` 和未拍候选仍是估计。`observed_tail` 提示 12 刻混叠率比 3 刻增加超过 2 个百分点。回执来自调用方，服务不会读取图像重新分割像素。更改了真源或缺少某个实拍机位时会拒绝复用。

## 0.91.1 辨认余辉和贴边

```json
{"name":"ride_read","arguments":{"id":"swal91","ticks":[90,120,192],"encounter":{"id":"swift","settings":{"preference":"frame","view":"side","margin":24}}}}
```

在 `encounter.views` 里对照 `fresh`、`redraw`、`tail` 三个平均值及对应的 `peak_ticks`、`peak_risks`。`edge.margin_px` 是扣除颗粒估计半径后的最小余量。`margin` 可设 0–180 像素。`preference` 可选 `balanced`、`outline`、`frame`、`motion`、`original`。未指定时，旧交会稿沿用 `legacy`，新分组优化默认为均衡。详见[留白与余辉](FRAMING.md)。

## 0.91 让副本在交会时让行

让 Agent 先找最难辨认的时刻，再在同一工程里预览多个方案。以下请求使用示例工程。外层 `id` 是作品，`encounter.id` 是作品中的组件。每个请求最多指定 64 刻。省略 `settings` 时沿用工程已保存的规则，传入时按整套设置替换，未填写的字段取默认值。先用 `ride_read` 取回要保留的规则与锁。

复现「归雁 · 远航」的选法。`review_views` 标出均值、峰值或裁切点数上升的机位。`constrained_ticks` 统计每个副本受最大位移限制的次数。比较前后 `visual.before` 与 `visual.after` 的四机位风险、空间间距、画外样本数和三个预算数字。原作不动，`proposal` 指向候选。如果没有值得换用的方案，结果会给出 `keep_original`，没有可采用的令牌。

```json
{"name":"ride_optimize","arguments":{"id":"gy91_a","ticks":[105,118,135,147,159,231],"encounter":{"id":"goose","settings":{"mode":"auto","view":"side","gap":0.45,"limit":1.6}}}}
```

在「交会」中让两弧第二次接近的方式改成跟随。两条规则都以原航线为准。保持 `member` 是可编辑副本，`target` 为组件名或另一启用副本。重叠的运动规则会报错。用 `allow` 可以特许某一对在某段时间内交叠。

```json
{"name":"ride_optimize","arguments":{"id":"meet91","ticks":[90,120,150,210],"encounter":{"id":"ink","settings":{"mode":"rules","limit":3,"rules":[{"kind":"meet","start":45,"end":165,"member":"second","target":"ink","offset":[1.1,0.15,0]},{"kind":"follow","start":174,"end":240,"member":"second","target":"ink","offset":[1.4,0.5,0]}]}}}}
```

也可只改「交会」现有的一个修正关键帧。同刻替换，传入 `"key":null` 删除指定帧。`clear_encounter` 连同设置一起删除整组修正，保留手动航线。用 `ensemble` 读整组资产时，规则和修正轨道会随副本一起导出。

```json
{"name":"ride_edit","arguments":{"id":"meet91","ticks":[120],"encounter":{"id":"ink"},"edits":[{"op":"correction_key","id":"ink","copy":"second","tick":120,"key":{"tick":120,"offset":[0,0.3,0],"bank":-15}}]}}
```

写入前用 `ride_preview` 按令牌查看文档；再对该令牌请求 `ride_retest`，传入 `encounter`、`views` 和 `renderer`（`vanilla` 或 `complementary`）。只读复测也可传已保存作品的 `id`。当前输出是原作、候选、原作三轮的**拍摄计划**，不会启动游戏或生成实拍成绩。设置 `include_inputs:true` 可以拿到两份输入。计划适用于 1.21.8、非循环、2 至 600 刻的同长作品。采用时传原修订号和显式批准给 `ride_apply`，保留回执以便 `ride_undo`。工程更改后须重新试算。

## 0.90.1 用四机位确认轮廓重合

在同一刻同时查 `flight` 的支点与 `encounter` 的颗粒轮廓，区分正面相交和真实靠近。返回的 `frames` 只含所选刻，`views`、`closest`、`worst` 与 `retest` 来自全时长扫描。每行标出一对成员、关联图层、空间风险、重合和余辉风险。每台相机还有 `edge`，其中 `watch:true` 提示距画框的估计余量不足 24 像素。定向复测会把该刻一并带上。`sampled:true` 表示估计用到抽样。`upper` 为 90% 在场估计上界，不等于预算上限。详见[测量说明](OCCLUSION.md)、[交会工作台](ENCOUNTER91.md)和[实机对照](../dist/studies/swallow91/gallery/index.html)。

```json
{"name":"ride_read","arguments":{"id":"gy91_a","flight":"goose","ticks":[135,147,231],"encounter":{"id":"goose","settings":{"view":"side"}}}}
```

## 0.90 给整组图案编排航线

对含有示例的工程，先读「归雁」第 60、118、135 和 224 刻。这里的 `id` 是作品，`flight` 和 `ensemble` 都指组件。前者让 MCP 输出每份的支点、正向轴、比例和最近接近时刻，后者返回可安装的 `group_asset`。前向向量含缩放，求单位方向时应先归一化。组件本地振翅时间仍在 `component_timeline` 里。

```json
{"name":"ride_read","arguments":{"id":"flock90","flight":"goose","ensemble":"goose","ticks":[60,118,135,224]}}
```

从「列阵」开始，把原航线换成雁阵、纵队、横队三帧，再给第三笔加高度修正。最后一条操作只修改该副本，省略 `copy` 才会操作全组。插入空间帧时，同刻已有的帧会被整帧替换。想保留其他字段，请先取回原帧。

```json
{"name":"ride_edit","arguments":{"id":"line90","flight":"motif","ticks":[3,105,225],"edits":[{"op":"component_motion","id":"motif","motion":{"curve":"smooth","keys":[{"tick":3,"form":"vee","spacing":2.2,"angle":104},{"tick":105,"offset":[1,0.4,0],"form":"column","spacing":2},{"tick":225,"form":"line","spacing":2.4}]}},{"op":"component_key","id":"motif","copy":"third","key":{"tick":3}},{"op":"component_key","id":"motif","copy":"third","key":{"tick":105,"offset":[0,0.7,0]}},{"op":"component_key","id":"motif","copy":"third","key":{"tick":225}}]}}
```

`review.flight.closest` 给出两个支点间的最近距离。计算检查相邻样本间的直线运动，`stride` 标出间隔。近于 0.25 格会标记 `overlap_risk`。羽翼宽度、视线遮挡和余辉要再看画面。单成员没有最近的一对，`closest` 为 `null`。用 `remove_component_key` 和 `tick` 删除单帧，`component_motion` 传 `motion:null` 清除该航线。

要让「风过」第二笔靠近第一笔，并保留这一次算出的所有起点，可在同一提案中执行以下操作。

```json
{"name":"ride_edit","arguments":{"id":"gust90","ticks":[3,21,75],"edits":[{"op":"set_copy","id":"motif","copy":"second","values":{"offset":[1,0,0]}},{"op":"link_sequence","id":"motif","plan":null}]}}
```

再次传入 `{"kind":"wave","direction":[1,0,0],"step":18,"snap":3}` 作为 `plan` 可恢复联动。移植整组时，把 `group_asset` 作为 `install_component` 的 `asset` 提交，使用新组件 ID。移植航线时只传其 `ensemble.motion` 给目标的 `component_motion`。选择哪种方式可参考[群体空间动画](FLIGHT90.md)。每份提案的正式写入仍须预览、检查预算与版本，取得批准后再提交。源文件变更后应重新读取。

## 0.89.1 保住已经完成的一笔

从「蒲风 · 原作」锁定源株的茎，再让中、东两株错开起演。这样一次提交可以核对锁前和错峰后的发射签名。下列调用只生成候选。

```json
{"name":"ride_edit","arguments":{"id":"pf89_a","ticks":[9,18,72],"edits":[{"op":"sampling_budget","peak":45,"base":0,"reserve":0},{"op":"lock_samples","layers":["stem"]},{"op":"component_timing","id":"flower","copy":"mid","timing":{"start":9}},{"op":"component_timing","id":"flower","copy":"east","timing":{"start":18}}]}}
```

`ride_read` 里的 `sampling` 与 `ride_edit` 里的 `review.sampling` 都保留全程峰值、总数与各层签名。`tick_indices` 和 `ticks` 按请求顺序对应，最多 64 刻，默认第 0 刻。用 `unlock_samples` 指定同一组 `layers` 可解除锁定。检查通过仅表示预算和锁成立，采用候选前还需按[逐株复测方法](ISOLATION.md)检查两个环境。

使用实拍记录时，给 `ride_read` 的 `phase_ledger` 传入已解析的 [0.89.1 台账](isolation-0891.json) 对象，选中 `pf89_a`、`pf89_b` 或 `pf89_c` 当时的原始修订。查看 `phase_review` 中的逐株汇总、机位和重点时刻，再用这些刻请求 `ride_preview`。已有同阶段记录仍可用 `mcfx-phase-v1` 读取。

## 0.89 给整组安排时间

先读取「逐灯」。`component_timeline` 按源、副本列出起点、结束边界、锁定、可见性与对应的源刻。`samples` 为姿态采样，区间外是 `null`。某刻是否真正出粒子还要看发射间隔。完整字段见[组件时间轴](TIMELINE.md)。

```json
{"name":"ride_read","arguments":{"id":"light89","ticks":[3,39,75,120]}}
```

把出场间隔收紧到 18 刻，再单独让中灯从第 12 刻开始。省略 `copy` 时只改源段。`component_timing` 替换这一行的整套时间参数，传空对象恢复默认。所有编辑仍要先审查提案，逐刻预览，明确批准后再提交。

```json
{"name":"ride_edit","arguments":{"id":"light89","edits":[{"op":"sequence_component","id":"motif","plan":{"kind":"order","step":18}},{"op":"component_timing","id":"motif","copy":"mid","timing":{"start":12}}]}}
```

尝试从西向东传播。「蒲风」源、副本位置与风场保持不变。间隔按投影距离计算，四舍五入到 3 刻的倍数。提案中可检查三行起点 0、12、24。

```json
{"name":"ride_edit","arguments":{"id":"puff88","edits":[{"op":"sequence_component","id":"flower","plan":{"kind":"wave","step":4.2,"direction":[1,0,0],"snap":3}}]}}
```

`kind` 支持 `sync`、`order`、`wave`、`radial`、`path`、`scatter`、`converge`。用 `origin` 设扩散中心，`seed` 固定随机结果，`reverse` 反向，`extend` 允许延长时间轴。齐收需 `snap=1` 且关闭反向。锁定的副本保持原样。

只想减少重叠峰值时，让优化器在现有排法上留出 6 刻余地。读取 `visual.trials` 中的负载或阻止原因。只有严格改善才会生成提案。原版和光影仍需实测。平方和 `energy` 在超过 64 位无符号整数时以十进制字符串返回。

```json
{"name":"ride_optimize","arguments":{"id":"light89","stagger":{"id":"motif","window":6}}}
```

## 0.88.1 对齐触点与补笔

下面的请求把「风过长廊」原稿第 225 刻和候选的真实东铃触点对齐。返回 `phase.clock` 与 `phase.phase` 两组对照和去重的 `ticks`。首张第 1 刻作空场。计划本身标记为 `unmeasured`。

```json
{"name":"ride_read","arguments":{"id":"hl88_c","phase":{"reference":225,"event":"east_pulse","offsets":[0,3,9]}}}
```

将[复测记录](grading-0881.json)解析成对象作为 `ride_read.phase_ledger` 传入。核对作品、版本和源文件 SHA-256 后，`phase_review.attention` 给出需复看的机位和时刻。对屏幕采样笔触，可用 `set_copy` 的 `values.pins` 替换指定副本的局部锁点表。键是源层 ID，数组为严格递增的归一化弧长。传 `{}` 清除该副本的额外锁点。锁点与源层已有保护点取并集，采样预算不增加。详见[复测方法](PHASE.md)。

## 0.88 从一个组件编排整组作品

先在示例工程中用 `ride_read` 读取「蒲风」。`components` 返回每份副本、支点、展开的图层 ID、内部引用和公开参数。`modulators` 是可写回的源绑定。`resolved_modulators` 和 `signals` 是展开后的运行结果。「蒲风」有 7 条源绑定、21 条求值绑定。只把源绑定交给调制轨道编辑。

```json
{"name":"ride_read","arguments":{"id":"puff88","component":"flower","ticks":[96,126,156,183],"fidelity":{"priority":"vanilla"}}}
```

返回的 `component_asset` 可以作为另一件作品的 `install_component.asset`。传 `library` 可读取工程组件库里指定 ID 的资产。读取、优化和预览均不写入工程。

先试 `ride_edit`，只改「一源三色」中间那一笔。要覆盖公开的手动参数，在 `values.parameters` 里写完整的覆盖表，键为源片段 ID 和参数 ID，中间用点连接，如 `west_chime.glow`。空表恢复所有默认值。

```json
{"name":"ride_edit","arguments":{"id":"ink88","edits":[{"op":"set_copy","id":"motif","copy":"mid","values":{"tint":[1,0.58,0.27],"yaw":12}}]}}
```

另一个独立练习是在 `tuft88` 中用 `capture_component` 指定 `layers`、`pivot` 和新 `id`，再用 `arrange_component` 摆放。也可以直接给「沿线悬灯」改路径。份数包含源。

```json
{"name":"ride_edit","arguments":{"id":"lamp88","edits":[{"op":"arrange_component","id":"motif","layout":{"kind":"path","count":3,"points":[[0,0,0],[2,-1,0.7],[4,0,1.4]]}}]}}
```

- `set_copy` 按 `copy` 创建或局部修改实例，支持 `offset/yaw/scale/tint/delay/strength/parameters/enabled/locked`。`remove_copy` 删除未锁定的实例。`unlink_component` 要求先移除全部副本。
- `arrange_component` 还支持 `line` 配 `step`、`ring` 配 `radius` 和可选 `face`、`scatter` 配 `extent` 与 `seed`。`count` 为 1–32。路径首点是相对原点，按等弧长分布。
- 默认保障原有的峰值、全程总量和近距输出。新建阵列确实需要增加数量时，可在首轮纯组件编辑显式传入 `component_budget`，例如 `{"peak":40,"total":392}`。两个数分别同时限制指令与请求粒子。继承提案不能放宽预算，`limits` 可额外收紧。超限仅可查看。
- `ride_preview` 收到原提案令牌后核查 `metrics` 与实际画面。只有具备写权限、已预览、修订匹配且明确同意时才能 `ride_apply`。用返回的 `undo` 和新 `revision` 调 `ride_undo` 恢复原文件。草稿和内联文档保持只读。

### 两种定向自动优化

用 `ride_optimize` 调整东铃的调制延时，使其在第 231 刻触壁。它与「逐风」靠移动东铃得到相同触发时刻的做法可分别对照。

```json
{"name":"ride_optimize","arguments":{"id":"hl88_b","component":{"id":"bells","copy":"east","event":"east_pulse","tick":231,"max_shift":6}}}
```

若只想减少遮挡，传入可见刻和单次移动半径。尝试沿三个轴向两侧移动，比较 XY、ZY、XZ 三个平面的局部重叠。三个投影都不能变差。候选还须满足触点、分配、总量、峰值与寿命上界保护。目标已达成或没有合格改进时，`proposal` 为 `null`。这个分数来自离线投影，不能当作游戏画面评分。

```json
{"name":"ride_optimize","arguments":{"id":"puff88","component":{"id":"flower","copy":"mid","ticks":[93,135,183],"radius":0.5}}}
```

「蒲风」这三个时刻的三个投影均没有重叠，正常结果为空提案。想观察自动分开的效果，可以在「一源三色」的临时副本中将中间一笔的偏移设为 `[0,0,0]`，再将上面的 `id` 改为 `ink88` 和 `motif`，`radius` 改为 2。先用 `ride_preview` 对比投影改善后的构图，再决定是否采用。这个例子不会改动两边的笔触。

### 双环境证据与补测

`ride_read.fidelity` 支持 `vanilla`、`balanced`、`shader` 三个优先级。传入 `ledger` 须使用[整份实测记录](grading-0871.json)的 JSON 内容，文件路径无效。核对作品和修订后，`history` 保留旧档待核项，`attention` 按最新一轮排序，`batches` 每批最多 12 个时刻。没有记录时只生成观察计划。`ride_optimize.modulation.lifetime` 如含 `observations`，必须另传 `modulation.receipt_revision` 与当前修订相符，候选只继承校准余量，不冒充已实测。

[组件手册](COMPONENTS.md) · [双环境复测](FIDELITY.md) · [磁盘与缓存](CACHE.md) · [九件作品](../examples/PUFF88.md) · [复测画廊](../dist/studies/fidelity871/gallery/index.html)

## 0.87 画一条共享强度线

先在临时工程或草稿上操作。`ride_read` 会同时返回 `modulators`、`signals`、`trajectories`、`cues` 和 `instances`。`signals` 默认从作品第 0 刻和风源位置取样，绑定自己的采样点和延迟仍然生效。多次启动的实际时刻以 `instances` 中的 `contact.tick` 为准。

```json
{"name":"ride_read","arguments":{"id":"hall87","ticks":[123,183,225]}}
```

用 `ride_edit` 的 `modulator` 操作新增或整轨替换。每项绑定只选一个 `layer`、`clip` 或 `ride`。下例让西铃和它的声纹共同改变蓝色分量。修改已有轨道时要保留原始绑定。删除一轨用 `{"op":"remove_modulator","id":"cool"}`。

```json
{"name":"ride_edit","arguments":{"id":"hall87","edits":[{"op":"modulator","modulator":{
  "id":"cool","shape":"curve","clock":"global","curve":[[0,0],[123,1],[164,0]],
  "bindings":[{"layer":"west_bell","channel":"blue","curve":[[0,1],[1,1.15]]},
              {"layer":"west_wave","channel":"blue","curve":[[0,1],[1,1.08]]}]
}}]}}
```

要拟合指定的明暗节奏，把 1–16 个 `goals` 单独交给 `ride_optimize.modulation`。下例希望「风铃 · 共鸣」的 `chorus` 在第 183 刻达到 0.92。加上从零开始的 `binding` 序号可改为拟合该输出值，`position` 提供空间位置，`hit` 指定触发刻。`max_shift` 允许整体错开 0–32 刻，默认 0。

```json
{"name":"ride_optimize","arguments":{"id":"chm87_c","modulation":{"id":"chorus","goals":[{"tick":183,"value":0.92}]}}}
```

比较增益、偏置和允许的时移，按均方误差依次检查最多八个候选。受保护触点、实例分配、每刻出生量、寿命风险和五阶段可见性都要复核。`visual.modulation` 提供基线、淘汰原因与入选方案。没有改善时保留原作。按 `ride_preview` 检查文档，再用 `ride_retest` 携带 `sequence={"event":"pulse","offsets":[0,1,9]}` 分别生成原版和光影的 A/B/A 计划。复测计划本身没有启动游戏。只有获得明确批准后才调用 `ride_apply`，可用 `ride_undo` 撤销。

更多操作见[调制手册](MODULATION.md)和[风过长廊](../examples/HALL87.md)。

## 0.86.1 寿命风险

以下命令针对「同源异形」历史原稿。两份观测都来自第 105 刻。`ride_read` 返回分刻风险，换成 `ride_optimize` 可计算局部候选。`risk` 与其他优化模式互斥。检查 `guarded` 及五阶段画面。候选有改善也可能继续超预算。

```json
{"name":"ride_read","arguments":{"id":"share86","risk":{"observations":[{"tick":105,"alive":55},{"tick":105,"alive":46}]}}}
```

[风险计算口径](RISK.md) · [复测画廊](../dist/studies/risk861/gallery/index.html)

## 0.86 让一次触发带动多层参数

在工程副本中用 `ride_read` 传 `{"id":"bell86","ticks":[123,183,225]}`。查看 `response_clips` 中的 `chime`。横向速度参数 `impact` 在每次接触时取值，供 `pulse` 的尺寸、`rimflash` 的亮度和 `gleam` 的高度共用。按 `instances[].event` 和 `key` 定位触点，检查 `motion.values` 的参数读数和 `motion.duration` 的持续倍率。

```json
{"name":"ride_edit","arguments":{"id":"bell86","edits":[
  {"op":"set_parameter","id":"chime","param":"impact","key":"k123","value":0.8}
]}}
```

这只覆盖第一击的力度。用 `ride_read` 传新 `proposal` 核对所有图层，检查其他触点、驱动曲线、绑定与 `tempo` 仍在。想恢复跟随时对同一个 `key` 传 `"value":null`。指定 `key` 后漏传 `value` 也会生成清除覆盖的提案，提交前请检查预览。省去 `key` 只能设手动参数的默认值。

| 操作 | 写法与保留范围 |
|---|---|
| `parameter` | 传片段 `id` 与完整的 `parameter` 对象，按参数 ID 新建或整体替换。先读 `response_clips[].params[]`，保留 `overrides`、`bindings`、`curve`、`origin`、`seed`、`exposed`、`handle` 和数值范围 |
| `set_parameter` | 传片段 `id`、参数名 `param`、`value` 和可选触点 `key`，只改该值 |
| `remove_parameter` | 传片段 `id` 和 `param`，删除这个参数及所属绑定和覆盖 |
| `time_map` | 传片段 `id` 与持续倍率 `duration`（0.25 至 4）。`warp` 为从源进度到实际进度的折线，起止点固定为 `[0,0]`、`[1,1]`，横坐标严格递增，纵坐标允许停留。省略 `warp` 会清除原曲线 |

以下是给「跳珠」新建片段、联动水纹尺寸与珠沫高度的完整请求。片段已有同名参数时请先读出原对象，避免抹去手工覆盖。

```json
{"name":"ride_edit","arguments":{"id":"pearl84","edits":[
  {"op":"clip","clip":{"id":"pool","events":["splash","foam"]}},
  {"op":"parameter","id":"pool","parameter":{"id":"force","source":"order","min":0.5,"max":1.5,"value":1,
    "curve":[[1,0.8],[2,1.2],[3,0.9]],"bindings":[
      {"event":"splash","channel":"scale","curve":[[0.5,0.7],[1.5,1.3]]},
      {"event":"foam","channel":"height","curve":[[0.5,0.6],[1.5,1.4]]}]}},
  {"op":"time_map","id":"pool","duration":1,"warp":[[0,0],[0.5,0.5],[1,1]]}
]}}
```

本例保留等速时间轴。把中点改为 `[0.5,0.6]` 后，末段会缩短，发射可能集中到同一刻。「跳珠」会触发峰值限制，可用 `ride_preview` 检查原因。

`source` 支持 `manual`、`speed`、`vertical`、`horizontal`、`angle`、`order`、`progress`、`random`、`acceleration`、`distance`、`timeline`。其中 `order` 从 1 开始，`progress` 对应作品归一化时间，`timeline` 按触点所在刻查询，必须提供输入曲线。动态输入先经 `curve` 映射并限幅，单次覆盖直接写最终参数值。每个 `binding` 再把参数值映射为输出，未填 `event` 时影响片段全部成员。支持 `scale`、`height`、`width`、`grain`、`light`、`red`、`green`、`blue`、`duration` 倍率及 `turn`、`delay` 增量。

### 按目标节奏自动试值

```json
{"name":"ride_optimize","arguments":{"id":"bell86","sequence":{"event":"pulse","preset":"balanced","offsets":[-1,0,3,9]},"parameter":{"clip":"chime","param":"impact","min":0,"max":2}}}
```

`parameter` 只配合 `sequence`，选择已公开且作用于该响应的一个参数。搜索区间可缩小，在参数上下限之内。按所选节奏联合试算最多六组逐触点覆盖，保留原驱动与所有绑定。检查 `visual.parameter.inputs`、`protected`、`trials`、`winner` 和 `overrides`。任何关联成员锁定的触点始终跳过。已有参数覆盖默认保留，明确允许重调时才设置 `replace_overrides:true`。此模式固定原有实例分配，`joint:true` 不解除限制。

`visual.selected` 为 `original` 时没有改进方案，`proposal` 为 `null`。若为 `parameter`，仍需核对外层 `eligible`、`blocked` 并调用 `ride_preview`。离线预测只决定试拍候选。复测用同一 `sequence` 与预览过的 `proposal` 调用 `ride_retest`，省去 `parameter`。写回需要有 `--write` 权限的原会话、作者明确批准、`ride_apply` 的 `approve:true` 及原 `revision`。冲突时重新读取。撤销时向 `ride_undo` 同时传应用结果中的 `undo` 和新 `revision`。

## 0.85.1 按图层和触点安排补拍

使用下文的 Observer 工作区桥接器，在同一会话完成原版与光影两份 `sequence` 实拍。新回执的 `layers` 保留分层测量，`observer_compare` 会重新检查同一候选、时钟和局部区域。局部退步、覆盖不足或任一端缺少收益都会阻止推荐。旧回执可回读，缺少分层数据时需先重拍。完整的原稿重复拍摄、隔离包和补拍判据见[分层实测](LAYERS.md)。

```json
{"name":"observer_layer_retest","arguments":{"proposal":"ride-原候选令牌","jobs":["原版任务号","光影任务号"],"renderer":"vanilla","view":"detail","key":"k225","offset":0}}
```

`view`、`key` 和非负 `offset` 可省略。桥接器从两端优先找不确定区域，再找退步、自然波动。没有匹配项会返回 `guidance=no_target`。有目标时核对 `focus_reason`、`prior_blocked` 和 `plan`。补拍只围绕一处触点取前后各一刻及中心刻，边界按可见区间裁剪。要采集，仍须为该次 `plan_sha256` 单独批准 `observer_enqueue`。将 `renderer` 改为 `complementary` 可复查相同位置。补拍不会撤销原有告警或自动采纳候选。

## 0.85 一次触水同时驱动多个图层

在工程副本中打开「跳珠」。用 `ride_read` 传 `{"id":"pearl84","ticks":[123,183,185,225]}`。先检查 `responses` 中水纹 `splash` 和珠沫 `foam` 是否使用相同的挂点、航线和触发条件。以下 `tools/call` 请求将它们组合成一个源片段，把第二次的两层都放大 10%，保留珠沫晚两刻出现的原始时差。

```json
{"name":"ride_edit","arguments":{"id":"pearl84","revision":"填入读取结果的 revision","edits":[
  {"op":"clip","clip":{"id":"pond","label":"点水","events":["splash","foam"]}},
  {"op":"clip_instance","id":"pond","edit":{"key":"k183","transform":{"scale":1.1}}}
]}}
```

检查 `review.response_clips` 的片段来源、`review.instances` 的各层起点和实际发射量。用 `ride_preview` 传 `{"proposal":"候选令牌","tick":183}`。继续改动时使用 `proposal` 替代 `id`。每次试改都会产生新候选，复测或采纳前需要重新预览。

**修改已有片段前请先读出完整对象。** `clip`、`repeat` 和 `link` 分别整体替换片段、重复规则和响应。用 `ride_read` 从当前候选取出 `response_clips[]`、`responses[].repeat` 或 `responses[]`，按 ID 找到原对象，只改需要的字段，再完整提交。省略 `edits` 会清空已有的单次覆盖。替换片段还要保留 `params`、`duration`、`warp`、`time_overrides` 和关联快照的 `revision`。替换重复规则时也要保留 `looks`、`shares`、独立触点固化的 `frozen` 和原有预算。引擎会保留已独立触点的 `detached` 和 `only_key` 记录。

| 操作 | 主要参数与效果 |
|---|---|
| `clip` | `clip` 为完整源片段，按 ID 新建或替换。含 1 至 8 条重复响应。可设 `transform`、`peak`、`total` 和按响应 ID 指定的 `priorities` |
| `clip_instance` | 用片段 `id` 和完整 `edit` 替换一次整组覆盖。`hidden` 从 0 计数，本例中 `"hidden":[1]` 隐藏珠沫。调整 `events` 顺序后，按原响应 ID 更新每项 `hidden` 下标 |
| `instance` | 用响应 `id` 和 `edit` 只改单层，同一次触发可同时保留整组和单层覆盖 |
| `reset_clip_instance` | 传片段 `id` 和触点 `key` 清除当前整组覆盖，保留单层调整 |
| `clip_socket` | 传片段 `id` 和 `socket`，同时移动全部成员的挂点 |
| `detach_clip` | 传片段 `id`、触点 `key`，把一次触发烘焙为独立图层。检查新 ID、预算和可能的输出次序变化 |
| `unclip` | 传片段 `id`，把片段效果烘焙回成员。解组前先检查片段限额及优先级 |
| `install_clip` | 传新片段 `id`、目标作品中的重复响应 `event` 及上一步读取的 `asset` 对象，复制源动画并改绑触点。原响应保留，实际总量超限会阻止采纳 |

要复用「点水」，在 `ride_read` 中传 `{"proposal":"候选令牌","clip":"pond"}`。返回的 `clip_asset` 是独立的 `mcfx-response-clip-v1` 快照。它包含源片段和图层动画，去除了当前作品三次触水各自的局部覆盖。把完整快照作为新工程 `install_clip` 操作的 `asset`。MCP 不会据此改写工程素材库。

**未保存的草稿**可在 Studio 的「书写笔 → Agent 协作」选择「复制本次草稿」。将完整草稿作为 `ride_optimize` 或 `ride_edit` 的 `draft`。使用 `ride_preview` 返回的 `studio_patch`，粘贴回同一个窗口，查看参数差异，点「采纳事件候选」，Ctrl+Z 可撤销。只接受已有响应的 `repeat` 与 `response_clips` 变更。修改挂点、轨迹、硬预算、已拆分的成员关系或增删图层等操作请在工程副本中进行。草稿不授予写入权限。自动调色的专用请求不能用于事件编辑。

## 0.84.1 三次触水的节奏与局部复测

先在只读会话试算「蜓戏 · 叠波」。`sequence` 与 `focus`、`variant` 互斥。省略 `occurrences` 时包含该响应的所有有效触发，最多 12 次。单次触发请改用后面的 `focus`。

```json
{"name":"ride_optimize","arguments":{"id":"win84_c","sequence":{"event":"splash","occurrences":[1,2,3],"preset":"balanced","offsets":[-6,0,9,30],"joint":true}}}
```

- 可选 `balanced` 均衡、`rise` 渐强、`fade` 渐弱、`middle` 中间强调、`final` 重音收尾。自定义用 `preset:"custom"` 和 `weights:[0.7,1,0.65]`，每个触点提供一个 0.1 至 1 的相对强度。
- 默认 `joint:false`。只有显式启用联合调配，才允许在同一刻向其他选中的未锁定实例让点。仍要检查 `visual.candidates` 中的 `events`、`strengths`、`overlap`、`transfers`、`budget` 和 `blocked`。选择原稿时不返回候选。
- 在 `ride_preview` 确认未超限，按下例取得原版复测计划。原生服务只生成计划。需要实拍时，从试算开始就使用启用了 `--allow-capture` 的 Observer 工作区桥接器，保持同一会话。

```json
{"name":"ride_retest","arguments":{"proposal":"已预览的候选令牌","sequence":{"event":"splash","occurrences":[1,2,3],"offsets":[-6,0,9,30]},"renderer":"vanilla","views":["front","side","detail","top"]}}
```

序列复测计划 `mcfx-event-plan-v2` 中，`windows[版本][触点]` 绑定每次触发的标识和阶段，`target_ordinals[版本][触点][刻]` 是该次触发的发射行下标。所有触点、原稿与候选合并后最多拍 12 个不同的刻。相邻事件共用同一张图时仍分别测量，排除相互遮挡的区域。触点身份错位或缺少共同的非负相对阶段时拒绝入队。超过 12 刻可选更少的 `offsets` 或指定递增的触发序号子集。

**桥接器仅接受最近一份计划入队。** 请依次完成两端复拍。

1. 在原版环境核对上述计划。经明确批准，用 `observer_enqueue` 提交该次的 `plan_sha256` 和 `approve:true`。记下返回的 `job`，用 `observer_status` 等待完成。
2. 切换到光影环境，保留同一候选、机位与时刻，只将 `renderer` 改为 `complementary`。重新调用 `ride_retest`，核对并批准新计划，再入队并记录第二个 `job`。
3. 两个任务完成后，按下例复算。若在首份计划入队前就生成了第二份，请重新生成和审批要提交的那一份。

```json
{"name":"observer_compare","arguments":{"jobs":["原版任务编号","光影任务编号"]}}
```

两端各自按原稿、候选、原稿复算，逐次结果在 `renderers` 的 `by_occurrence`。原稿与候选、触点、机位和测量范围需要配对一致。任何局部降幅超过两次原稿之间的差异、未测阶段、陈旧修订或某端没有同时满足平均值上升和局部改善超出重复波动的指标，都保留原稿。只有通过两端检查才建议人工复核候选 B。结论限于已选触点及机位的定格画面，无法据此判断实时流畅度。写回仍需预览、修订号与单独的批准。

## 0.84 只调整第二次触水

先调用 `ride_read`，传 `{"id":"win84_c","ticks":[123,183,225]}`。查看 `sockets` 里的实际挂点、`instances` 里的 `occurrence`、`key`、`contact`、`start`、`assigned` 和 `reason`。有未匹配的局部改动时查看 `unmatched`，不要按数组下标改动。以下参数将「蜓戏 · 叠波」第二次触水的暖色调成冷色，保留原稿的 1.12 倍缩放和锁定状态。

```json
{"name":"ride_edit","arguments":{"id":"win84_c","revision":"填入刚读到的 revision","edits":[
  {"op":"instance","id":"splash","edit":{"key":"k183","locked":true,"transform":{"scale":1.12,"tint":[0.8,0.9,1.0]}}}
]}}
```

`instance` 替换这一项完整设置。若已修改过示例，请先从 `responses[].repeat.edits` 复制当前的 `k183`，只更新 `transform.tint`。`reset_instance` 接受 `id`、`key`，一并移除该次的变换、局部外观及让点权重。`socket` 和 `repeat` 操作分别接收 `id` 加同名对象。取消重复规则前，需先解组并保留独立响应的触点绑定。`event_budget` 接受 `budget` 对象。`retime` 接受 `track`、`tick` 和 `to`，能保留关键帧身份。改时序之后检查实际触发刻和未匹配项。

1. 调 `ride_preview` 预览最终 `proposal`，在 `tick` 183 检查水纹。只有未超预算的预览才可复测。
2. 若需要继续优化局部可读性，在只读会话调用 `ride_optimize`，传当前候选的 `proposal` 和 `focus`。检查 `visual.candidates` 中的逐视角得分、预算及 `blocked`。没有合适的替代时保留当前版本，返回的 `proposal` 为空。对重复响应，优化只改指定接触。试改后重新预览。
3. 分别用 `vanilla` 和 `complementary` 调用 `ride_retest`。原稿与候选各自从触点取相对时刻，合并成最多 12 个拍摄刻。删掉前一次触发导致同一序号改指别的触点时，计划会拒绝配对。
4. 原生 MCP 仅生成计划。实拍时在同一个 Observer 桥接会话中，先批准原版计划并入队，等原版完成再生成和审批光影计划。单次触发请分别用 `observer_compare` 的 `job` 参数复核。投影推荐与拍摄回执均不会保存工程。确认效果后按下文的 `ride_apply`、`ride_undo` 操作。

```json
{"name":"ride_retest","arguments":{"proposal":"ride-…","focus":{"event":"splash","occurrence":2},"renderer":"vanilla","views":["side","top"]}}
```

上例每个机位拍摄原稿、候选、原稿各一次。`target_ordinals` 标出每刻属于第二次触发的输出行，避免把同层其他水纹算进来。`include_inputs` 默认为 false。[多视角评分和 Observer 限制](VISIBILITY.md) · [挂点与多次触发](REPLAY.md)

## 0.83 提取共享轨迹，编辑触水响应

先在工程副本调用 `project_list` 确认示例 ID。`ride_read`、`ride_edit` 和 `ride_preview` 在只读服务中可用。`ride_edit` 只建立内存候选。`id`、`proposal`、完整 `document` 或 Studio 复制的 `draft` 四选一。草稿候选不能直接写回工程。这里的触发时刻在编译前计算，输入来自已编排的轨迹，无法读取游戏现场的水面。

### 从「渡萤 · 原作」提取共同位移

以下各段是 `tools/call` 的 `params`。先找出使用相同位移曲线的图层，保留返回的 `revision`。

```json
{"name":"ride_read","arguments":{"id":"fly83_a","ticks":[156,177,192]}}
```

`duplicates` 应包含 `fly`、`wing_a`、`wing_b`。把读到的修订号填入下一次请求。`extract` 将相同的位移关键帧移到新轨迹，各层原有的旋转与缩放留在本层。

```json
{"name":"ride_edit","arguments":{"id":"fly83_a","revision":"原稿修订号","ticks":[156,177,192],"edits":[{"op":"extract","track":"flight","layers":["fly","wing_a","wing_b"]}]}}
```

核对 `review.trajectories` 中的轨迹原点。原作第 177 刻应为 `[3.16,2.99,0.66]`。再比较 `baseline` 与 `metrics` 的原始和近景发射预算。用 `ride_read` 读取 `proposal` 可查看这个分支的其他时刻，`ticks` 最多 64 个，须位于作品时长内。要继续编辑，给 `ride_edit` 传父候选的 `proposal`，省略 `id`。父候选仍可复查，子候选继承预算上限。

### 在「触水」中移动落点并延迟水纹

这是独立练习，先读 `pond83` 的修订号。原作 `splash` 在第 171 刻接触并播放。

```json
{"name":"ride_read","arguments":{"id":"pond83","ticks":[170,171,172]}}
```

`key` 用同刻的新值替换关键帧，`link` 按 ID 新建或整条替换响应。下面把触点向 X 正向移动 0.3 格，保留水纹原来的创作锚点并延后 1 刻。

```json
{"name":"ride_edit","arguments":{"id":"pond83","revision":"触水原稿修订号","ticks":[170,171,172],"edits":[
  {"op":"key","track":"flight","key":{"tick":171,"value":[0.3,1.62,0.08],"easing":"smooth"}},
  {"op":"link","response":{"id":"splash","source":"flight","target":"water","kind":"touch","level":1.62,"at":171,"anchor":[0,1.62,0.08],"delay":1}}
]}}
```

```json
{"name":"ride_preview","arguments":{"proposal":"触水候选令牌","tick":172,"include_document":true}}
```

在 `ride_review` 对照 `before_cues` 与 `review.cues`。这个候选的 `contact.tick` 仍为 171，`contact.position` 为 `[0.3,1.62,0.08]`，`start` 为 172，`metrics.frame.commands` 为 6。`clipped=true` 表示延后使响应末尾被裁掉。即使 `eligible=true`，也应先看尾帧再决定是否采纳。查看 `active` 判断是否实际播放，`detected` 表示检测次数，`occurrence` 从 0 开始选择其中一次。

- 每个批次允许 1–64 步。可用 `set_track` 写完整轨迹，`key` 和 `remove_key` 改帧，`bind` 绑定成员，`detach` 默认把运动逐刻烘焙回原图层。`unlink` 删除响应，删除轨迹前先解除成员及其他引用。无效步骤使整批失败。
- `touch`、`leave` 检查穿越水平面，`enter`、`exit` 检查穿越指定半径的球面。`other` 只适用于球形范围，可指定另一条轨迹作为移动球心。`speed` 检查向上跨越速度阈值，`arrive` 取首次进入终点停留段的时刻，`end` 取末帧。每个目标图层只能有一个响应，且不能同时是轨迹成员。
- `limits` 可进一步收紧 `peak`、`total`、`alive`、`upper`、`stress`。查看 `blocked` 解释拒绝原因。`ride_review.metrics_truncated=true` 表示分层明细只列出前 16 个相关图层，整份作品的预算仍会检查。

### 单独确认采纳与撤销

只有启动时设置 `--write` 的会话才有写入工具。重连会清空候选，需在同一可写会话重新读取、试改和预览。查看原稿或预览父候选均不能替代预览最终令牌。获得明确确认后，传该候选的 `proposal` 及对应的原稿 `revision`。保存操作不会构建数据包。

```json
{"name":"ride_apply","arguments":{"proposal":"已预览候选令牌","revision":"原稿修订号","approve":true}}
```

需要撤销时，使用上次采纳返回的 `undo` 和新 `revision`。令牌只在当前可写会话内有效，最多保留最近 8 条撤销记录。当前文件、依赖或预算发生变化时，改传最新修订号也无法强行撤销。请先重新读取并合并修改，避免覆盖他人的编辑。成功撤销后将恢复原稿的完整字节，撤销令牌随即失效。

```json
{"name":"ride_undo","arguments":{"undo":"撤销令牌","revision":"采纳后的修订号"}}
```

本地回归见 `tests/mcp_ride.py`。设置 `MCFX_TEST_CLI` 指向已构建的 mcfx，在引擎目录运行 `python3 -B -m unittest discover -s tests -p mcp_ride.py`。测试仅在临时工程内执行写入和撤销。

## 0.82.1 从五种策略中选择调色目标

在 Studio 的「MCP 自动调色」选择评价策略，或直接给 `appearance_compare` 的 `mode=color` 请求添加 `strategy`。可选 `vanilla` 原版优先、`balanced` 双环境均衡、`contour` 轮廓优先、`atmosphere` 氛围优先和 `conservative` 保守。省略该参数沿用原有评分。显式 `guard` 仍控制局部保护条件。

```json
{"name":"appearance_compare","arguments":{"id":"den82_c","mode":"color","scope":"light","style":"reflection","strategy":"balanced","span":32,"background":"ink"}}
```

先看 `blocked`、`objectives` 和 `frontier.members`。通过保护条件后，若其他方案在每一项上都不更差并且至少一项更好，该候选会被淘汰。`null` 成员代表原稿。离线投影只比较底色与局部可读性。`observer_reference` 只在精确匹配原稿与改色回执时显示对应的双环境损失。`observer_status=unmeasured` 表示该候选没有匹配实拍。

选定候选并调用 `appearance_preview` 后再安排拍摄。`appearance_retest` 的 `strategy` 是选时方式，只接受 `spread` 或 `compact`。使用 `spread` 可以先预留独立时刻，再挑选训练点。下面另外留出整个侧视机位。

```json
{"name":"appearance_retest","arguments":{"proposal":"已预览候选令牌","renderer":"vanilla","strategy":"spread","views":["front","side","detail","top"],"holdout_views":["side"],"max_ticks":10}}
```

固定时刻可手动传 `ticks` 和其中的 `holdout_ticks`。抽检按整刻、整机位的并集保留。用 `renderer=complementary` 复核光影，分别审批两份计划。内置服务只生成计划，实拍和 `observer_iterate` 由源码工作区的 Observer 桥接器提供。

```json
{"name":"observer_iterate","arguments":{"jobs":["原版任务ID","光影任务ID"],"strategy":"balanced","renderer":"vanilla","max_rounds":3,"seconds":1800}}
```

双环境均衡要求同一调整、同一预算、同一机位与时刻的两份实测。`by_renderer` 分列训练与独立抽检结果，样本缺失时无法判断改善。后续轮次保留策略和抽检范围。`stop` 提示覆盖不足、局部退步、无进展或达到预算等原因。迭代不自动拍摄、不自动改写工程。详细规则见[多目标评价与自适应调色](ADAPTIVE.md)。

## 0.82 让灯芯照亮暗枝

打开已保存的星图工坊副本。以下 `tools/call` 请求只对「枫灯 · 映夜」的 `reflection` 光区试色。用 `appearance_preview` 查看候选。在同一连接把返回的 `proposal` 替换到后续请求中。没有推荐项时请看 `blocked`，不要自动放宽保护条件。

```json
{"name":"appearance_compare","arguments":{"id":"den82_c","mode":"color","scope":"light","style":"reflection","guard":"vanilla","background":"ink","intent":"contrast","span":32}}
```

```json
{"name":"appearance_preview","arguments":{"proposal":"PROPOSAL"}}
```

```json
{"name":"appearance_retest","arguments":{"proposal":"PROPOSAL","strategy":"spread","max_ticks":6,"renderer":"vanilla"}}
```

将 `renderer` 换成 `complementary` 获取光影计划。核对机位、时刻、抽检点和总预算。每份计划都要单独确认，收到原版和光影实拍结果后用 `observer_iterate` 决定是否继续。计划里的 `recommended` 或投影排名不能代替实拍判断。应用必须回到对应候选的原连接，先检查原稿版本并明确确认。

- 用 `ferry82` 的 `relay` 光区试点集，用 `ripples` 试水纹。候选只改变所选光区的调色，来源、受光部位、时序、采样与颗粒尺寸都要不变。
- 独立效果的自动试色支持统一光区。主轨光色在 Studio 的 Clip 属性里编辑。Observer 定向复测要求同一组可追踪的粉尘输出，遇到不支持的输出会拒绝创建计划。
- [联动工作流](UNIFIED.md) · [局部实拍](../dist/studies/ferry82/gallery/grade/index.html) · [第二轮的停止实例](../dist/studies/inspect811/gallery/index.html)

## 0.81.1 复测与迭代

[保护区、抽检、第二轮校正和停止条件](INSPECTION.md) 介绍了完整操作。`observer_iterate` 读取已完成的任务和原始采集回执，接受一份原版任务或两种渲染条件下的配对任务。每轮只生成待确认候选与定向复测计划。长作品默认使用多视角选时，以下旧实验可用 `strategy: "compact"` 重放单机位选时。

## 0.81 给一盏灯试色，复测有风险的时刻

用「书写笔 → 外观 → Agent 协作 → MCP 自动调色」选择「光区」。指定光区和意图，再选「分段保护」。可拖动窗口长度和容差，或点击数值直接输入。交付给 Agent 的草稿和返回的补丁都绑定原始内容和选定范围。补丁只允许调整这一层的调色，保留位置、半径、遮罩、发射器、层序和焦点帧。可以请 Agent 先保留原稿，列出每个候选退步最大的机位和时刻，再选择需要复测的候选。

在随附工程的副本上，用同一连接发送以下 `tools/call` 请求。`scope` 选 `light` 时，`style` 填光区 ID。下例只调整「染秋 · 随枝映光」的局部光色。省略 `emitters` 时会自动找出作用范围，要求最多 16 笔并已锁定采样。

```json
{"name":"appearance_compare","arguments":{"id":"qiu81_c","scope":"light","style":"pool","mode":"color","intent":"contrast","guard":"balanced","span":32,"background":"ink"}}
```

| 保护目标 | 额外关注 |
|---|---|
| `vanilla` 原版优先 | 轮廓弱边 |
| `balanced` 兼顾明暗 | 深浅两种底色、高亮与跳动 |
| `subject` 突出主体 | 目标的弱边和局部对比 |
| `soft` 柔和 | 过亮、跳动 |
| 省略 `guard` | 沿用全程平均评价 |

`span` 默认 40 刻，可选 5–160。`tolerance` 默认 0.01，可选 0–0.04。对齐五个机位下相同的可见区间。分段代价增加或对比下降超过容差、弱边或高亮增加超过两倍容差、单帧风险增加超过三倍容差、机位缺测都会阻止推荐。`time_review.risk_windows` 列出重点时段，`time_review.retest` 按可用实机机位列出建议点。只有安全候选在预算内胜过原稿并且无并列时，才优先考虑它。投影估算不会替代光影实测。

把下面的「候选编号」换成 `trials` 里某一项的 `proposal`。即使没有推荐项，也可以检查退步的候选。请先预览。定向复测接受从已保存作品或 Studio 草稿出发的单步试色，要求点位和尺寸不变、输出有实际改色、固定原点、单次播放、`report_only` 预算、最多 600 刻、每刻 512 点、合计 100,000 点。

```json
{"name":"appearance_preview","arguments":{"proposal":"候选编号"}}
```

```json
{"name":"appearance_retest","arguments":{"proposal":"候选编号","renderer":"vanilla","views":["detail","top"],"ticks":[134,167,195]}}
```

省略机位和时刻时，优先取有改色覆盖的局部风险点。若只剩极小波动，改取近十刻累计改色强度最高处及其前后两刻。手动最多设四个机位和十二个不同的有效时刻。每台机位从头走完原稿 A、候选 B、再次原稿 C，各有 80 刻尾窗。光影把 `renderer` 换成 `complementary`，单独生成计划。原生服务只生成计划，无需启动游戏。实机需要工作区中的 `observer_optimize.py --allow-capture`、独立实验预览服与对应渲染配置的客户端。确认计划后给桥接进程发送 `observer_enqueue`，传入刚返回的 `plan_sha256` 和 `approve: true`。用 `observer_status` 等待完成，再用 `observer_compare` 复算同一个 `job`。

若复拍后已改稿、改预算或移除来源，`observer_compare` 会保留可复算的画面证据，返回 `obsolete: true` 和 `source_changed` 或 `source_unavailable`，并清空推荐。基于当前工程重新取样后再作决定。计划内容或原始图像校验失败时直接报错。

比较只使用改色点近几刻的投影，剔除其他点覆盖的区域，少于 32 像素的样本单列。`drops` 表示候选比两次原稿的均值差，差幅超过两次原稿之间的差距。`no_support` 表示没有足够像素。结果始终保留 `recommended: null`，单次局部定格无法评估播放稳定性或整部作品。源文件、预算或计划变动后请重新预览。只有另行确认保存时，才对可写连接使用 `appearance_apply`。Studio 草稿请在原窗口审核后再接受。

### 在《染秋 · 随枝映光》上复做实测

上面的 `balanced` 会保留本次原稿。要复现已经拍过的候选，使用以下参数。请求中的 `qiu81_c` 是《染秋》三版里的 C，复拍页中叫作「原稿」。

```json
{"name":"appearance_compare","arguments":{"id":"qiu81_c","mode":"color","scope":"light","style":"pool","guard":"vanilla","background":"ink","intent":"contrast","span":32}}
```

在同一连接中选 `contrast-bold` 返回的 `proposal`，先请求 `appearance_preview`，再按需请求计划。自动选点给出俯视第 169、171、173 刻。实测把第 171 刻与五个前后对照时刻放在一起，用四个机位分别复拍。

```json
{"name":"appearance_retest","arguments":{"proposal":"候选编号","renderer":"vanilla","views":["front","side","detail","top"],"ticks":[95,134,167,171,195,232]}}
```

实测只提高 `pool` 层明度约 0.122，9,138 处输出有 1,328 处发生 RGB 改变。相同修订、参数与候选才能看到 `observer_reference`，其中包含来自[复测记录](grading-0810.json)的局部退步与样本不足位置。离线排序仍独立，只替你筛出值得看的方案。

原版与光影各 23 组达到取样门槛。候选色差分别有 14 组和 18 组提高，3 组和 2 组降幅超过两次原稿之间的差距。打开[原稿与候选](../dist/studies/lamp81/gallery/grade/index.html)，先看正面第 134 刻，两种渲染器都有退步。想继续试，可以缩短此段提亮时间，在第 171 刻附近保留高光，然后为新的原稿和候选重新生成复测计划。

## 0.80 试六种颜色，保留原稿

在 Studio 里操作时，展开「书写笔 → 外观 → Agent 协作 → MCP 自动调色」。选本笔、共享、全作或光区，选意图和参考背景，点「复制自动调色请求」。这会把完整草稿及相应的 `tools/call` 参数放入剪贴板。只交给可信任的 Agent。可以这样委托。

> 请按我复制的参数试色。告诉我改善最大的机位和有退步的机位，列出导出改色数与在场上界。只有推荐明确、点位和粒径一致时，才用 appearance_preview 返回 studio_patch 让我在 Studio 预览。不要写盘。

回到同一窗口，在「Agent 协作」粘贴补丁，点「预览候选」，展开参数变更，检查调色作用到了哪些笔触。自动调色会锁住复制时指定的范围，即使共享与全作碰巧影响同样几笔，也不能相互替换。组合编辑请改用「复制本次草稿」重新委托。继续编辑或重新复制草稿后，旧补丁会失效。

用随附工程做一次局部自动调色。以下 JSON 是同一个 MCP 会话的 `tools/call` 参数。先读「染秋」的高枫叶缘，顺便查工程库中同名外观。`project_list` 的 `shared_looks` 返回库 ID，`schema_get` 的 `kind` 选 `look` 可取独立格式。`library.uses` 只列确实带有来源记录的作品，同名的独立外观不计入引用。

```json
{"name":"appearance_read","arguments":{"id":"maple80","emitters":["north"],"library":"leaf","background":"grove"}}
```

把 `revision` 替换成上一步的作品修订号。`mode` 选 `color`，省略 `variants` 时自动试六种方案。`intent` 选 `contrast` 改善对比、`warm` 偏暖、`cool` 偏冷或 `muted` 降低饱和度。背景可选 `ink` 暗场、`paper` 浅色、`grove` 林地。建议以实际使用环境为准。

```json
{"name":"appearance_compare","arguments":{"id":"maple80","revision":"作品修订号","emitters":["north"],"mode":"color","background":"grove","intent":"warm","limits":{"upper":488}}}
```

检查 `guidance`、`recommended` 和各候选的 `sampling`。自动试色只改选中笔触的本笔色调及调色帧，保留色标、遮罩、传播、扫光与工程库。采样与粒径必须不变。实际写出的 RGB 有变化，且同时满足锁点、可见和预算条件，才会进入排序。`rankable` 表示可以排序，`eligible` 表示来源和预算允许后续采纳。`keep_original` 和 `review_tie` 均不推荐改色，后者的 `tied_names` 列出同分方案。`cost_change` 小于零表示预估改善，偏暖等意图控制候选范围，不代表艺术优劣。

在同一会话选一个返回的 `proposal` 替换占位文字，按第 167 刻预览。即使有推荐，也先在 Studio 和游戏中查看。

```json
{"name":"appearance_preview","arguments":{"proposal":"选中的令牌","tick":167,"include_document":true}}
```

如果已知道想要的调色幅度，提供 `variants` 并移除 `intent`。`balance` 对基础色调和每个调色帧叠加色相、明度、冷暖，乘以饱和度和混合量。`grade` 替换本笔调色，`track` 替换整条颜色配置，包含关联 ID、时差和遮罩。替换前先读原值。

```json
{"name":"appearance_compare","arguments":{"id":"maple80","emitters":["east"],"mode":"color","background":"ink","limits":{"upper":488},"variants":[
  {"name":"暖一点","edits":[{"op":"balance","delta":{"warmth":0.16,"saturation":1.04}}]},
  {"name":"收暗","edits":[{"op":"balance","delta":{"lightness":-0.045,"saturation":0.94}}]}
]}}
```

批量调色可以省去逐笔替换。仅在自动试色时，把 `scope` 从默认的 `local` 设为 `shared`，同时指定 `style`（例如 `leaf`），即可统一调整作品里所有引用该外观的笔触。`scope` 设为 `master` 时调整全作。两种范围都要省略 `emitters` 和 `variants`，不写入工程库。受影响的笔触必须全部可见、锁定采样且至多 16 笔。预览列出 `appearance_review.affected`、`review_colors`，Studio 草稿以 `mcfx-grading-patch-v1` 返回调色层。

```json
{"name":"appearance_compare","arguments":{"id":"maple80","mode":"color","scope":"shared","style":"leaf","intent":"cool","background":"ink","limits":{"upper":488}}}
```

`sampling.recolored` 和 `resized` 统计内部差异，`output_recolored`、`output_resized` 和 `first_output_appearance` 统计导出格式实际可辨的差异。颜色分数为离线估计。原版和光影的配对画面、局部背景和实测在场峰值需另查。试算和预览都不写盘，采纳、撤销和草稿流程见下节。

### 查看平均分之外的变化

每个有效的颜色候选在 `trials` 和预览的 `appearance_review` 中都带有 `view_review`。`views` 逐机位列出相对原稿的对比、弱对比占比、亮点重叠、亮度变化和有效覆盖变化。正数表示变大。`higher_cost` 列出综合评分代价上升的机位，`missing` 列出无法比较的机位。单机位的最长断口也只取这个机位。全作排序采用跨机位最大断口，和单机位代价的平均值可能有差异。

将上面共享请求里的 `style` 换成 `bark`，`intent` 设为 `contrast`，`background` 设为 `ink`，即可复现[「染秋」枝干复测](../examples/AUTUMN80.md#枝干提亮实机复测)。对应的那一个候选附带 `observer_reference`。只有保存过的同一份原始文件、无额外预算、相同调色条件和相同文档改动才能匹配。修改作品、传入草稿或换一轮候选后，未匹配的项不带这份参考。不要按作品名沿用统计。

`observer_reference.vanilla` 和 `.shader` 各自返回能比较的组数、固定区域色差、可辨像素占比和 `contrast_drops_beyond_repeat`。最后一项列出降幅超过两次原稿差值的机位和刻。先检查这些位置，再决定是否交给用户预览。对比度估计与实测定格的取样不同，两者不能直接相减。定格复测不用于推断播放时延。

[调色操作](COLOR.md) · [外观评分和播放异常](ANOMALY.md)

## 0.79 让 Agent 试笔

先在只读服务中打开示例工程，取「芦雪」作为原稿。下列 JSON 是 `tools/call` 的 `params`。同一会话先读取修订号，再试算。

```json
{"name":"appearance_read","arguments":{"id":"snow78"}}
```

```json
{"name":"appearance_compare","arguments":{"id":"snow78","revision":"原稿修订号","limits":{"upper":488}}}
```

不提供 `variants` 时，服务分别试验原始颗粒的 85%、90%、95%、105% 和 112%，每组先锁定当前采样。`recommended` 是合格候选里排位最高的令牌，也可能为空。还要查看 `guidance`。`keep_original` 表示原稿符合预算且候选没有改善，`review_budget_recovery` 表示候选让超限原稿回到预算内，`review_visual_gain` 表示值得检查视觉改善。没有同时满足可见、锁点和预算的候选时返回 `no_visible_locked_candidate_within_budget`。

`sampling` 按当刻输出顺序核对位置、源点与发射层，另外列出尺寸和颜色变化。`first_change` 指向首个排布差异，`first_appearance` 指向同一位置与来源首个尺寸或颜色差异。没有差异时对应值为 `null`。`gap_change` 与 `longest_change_px` 为候选减原稿，负数代表估算缺口减小。0.79.1 起，排序在平均缺口率与最坏断口像素数除以 100 的基础上，加入可辨程度、低对比、亮点重叠与明度变化，八位小数同分时优先在场上界较低者。`views` 中有每个机位的平均颗粒直径、最坏断口时刻及弧长。投影按近景导出档求得，仍需用 Observer 验证实际播放。

想只修一枚花瓣，指定图层与 1 至 6 个方案。每个方案从同一原稿出发，按顺序执行最多 128 步。省略 `emitters` 时优先采用 Studio 草稿内选中层，其他来源默认使用所有启用的笔触，一次至多 16 层。

```json
{"name":"appearance_compare","arguments":{"id":"frost79","emitters":["ray08"],"variants":[
  {"name":"瓣尖飞白","edits":[{"op":"paint","dab":{"arc":0.86,"radius":0.18,"hardness":0.35,"look":{"size":0.79,"tint":[0.86,0.96,1],"mix":0.87}}}]},
  {"name":"逆向凝霜","edits":[{"op":"sweep","sweep":{"start":150,"end":186,"from":1,"to":0.1,"radius":0.14,"look":{"size":1.15,"mix":1,"tint":[0.89,0.98,1]}}}]},
  {"name":"末段收墨","edits":[{"op":"key","tick":226,"smooth":true,"look":{"size":0.84,"fade":0.18}}]}
]}}
```

```json
{"name":"appearance_preview","arguments":{"proposal":"上一步选中的令牌","tick":181}}
```

- `base` 设置整笔 `look`，`scale` 乘上一个 `factor`，`lock` 接受 `locked`。`paint` 传 `dab`，`erase` 传 `arc` 和 `radius`，`clear_marks` 清除局部。`sweep` 设置沿线高光，传 `sweep:null` 移除高光。`key` 新增或替换指定刻，`delete_key` 删除指定刻，`reset` 清除这一笔的整套精修。
- 在 Studio 的「Agent 协作」点「复制本次草稿」，用 `draft` 对象替换已保存的 `id` 与 `revision`。预览返回的 `studio_patch` 可以交给 Studio 再检查和采纳，草稿本身不能由服务写入。超限时检查 `studio_blocked`。
- 已保存工程使用 `--write` 时，先查看预览并征得作者同意，再调用 `appearance_apply`，传同一会话的 `proposal`、原稿 `revision` 和 `approve:true`。用返回的 `undo` 和更新后的 `revision` 调 `appearance_undo` 可恢复原始字节。保存不会重建数据包。多次试算的候选只在当前会话中保留最近 12 条。

## 0.78.1 估算多人投递

```json
{"name":"runtime_analyze","arguments":{"id":"snow78","distances":[12,20,24,25]}}
```

`current`、`shared` 与 `per_viewer` 分别使用当前策略、共享距离档和逐人距离档，按 1、4、8、16 个同步实例分别返回服务器发射命令、合计收包上限和每位观众的在场预测。最多可传 32 个距离。与「芦雪」或「一穗」原始真源摘要及四人站位完全匹配时才附带 `reference`。其中 `measurements` 是四个独立协议连接的记录，`front_single_client` 是另行测量的单客户端数据。归档的分档参数见 `measured_split_policy`。不要将本机耗时外推成其他作品或服务器的保证。

用 `runtime_analyze` 核对实测时，先比较 `per_viewer.policy.culling` 和 `reference.measured_split_policy.culling`。未设置预算的「芦雪」在 25 格处，逐人候选按默认最远距离 28 格估计 3,471 包。实测分档设到 24 格，该观众收 0 包。测试站位不会自动改写工程预算。

[纯原版多人基线与复核方法](VANILLA.md) · [外观精修手册](REFINE.md)

## 0.78 用 Agent 试一阵风

先在只读模式打开示例工程。用 `motion_read` 查看第 142 刻三根苇的受风程度。`world_arc` 是包含组变换和挂点的九个弧长位置。`tip_samples` 给出各动作在梢点的源时刻、传播偏移、遮罩、覆盖率和约束前的位移。`release_tick` 表示最后一刻保持挂接。离枝条件没达到时，`cue_unreached` 为真。这些值来自几何求解，画面仍需在游戏里确认。

```json
{"name":"motion_read","arguments":{"id":"snow78","tick":142,"trace":{"layer":"rush","ticks":[83,108,142,169,199]}}}
```

`trace` 可选，传一笔的图层 ID 和 1 至 32 个不重复的刻，按请求顺序返回根点、梢点、未弯曲的梢点与弯曲距离。试算和预览时也可以这样比较动作。

下面的候选将峰值推迟 8 刻，中心在第 170 刻移到新位置，并减弱一根苇梢受到的风。`tools/call` 中替换 `revision` 为上一步的值。也可预览 Studio 的未保存草稿，把 `id` 和 `revision` 一起换成复制来的 `draft` 对象。

```json
{"name":"motion_edit","arguments":{"id":"snow78","revision":"原稿修订号","tick":150,"edits":[
  {"op":"key","motion":"breeze","from":142,"tick":150,"delta":[1.17,-0.41,-0.26]},
  {"op":"origin","motion":"breeze","tick":170,"point":[0.25,3.4,0.1]},
  {"op":"mask","layer":"bank","motion":"breeze","arc":0.92,"weight":0.55,"radius":0.16}
]}}
```

```json
{"name":"motion_preview","arguments":{"proposal":"motion_edit 返回的编号","tick":150,"include_document":true}}
```

检查 `affected`、`motion_review`、`metrics` 和 `blocked`。再用 `viewport_capture` 看同一候选的画面。单次试算的 `affected` 包括受影响的子笔触，逐层负载详情最多 16 层，超出时 `metrics_truncated` 为真。总预算始终计算整件作品。继续试验时可把父候选的 `proposal` 传给 `motion_edit`，更换分支后需要重新预览。传入的 `id`、`proposal`、`draft`、`document` 四选一。

多笔作品用 `id` 取景时需要明确给出 `emitters`。下面两次均选择九笔、使用同一相机和相同余辉窗口，第二次替换 `proposal` 即可。返回的是离线投影，无法代替原版或光影实测。

```json
{"name":"viewport_capture","arguments":{"id":"snow78","emitters":["rush","bank","pool","edge","slip","snow","ice","glint","fluff"],"tick":150,"camera":0,"history_ticks":6}}
```

```json
{"name":"viewport_capture","arguments":{"proposal":"motion_edit 返回的编号","emitters":["rush","bank","pool","edge","slip","snow","ice","glint","fluff"],"tick":150,"camera":0,"history_ticks":6}}
```

用随附工程演练这组调用，`fluff` 的最后挂接刻应当从 133 变为 141。峰值、发射总量和文件修订号可以在提交前单独复核。试算本身不会修改工程。

| `edits` 中的操作 | 输入和作用 |
| --- | --- |
| `put`、`remove` | 传完整 `clip` 新建或替换，按 `motion` 删除不再引用的动作 |
| `extract` | 传 `layer` 和新 `motion`。`matching` 同时提取严格成比例的曲线，`link_releases` 把固定刻改成相对标记 |
| `key`、`delete_key`、`marker` | 传 `motion` 和 `tick`。`key` 另传 `delta`，可用 `from` 移动已有帧和标记。`marker` 另传 `name`，省略 `tick` 则删除标记 |
| `switch`、`field`、`origin` | 传 `motion`。调整 `enabled` 或 `solo`，用完整 `field` 设置风场，省略时移除。`origin` 用 `tick` 和作品坐标 `point` 记录中心 |
| `bind`、`unbind`、`mask` | 传 `layer`。`bind` 以完整 `drive` 替换这一笔的参与参数。解绑与绘制使用 `motion`，绘制另传 `arc`、`radius`、`weight` |
| `release`、`local` | 传 `layer`。已有挂点才能用 `cue` 或固定 `tick`，两者都不传时保持挂接。`local` 用完整 `flex` 替换本笔修正，省略时清空 |

每批 1 至 128 步，整批检查引用和参数。`edits` 的 `bind`、`field`、`put` 和 `local` 都是完整替换，局部修改时先读当前值。`schema_get` 的 `kind` 选 `pattern` 可看作品格式，选 `gesture` 可看工程动作格式。`motion_library` 不传参数列出动作 ID，传 `id` 得到 `clip` 和资产修订号。导入时给副本分配新 ID，再用 `put` 与 `bind`。

Studio 草稿和内联文档只在内存里试验。草稿即使显示 `eligible=false` 也能在预算允许时生成 `studio_patch`。把它粘回同一窗口，点「预览候选」，检查参数和画面，再点「采纳动作候选」。Ctrl+Z 可撤销。补丁仅允许修改共享动作、参与参数、局部柔性、已有挂点的离枝条件以及节奏字段。

对已保存的作品，只有开启写入的服务可在作者确认后使用 `motion_apply`。必须传入同一会话已预览的 `proposal`、对应原稿的 `revision` 和 `approve=true`。预算超限、原稿或依赖变化都会拒绝。`motion_undo` 传上次返回的 `undo` 和新 `revision` 还原保存前的原始字节。保存后仍需重新构建。`motion_store` 只写工程动作资产，传 `clip` 和 `revision`，首次为 `new`，后续使用 `motion_library` 返回的资产修订号。它不会改动已导入的副本，也不在作品撤销历史里。

## 0.77 按机位和时刻定向复测

在 [Observer 桥接器](#只读复核和可选采集) 中先查已有实测。「点睛」三版的档案位于 0.76 风柳组，含同包、同镜头、三次换序的原始记录。以下两步只读，默认不启动客户端。

```json
{"name":"observer_compare","arguments":{"study":"willow76"}}
```

`retests` 最多列出四处值得复查的局部变化。逐笔、逐机位对照原稿，每个已测的刻都参与检查，排除已知同指令前缀。优先检查整笔消失增加、最长断口超出容差和预先选定的关键刻，同机位不重复列出重叠窗口。`paired_px` 是三轮中各自相对原稿的断口增量，`baseline_range_px` 为原稿同处极差，`gap_change` 为这条笔触 255 个区间的缺失率变化。单次增加可能来自随机寿命。选择复查位置时，建议同时看变化幅度和有几轮都变差。

例如上轮第 251 刻未列入预先选定的关键刻。「行笔」下尾在正面三轮分别多出 10.17、12.87、17.88 像素断口。可先复测此处，也可手动指定一直关注的第 257 刻近景。

```json
{"name":"observer_retest","arguments":{"study":"willow76","view":"detail","tick":257}}
```

- `study` 可选 `willow76` 或 `kite75`。对新完成的桥接器任务，用 `job` 代替 `study`。首次任务须由 0.77 及以上版本的桥接器采集，任务目录应保留原包、实测回执和 `reference.json`。原始工程修改后仍可复查当时的包。
- 成对省略 `view`、`tick` 可选择首条复测建议。手选必须来自同一份实测。窗口只使用相邻、已采的前后各两刻，遇到缺帧即停。快慢两段若只覆盖一段，再取另一段最近的一刻对照。上述例子会拍摄第 1 刻空场、245 刻慢段和 255–258 刻快段。
- 核对 `evidence=retest_plan`、`views`、`critical`、`items[].sha256`、`retest.previous` 与 `passes`。获得作者对这份计划的批准后，可按下节用 `observer_enqueue` 提交 `plan_sha256`。桥接器使用原包和当时的参考线，检查包、时长、部署方式、原版机位、分辨率、帧率上限和垂直同步。保留三版、三次换序与逐刻和实时两种模式。单镜头共 18 轮，每轮仍从第 0 刻播完全部动作和 80 刻尾段，以保留余辉和事件历史。
- 完成后用 `observer_compare` 复核新任务。`retest.delta` 是各版此次相对上次同包同机位、相同采样刻的变化，`variants` 则是本次各版之间的比较。首测告警继续留在原档案，`retest.prior_alerts` 为上次带告警的轮数。局部报告标注 `scope=local` 和 `partial_views`，`recommended` 总为 `null`，不会覆盖原有的全机位候选回执。提交原稿前请另测四个机位。

### 只查看新稿的一两处

新动作或新补笔方案可在内置 `observer_plan` 中指定 `views`，可选 `front`、`side`、`detail`、`top`，每个机位 18 轮。省略时保留四个机位。挂接实例按实际母版解析后的曲线计算参考点。三版共用同一条参考线，适合比较同一造型的采样策略。风柳 0.77 三版各有不同形变，请分别选取同一版内的采样策略，避免把叶尖的位置变化算成断线。比如检查「一枝三叶」的第二片叶子。

```json
{"name":"observer_plan","arguments":{"id":"trio77","emitters":["second"],"views":["detail"],"slow":[80],"fast":[95,96,97],"critical":[96]}}
```

从源码引擎目录运行下面的只读检查，替换为你的工程路径。第一条复核封存实机图。第二条经 stdio 返回计划，使用工作区发行编译器，或另加 `--compiler` 指向当前的 mcfx。测试脚本默认没有采集权限。仅在明确批准后，可给第二条命令追加 `--approve-plan` 与预览过的完整摘要。查询时使用同一工程路径，将 `--study` 及其后参数改成 `--job` 和返回的任务编号。

```sh
python3 -B tests/mcp_observer.py FocusedReplay
python3 -B tests/mcp_retest.py --project /path/to/project --study willow76 --view detail --tick 257
```

## 0.76 用实机画面比较三版笔触

先固定慢段、快段和最在意的刻，再决定要不要占用游戏实测。内置的 `observer_plan` 在只读会话也能使用。下面用「点睛 · 守形」演示。工程里用别的 ID 时换掉 `liu_a`，未保存的作品可用完整的 `draft` 或 `document` 代替 `id`。

```json
{
  "name": "observer_plan",
  "arguments": {
    "id": "liu_a",
    "emitters": ["tail_high", "tail_low"],
    "slow": [139, 165, 173, 191, 233, 245],
    "fast": [154, 155, 156, 157, 158, 159, 182, 183, 184, 185, 186, 187, 246, 247, 248, 249, 250, 251, 252, 253, 254, 255, 256, 257, 258],
    "critical": [246, 248, 250, 254, 257, 258]
  }
}
```

- A 是当前原稿。省略 `proposals` 时，B、C 按 `even`、`joint`、`off` 的顺序挑选与原稿不同的前两种 `cadence.screen.balance`，保留其他设置。也可传两个来自 `contour_optimize` 或 `cadence_compare` 的候选令牌。要求两者直接来自同一原稿，沿用选中图层和测量条件，源与近景的粒子总量及单刻峰值均不增加。
- `slow`、`fast` 各至少选一刻，两组互不重叠，合计最多 31 刻。另留第 1 刻作空场。给 `critical` 选 1 至 8 个已列入快慢段的刻。每次选 1 至 4 条已启用屏幕分析的笔触，测量时应已写完且仍在显示。作品须非循环，最长 600 刻，第 0、1 刻均无发射。桥接器的单版上限为 10 万条粒子命令、15 万个粒子请求，单刻上限分别为 512 和 768。
- 返回 `evidence=offline_plan`、三份输入摘要、预算、`proposals` 和 `plan_sha256`。可用 `candidate_render` 和 `cadence_preview` 看 B、C 的关键刻。计划不会启动游戏。仅桥接器取数据时需要 `include_inputs=true`，该选项返回完整解析后源文、逐刻预算和每条笔触的 256 个参考点。

### 只读复核和可选采集

本地源码工作区提供 Observer 桥接器 `mc-tools/particle-engine/observer_optimize.py`。在 Linux 或 WSL 将下列启动项注册为一个 stdio MCP 服务，用工程的绝对路径替换末尾参数。脚本直接复用同一只读 `mcfx mcp` 进程，候选令牌只在这个会话内有效。默认使用工作区 release 编译器，也可由启动者通过 `--compiler` 指定匹配本版的本地 mcfx。桥接器需要源码工作区的实验服工具，独立 Studio 压缩包内的服务只提供试算和计划。

```sh
python3 -B mc-tools/particle-engine/observer_optimize.py --project /path/to/project
```

1. 复核本地已完成的实测可调用 `observer_compare`，参数为 `{"study":"willow76"}` 或 `{"study":"kite75"}`。也可以在引擎目录直接执行 `python3 -B observer_receipts.py willow76`。需有对应的 `docs/playback-*.json`、`dist/studies` 原始回执和实测 ZIP。桥接器会复核报告、实测包、源文件、关键帧原图及收包回执的摘要，再读取报告里已测得的像素计数。复核旧版时若保留了 `pulse751/pulse.json`，还会逐轮核对快慢段基线。
2. 需要重新采集时，先准备 1.21.8 原版专用 Observer、隔离预览服和 Python 的 NumPy、SciPy、Pillow，启动桥接器时加 `--allow-capture`。展示计划和预计占用后，只有用户明确同意该计划才可调用 `observer_enqueue`，参数为 `{"plan_sha256":"上一步返回的摘要","approve":true}`。它只接受本会话最近一次成功生成的计划，重新检查修订并且只提交一次。桥接器不接受外部命令、ZIP、文件路径或自选服务器地址，始终关闭工程写权限。
3. 任务返回 `job`。调用 `observer_status` 时传 `{"job":"返回的任务编号"}`，建议每分钟至多查一次。工作区同时只跑一个任务。桥接器在后台编译三份临时数据包，使用独立预览服并由 Observer 负责部署和恢复。按 ABC、BCA、CAB 轮换顺序，每版在所选机位各做一次逐刻截图与一次实时播放，默认四机位共 72 次。工作记录在 `mc-tools/.research/observer-optimization`，原始采集由 `particle-preview-1.21.8/profiles` 保存。状态中的 `archives` 列出完成的批次。任务失败保留日志，不自动重拍。
4. 状态为 `complete` 后用相同的 `job` 调用 `observer_compare`。新任务从逐刻 PNG 与对应机位空场的差异重算覆盖，使用 6 像素邻域和每笔 255 个有序区间。还会核对近景档逐刻实收包数、总量和峰值。若启用了距离剔除，需确保所选机位都落在近景范围内。四机位采集的候选仍在原会话时，实测回执自动接入 `observer_review`，可用 `candidate_compare` 查看。工程修订或预算已变化时旧结果不再推荐，草稿需回原窗口复核。任何结果都不自动应用或发布。

### 如何决定是否改稿

`visual_order` 按关键段整笔消失次数、最长断口和快慢段缺口排列。采纳建议单独看 `recommended`。返回 `null` 时保留原稿，并查看各版 `blocked`、`delta`、`checkpoints`、`alerts`。

- 同版三轮的极差是经验噪声参考。候选至少有一项改善超过原版极差，并超过缺口率 0.5 个百分点或断口 12 像素，且三轮中至少两轮改善。逐刻命令可展开时，`first_change` 给出首次差异，完全位于该刻之前的 `control_segments` 只作噪声对照。例如 0.75 的 `fin_b` 和 `fin_c` 相对 `fin_a` 分别从第 247 和 246 刻开始变化，两者此前慢刻的差异都不计入改进。
- 分段缺口率上升超过 0.5 个百分点、任一机位分段上升超过 2 个百分点、整笔消失增加、局部断口增幅超过 12 像素都会阻止推荐。新计划会进一步采用所选层里更小的 `max_loss_px`。若两个候选都通过，还需彼此对照。无法分出可靠优劣时也保留原稿。
- 实时收包间隔大于 100 毫秒或客户端帧间隔大于 50 毫秒会保留告警并暂停推荐。丢包、机位不匹配、笔触被裁切、回执不全或摘要错误会拒绝比较。三轮测量不能证明统计显著性，遮挡、余辉和交叉笔迹仍会干扰判读。光影片段另供目视复核，不混入原版计分。

## 0.75 先看断得最厉害的几刻

默认只读连接即可试算。打开「点睛」的 0.74 智能补笔基准，选中尾线，复制本次草稿。可以这样委托 Agent。

> 保留原稿、鱼身飞白和每刻预算，同时看上尾、下尾。重点对比第 250 和 258 刻，再检查其他时刻有没有更长的断线。给我两个值得看原图的候选。没有合格候选时说清原因。先不要保存。

下面以工程中的 `fin_a` 为例。用剪贴板时，把 `id` 换成完整的 `draft` 对象。也可以传 `document` 或 `proposal`，四种来源只选一种。

```json
{
  "name": "contour_optimize",
  "arguments": {
    "id": "fin_a",
    "emitters": ["tail_high", "tail_low"],
    "ticks": [250, 258],
    "max_trials": 5,
    "target_px": 120,
    "max_missing_ticks": 2,
    "limits": {"peak": 42, "total": 4546}
  }
}
```

`ticks` 是额外检查的时刻，排程仍在作品允许的整个时段内调整。可给 1 至 8 个互不重复的刻，每刻至少一条选中笔触在参考镜头中可见。省略时，服务先从原稿选择至多四个高风险时刻，再让所有方案共用这组检查点。若要明确限制局部规则的作用范围，使用下文的 `stroke_repair`。

### 怎么读结果

1. 看 `baseline.continuity` 和各方案的 `variants[].summary.continuity`。在 `checkpoints` 中按 `id` 和 `tick` 对照，查看 `camera`、断口弧段 `arc`、最长缺口 `longest_px`、当前是否整段消失 `vanished` 和持续缺失刻数 `missing_ticks`。各指标可能对应不同的机位。机位及弧段指向最长缺口。
2. 看 `watched` 的检查点汇总及全程汇总。全程的 `gap` 是选中层所有活动刻的平均预测缺口率，`vanished` 是发生整段缺失的图层与刻数组合数，`over_px` 和 `over_time` 统计超过像素、持续时间目标的组合数。`checkpoints_met` 和 `targets_met` 分别表示检查点、全程是否都达到目标。候选可以有所改善但仍未达到目标。
3. 看 `ranked` 和 `recommended`。先比整段消失，再比最长断线超限、持续缺失和平均缺口。相同评估摘要只列一次。没有合格改进时 `recommended` 为 `null`，可在 `variants[].blocked` 或 `error` 中查看原因。只有通过筛选的方案会分配会话内的 `proposal`。`inline_document` 仅表示剪贴板或内联作品不能写入磁盘，剪贴板候选仍可以回传 Studio。
4. 取 `observer_shortlist` 中最多两个候选，各调用一次 `candidate_render` 和 `cadence_preview`。用相同的机位、刻数和余辉长度查看。若有对应的实机记录，可按下文调用 `observer_review`，再用 `candidate_compare` 对照。自动优化只做离线试算，不启动游戏、写入工程或替作者批准候选。

```json
{"name":"candidate_render","arguments":{"proposal":"换成入围的 proposal","ticks":[250,258],"cameras":[0,2],"history_ticks":3}}
```

### 一次试算具体改变了什么

上面的请求对 0.75 的 `fin_a` 试了五种方案。下面取基准和两个入围候选，列出两条尾线各自最差镜头的断口长度，单位为 1280 × 720 投影像素。

| 离线试算 | 上尾 250 | 上尾 258 | 下尾 250 | 下尾 258 |
|---|---:|---:|---:|---:|
| 智能补笔基准 | 207.2 | 120.9 | 60.4 | 39.8 |
| 守形补笔 | 96.5 | 120.9 | 60.4 | 39.8 |
| 断口加密 | 96.5 | 109.5 | 98.8 | 27.9 |

「断口加密」让四处断口都短于 120 像素，代价是第 250 刻的下尾变稀。它仍未满足持续缺失目标，`checkpoints_met` 为假。如果下尾是画面重点，可以选「守形补笔」，或补一条局部保护规则再试。画廊里的「点睛」三版只改变连续性策略，未把额外的自动加密候选混入实拍。

### 搜索范围和保护

- 所选层需要已有可见的 `cadence.screen`。可先用 `selection_read` 看选区和机位，或用 `stroke_repair` 创建带屏幕分析的候选。试算次数上限 `max_trials` 从 1 到 6，默认 5。依次尝试守形补笔、均衡补笔、断口加密、断口调时、意境补笔和守形采样。跳过已与原稿相同的整层配置。
- 加密和调时方案根据原稿检查点的超限断口追加单刻规则。已有标记与该弧段重叠或规则已满时跳过。保持原镜头、采样间距、覆盖半径、前瞻长度、飞白和已有规则。用 `cadence_preview.review_layers` 核对实际修改。
- `target_px` 支持 4 至 2048 个参考像素，`max_missing_ticks` 支持 1 至 32 刻。指定时会写入各候选的选中层。省略时保留各层设置，并以选中层中较严的目标评估。像素以 1280 × 720 为参考，实际画面会受视角、遮挡、粒子寿命和光影影响。
- 锁定原稿及近景档的命令和请求粒子数量上限，检查全程总量及单刻峰值。跨层借点后，所有参与屏幕分析的层都要复核。可通过 `limits.alive` 和 `limits.stress` 另设预计在场、压力峰值上限。
- 检查点或单层最坏值超限且继续变差、整段消失增多、测量范围变化、编译告警和超预算都会拦截候选。默认不允许选中层全程平均缺口率上升。`gap_delta` 为候选减原稿的差值。只有创作者接受取舍时才指定 `gap_tolerance`，范围 0 至 0.02。例如 `0.005` 表示允许最多上升 0.5 个百分点，仍须改善优先级更高的指标。

## 0.74 让 Agent 从鱼尾的缺口开始补笔

在 Studio 的「书写笔 → 补笔」里选一条尾线，拖动播放头到想检查的刻。局部调整要先点「应用」才会进入作品。展开「Agent 协作」，点「复制本次草稿」。这份草稿包含已应用到画布的作品、预算、选中层和播放头。它不包含还在试算的调整。可以这样请 Agent 工作。

> 保留原图，检查这条尾线快速翻转时的断口。只在第 245 到 258 刻试两种补法，不加命令。比较正面和侧面，再检查被借走的点。告诉我哪一版值得看，返回原图与候选的预览，以及我可以粘贴的 studio_patch。不要保存或发布。

用默认只读连接即可完成这次交接。回传和撤销步骤见[直接试画手头的草稿](#直接试画手头的草稿)。下文用星图工坊中已保存的 `fish_c` 演示。若使用剪贴板，将首次调用的 `id` 换成 `draft` 对象，保留每一个字段和 `document` 字符串原文。省略 `emitters` 和 `tick` 就会沿用复制时的选择。候选默认沿用上轮编辑的图层。没有选区的作品只有一条笔触时可以省略图层名。

### 看清缺口

```json
{"name":"selection_read","arguments":{"id":"fish_c","emitters":["tail_high"],"tick":254}}
```

```json
{"name":"viewport_capture","arguments":{"id":"fish_c","emitters":["tail_high"],"tick":254,"camera":0,"history_ticks":3}}
```

```json
{"name":"contour_analyze","arguments":{"id":"fish_c","emitters":["tail_high"],"tick":254}}
```

`selection_read` 返回机位、图层、节奏参数和预算。每次调用都指定作品或候选，服务不会移动 Studio 的播放头。`contour_analyze` 中的 `metrics.layers[].screen.frame` 记录当前刻的预计缺口。整段最坏处在 `worst_tick`、`camera`、`arc` 与 `longest_px`。有可见缺口时，`suggestions` 会给出可用于下一步的单刻弧段。先检查它是否属于作者有意留下的空白。

两种取图工具都以第一条所选笔触的参考机位投影所有选中层，默认机位索引 0。每格 640 × 360，机位参数来自 1280 × 720 的参考画幅。`history_ticks` 为额外回看的刻数，取 0 至 12，默认只画本刻。历史彩尘按寿命和轻微上浮估算，单刻最多取 16,384 个点，优先显示新发射点。返回值 `content` 中有 PNG 图片，`structuredContent.panels` 给出格子边界、机位、刻数和是否截断。图片是近景档的离线投影，游戏材质、地形遮挡、光影与实际余辉需在 Observer 核对。

### 试补一段，保留前面的工作

```json
{
  "name":"stroke_repair",
  "arguments":{
    "id":"fish_c",
    "emitters":["tail_high"],
    "selection":{"start":245,"end":259,"arc":[0.52,0.76]},
    "limits":{"peak":42,"total":4546},
    "variants":[
      {"name":"加密末段","action":"density","strength":0.7},
      {"name":"照顾急转","action":"retime"}
    ]
  }
}
```

此处的弧段仅作操作示范。实际可根据预计缺口缩小范围。`end` 为不包含的结束刻，弧段按笔触全长归一化。每个分支独立追加一条规则，并在所选图层启用轮廓模式和智能补笔。已有保护段、局部规则、机位与共享组保留。调配可能影响同层其他时刻或共享组，需检查出借处。逐刻发射、没有可见参考线或不支持屏幕调配的图层会报告原因。

- `auto`、`density`、`retime` 分别提高补笔、局部密度和快速运动的优先级。`thin` 降低此段优先级，`protect` 保护现有点。`essential` 标记优先保持可见的关键弧段，`blank` 保留飞白并排除该区域的缺口检测。强度在 0 至 1 之间，默认 1，0 会停用这条规则。
- 不填 `variants` 会分别尝试自动、加密和调时。继续修改时，在下一次请求中用上轮 `proposal` 替换 `id`。每次可试 1 至 6 个方案，一条分支累计最多涉及 16 层。
- 用 `cadence_compare` 可以进一步修改机位、前瞻等。它会合并 `settings.screen` 中指定的字段。显式传入 `cameras`、`rules` 等数组会整组替换。仅想添加局部规则时优先用 `stroke_repair`。

### 并排看候选

```json
{"name":"candidate_compare","arguments":{"proposals":["加密末段的 proposal","照顾急转的 proposal"]}}
```

```json
{"name":"candidate_render","arguments":{"proposal":"加密末段的 proposal","ticks":[250,251,254,258],"cameras":[0,1],"history_ticks":3}}
```

```json
{"name":"experiment_history","arguments":{"proposal":"加密末段的 proposal"}}
```

`candidate_compare` 要求候选出自同一原稿和预算文件，剪贴板候选还需来自同一次复制。命令、预计在场和压力变化都相对于列表第一项。`gap` 按有可见轮廓的图层和时刻取平均，`longest_px` 是其中最长的屏幕缺口。机位、活动时段、覆盖参数、关键区、留白或分析图层不一致时，`screen_comparable` 为假，不计算屏幕差值。看每项的 `blocked` 和 `warning`，避免把超限或回退方案误当成功。

`candidate_render` 最多返回八格，按刻数再按机位排列。每个分支用相同的刻数和机位各取一张。只有取得原稿时使用的参考机位相同，画面才便于直接比较。

`experiment_history` 按从新到旧返回最近 12 个候选及其父候选、预览记录、预算与回执摘要。传入 `proposal` 只看同一份原稿的分支。历史中的 `eligible_at_trial` 是试算时的状态。采纳前仍需检查最新原稿。

### 核对变更和实机记录

在同一个会话调用 `cadence_preview`，查看 `review_layers` 里的全部相关图层和 `metrics`，再让作者确认。剪贴板草稿请交回 Studio。对已保存的工程，只有已授权写入的连接能采纳。凡是涉及屏幕调配的候选，每个新分支都需单独预览。作者明确同意该分支后才可调用以下工具。

```json
{"name":"cadence_apply","arguments":{"proposal":"已预览并获作者确认的 proposal","revision":"原稿 revision","approve":true}}
```

可用下文的 `cadence_undo` 恢复上次写入。原稿随保存而变更，此时再核对该作品的实机记录应使用新的 `id` 与 `revision`。

已有 Observer 记录时，可将以下三份数据连同 `id` 或尚有效的 `proposal` 一起传给 `observer_review`。

| 参数 | 从哪里取 |
|---|---|
| `manifest` | 该次构建 ZIP 根目录中的 `mcfx-manifest.json` 对象 |
| `pack` | 本次 Observer 的 `plan.json` 中相应的 `packs` 条目 |
| `runs` | 同一作品、同一 ZIP 的 1 至 64 行播放记录，例如 `docs/playback-0750.json` 的 `runs` 中筛选出的原测和复测 |

工具按当前编译器、Minecraft 版本、图案 ID、输入摘要、部署策略、时长和近景负载核对单次非循环播放，再检查每行的包摘要和重复记录。可查看 `packet_differences`、`stalls`、`client_incidents` 与 `warnings`。远距剔除也会改变收包量。传入 `proposal` 后，该候选的历史会显示最近一次成功核对的摘要。在 `candidate_compare` 中，`observer_coverage` 为 `none` 或 `incomplete` 表示尚未提供回执或只有部分候选有回执，`same_row_keys` 与 `different_row_keys` 表示回执中的组名、测试名、机位和轮次组合是否相同。组合一致也要另外确认场地、机器与渲染条件。若 `observer.needs_attention` 为真，请先排查收包差异、停顿和长帧告警。服务全程使用传入的字段，不读取本地日志或 ZIP，不启动游戏。结果标记为 `supplied_receipts` 和 `archive_verified=false`。请保留原始档案，另行验证 ZIP 与实拍画面。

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

读取 `scene_get` 后，编辑 `cues` 和各片段 `link` 时同时更新 `start`。它必须等于事件的 `tick` 加相对 `offset`，关联片段不能再设独立的 `window`。片段 `quality_keys` 按单次片段内的 `tick` 严格递增，`quality: null` 恢复基础画质。用 `scene_plan` 校验草稿，再用 `scene_frame` 比较节点前后。`resonance` 的地阵和星翼分别在片段内 35 t 和 22 t 切换，对应同一全局时刻。实机采样在 Studio 或本机 CLI 显式启动，内置 MCP 不执行外部命令。

## 四十二个内置只读工具

| 默认工具 | 输入与返回 |
|---|---|
| `project_list` | 空对象。返回工程、命名空间、版本、Pattern、场景、飞行和战斗 ID 列表、写权限 |
| `schema_get` | `kind` 取 `pattern`、`gesture`、`look`、`scene`、`battle`、`flight`、`skill`、`style`、`behavior`、`accord`、`melee`、`trial` 或 `budget`。最后一个是单效果预算，场景预算在 `scene` 内 |
| `runtime_analyze` | 多人投递候选、同步实例预算和匹配的基线 |
| `appearance_read` | 读笔触外观、五机位投影和在场余量 |
| `appearance_compare` | 比较外观候选，逐刻查验采样锁和预算 |
| `appearance_preview` | 复核所选候选和草稿补丁 |
| `appearance_retest` | 用已预览的调色候选安排定向复测，返回机位、时刻和抽检计划 |
| `ride_read` | 找出共同位移，读取共享轨迹、成员、响应及指定刻的位置 |
| `ride_edit` | 在内存批量编辑轨迹、成员和响应，返回前后预算与触发结果 |
| `ride_preview` | 复核最终候选的响应、发射点和可选完整文档，采纳前必需 |
| `motion_read` | 读共享动作、参与笔触、空间取样和离枝时刻 |
| `motion_edit` | 在内存中批量试验动作，返回影响范围与预算 |
| `motion_preview` | 复核候选、逐层姿态和指定刻的发射点，草稿可返回 Studio 补丁 |
| `motion_library` | 列举工程中的动作或读取指定 ID 的资产和修订号 |
| `selection_read` | 查看草稿选中层、复制时刻、机位和可编辑参数 |
| `viewport_capture` | 获取指定刻的近景投影 PNG 和可见点数 |
| `contour_analyze` | 查看运动与屏幕缺口，建议需要复核的时间和弧段 |
| `contour_optimize` | 对原稿和检查点自动试算最多六种方案，返回离线排名及实机复核建议 |
| `stroke_repair` | 在选定时段与弧段追加一条规则，生成多组候选 |
| `candidate_compare` | 比较同源候选的预算和有相同测量条件的屏幕指标 |
| `candidate_render` | 多刻多机位投影，最多八格 |
| `experiment_history` | 查看当前进程保留的分支、指标和最近一次回执摘要 |
| `observer_plan` | 固定慢段、快段和关键刻，准备原稿及两份同预算候选 |
| `observer_review` | 核对外部提供的单次非循环播放记录，保留告警 |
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

在 `args` 末尾加入独立参数 `"--write"` 并重连，会增加十三个写入工具，合计五十五个内置工具。权限作用于配置指定的工程，建议首次用随附工程的副本练习。

- `ride_apply` 和 `ride_undo` 采纳或撤销已预览的轨迹与响应修改。
- `appearance_apply` 和 `appearance_undo` 采纳和撤销已预览的外观精修。
- `motion_apply` 和 `motion_undo` 采纳或撤销已预览的动作方案。`motion_store` 将完整动作写入工程库。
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
