# EffectDocument 与 EffectIR · Schema 草案

> 2026-12-10 的完整模型草案。2026-12-20 已实现 [17 种生成器、独立点集、环形阵列、图案发射器、粒子生命周期、六种空间力场、12 种图层关键帧轨道、图层分组、整体变换、动画片段库与 20 种粒子输出](../README.md)，其他类型仍在规划中。
> 0.11 的命令上限、质量与距离分档保存在独立的 [预算配置](../schema/budget-v1.schema.json) 中，与效果文件同名，后缀 `.budget.json`。参见[归墟案例](../examples/QUALITY.md)。效果文档的 Schema 1 保持原样。
> 结构检查草案：`schema/effect-v1.schema.json`（JSON Schema 2020-12）。
> 这里的 Schema 1 属于新格式 `mc-particle-effect`，与 Legacy Matrix 的 `frames + cells` 不是同一格式。

## 0.56 随动实例

骨架生成器的 `settings.plume.tracks[]` 可选 `instance`，使用 `mode = locked` 且不同时填写旧式 `motif`。省略时保持原有行为。详见[实例结构](../schema/effect-v1.schema.json)中的 `mountInstance` 与 `mountResponse`，以及[示例与时钟规则](../examples/FEATHER.md)。

- `pattern.source` 是可独立打开的完整图案快照。`pattern.linked` 为真时，工程按快照 ID 从 `content/mcfx` 解析最新内容。事件和挂点引用共用一层依赖校验。省略图案表示单点实例。
- `depart` 是作品时间轴上允许触发的第一刻。未指定时持续附着。首次满足驱动条件后以该刻为离开基准，年龄从零开始，生命由轨道 `life` 控制。源动画进度从轨道起点的 `phase` 开始，每刻累加 `rate` 与倍速联动值的乘积，在采样帧范围内循环。
- `bindings` 最多六条，每个输出至多绑定一次。输入在 `range` 两端截断，值为 0、`knee`、1 三处对应的 `values`，段内线性插值。脱离后固定使用离开时的运动样本。速度单位为格/刻，加速度为格/刻²，旋转速度和方向变化为度/刻，关节弯角为度，高度为格。
- [随动预设](../schema/mount-v1.schema.json)保存到 `content/mcfx-rigs/<id>.mount.json`。保留绑定姿势、造型、部位描述及整组轨道。载入使用目标骨架的动作，保留轨道绝对时刻。

## 0.50 外观与动态轮廓

旧工程省略以下字段时沿用旧行为。所有字段写在源文件，编译器仍输出原版 1.21.8 粒子指令。

- `emitters[].finish` 可选。`tint` 为三个 0 至 1 的乘色值，默认全 1，同时作用于渐变粉尘两端。`grain` 是彩尘颗粒倍率，默认 1。应用于本层输出和接力，二次发射由子图案独立处理。
- `emission.events.rules[].pattern.scale` 缩放局部几何。`pattern.look.grain` 和 `look.inks[].grain` 依次乘到原始颗粒，倍率均为 0.05 至 8，最终彩尘尺寸限制在 0.01 至 4。引用处的色层先混色，再应用实例继承和局部颜色乘数。共享的源图案保持原样。
- `layers` 每个 `source` 必须对应源图案中唯一的图层 ID。`role` 取 `auto/main/edge/spark/after/impact`。`auto` 沿用原角色，未指定角色的点可由主体配色控制。`weight` 取 0 至 1，默认 0.5，达到 0.9 即锁定。`inks` 中每种非自动角色可定义一次。`mix` 为 0 至 1。切换源图案时 Studio 清除已失效的分配，导入悬空引用将报告错误。
- `smart` 默认关闭，启用时需要 `motion`。每帧先保护未分配源层的轴向极值。按批次、实例、图层、源点编号追踪上一次真实发射。首末帧、重点、方向突变、明显颜色或颗粒变化优先补绘。`travel` 默认 0.32 格，范围 0.005 至 16。`max_gap` 默认 3 刻，范围 1 至 20，另按上次颗粒大小缩短。多层同名图案的调色板进入编译缓存键。
- 先完成整段预算、实例选择和回调，再从已批准的序列减少冗余点。`Batch.saved` 计入减少量，`total_at` 和负载使用剩余发射量。空出的装饰点保留为空，后续事件的分配顺序保持不变。客户端仍自行决定每个粒子的实际寿命。

```json
{
  "grain": 0.72, "smart": true, "travel": 0.42, "max_gap": 3,
  "layers": [{"source":"mark_0","role":"spark","weight":1}],
  "inks": [{"role":"spark","color":[1,0.99,0.8],"mix":1,"grain":1.18}]
}
```

示例为 `pattern.look` 的值。完整作品见[锦游](../examples/jin.mcfx.json)。

## 0.49 动态附着与实例编排

给 `emitters[].emission.events.rules[].pattern` 加可选的 `motion` 对象。缺省保留 0.48 的播放、调配与结束事件。空对象让一个副本跟随位置。完整示例见[游鳞](../examples/shoal.mcfx.json)，下面的片段可放入已有子图案。

```json
{
  "motion": {
    "attach": "heading", "release": 6, "coast": 0.5,
    "layout": "arc", "copies": 3, "spacing": 1.8,
    "order": "outward", "stagger": 1, "phase_step": 0.28, "repeat": true,
    "maps": [{"input":"age", "target":"scale", "curve":[0.65,1,0.8]}],
    "edits": [{"id":1, "priority":true, "duration":11}]
  }
}
```

| 字段 | 语义 |
|---|---|
| `attach` | `world` 固定在触发位置，`velocity` 按触发速度乘规则的 `inherit` 匀速，`position` 跟随位置，`heading` 让局部 Y 轴沿即时速度转向，`center` 随全部输入的质心移动并保留各组初始间距。 |
| `release`、`coast` | 每个实例的局部跟随刻数 0–80，0 表示跟到源消失。跟随类模式到期或原轨迹中断后，沿最后一步乘 −4 至 4 的惯性继续，默认 1。接力补位使用实际付费位置。 |
| `copies`、`layout`、`spacing` | 每组 1–128 个，默认 1。直线 `line`、环 `ring`、弧 `arc`、螺旋 `helix`。间距或半径系数 0–1000 格，默认 1。`local_layout` 为真时阵列随局部轴旋转。 |
| `order`、`stagger` | 正序 `forward`、倒序 `reverse`、从中间向外 `outward`、齐发 `together`。相邻次序差 0–80 刻，从规则开始刻算，单批含尾部最多 320 刻。 |
| `rate`、`repeat`、`phase`、`phase_step` | 倍速 0.01–32，默认 1。非循环播放到末帧后保持，循环按相位取模。初相位与逐编号相位差均为 −32 至 32，以一轮为单位。源区间最多缓存 80 个等距源刻，选帧与质量无关。 |
| `color`、`seed` | RGB 逐通道乘色，0–1，默认白色。无符号 32 位种子参与 `pattern.jitter`，相同输入与编号的扰动可重现。 |
| `maps` | 最多四条，目标唯一。输入为年龄比例 `age`、编号比例 `index` 或速度 `speed`（1 格/刻及以上取 1）。`curve` 三值 0–8，对应输入 0、0.5、1，分段线性。`scale`、`spread`、`rate` 乘以曲线值，`tint` 直接取曲线并限至 1。 |
| `edits` | 每条规则最多 512 个不同的 `id`，从零起，按“分组序号 × copies + 组内序号”分配。跨批重复使用。偏移 `offset` 与角度 `rotation` 相加，`scale`、`color` 与 `rate` 相乘，`phase` 相加。`delay` 另加 0–240 刻，`duration` 覆盖时长 1–80 刻。`hidden` 跳过，`priority` 优先。 |
| `keep_shape`、`min_gap` | 全寿命完整、减量、轮廓依次试算。优先完整时只接纳完整轮廓。最小间距为 0 时关闭，可设 0.001–1000 格，同批同时存活的中心任一刻过近即淘汰低优先者。 |

每批最多 16,384 个候选，轨迹试算累计最多一百万步。限额不足时保留优先编号，再稳定抽稀。逐刻使用 `Batch.total_at(t)` 查看整批开销。`child_end` 从每个获准实例的实际末刻、末端位置与速度接续，可重新合并。源快照、工程关联、禁止嵌套和采样限额沿用下节约束。播放完全烘焙，不为副本召唤实体。

## 0.48 子图案与事件实例化

在单条 `emitters[].emission.events.rules[]` 上添加可选的 `pattern`。存在时由子图案提供每一刻的位置、颜色和大小，父规则继续决定触发、延迟、寿命、速度继承和单闪。移除此字段即可使用 0.47 的二次发射器。可直接打开[星漪](../examples/starlet.mcfx.json)检查完整结构。

| 字段 | 取值与含义 |
|---|---|
| `source` | 必填。内嵌完整的同版本 Effect，ID 与主作品不同。取样范围内仅支持每点一粒的 `minecraft:dust`。 |
| `linked` | 默认 false。为 true 时，在工程内按 `source.id` 从 `content/mcfx` 重新读取并解析共享行为。独立文件使用随附快照。 |
| `from`、`to` | 默认均为 0。闭区间，不能超过源时长。按规则的 `ticks`（1–80）等间隔取最近源刻，播放一刻时取起点。 |
| `gather` | `each` 逐点，`batch` 只取首点，`center` 同批均值，`nearby` 就近分组，`count` 每满一组。默认逐点。 |
| `distance`、`every` | 合并半径 0.01–10000 格，默认 1。每组 1–16384 点，默认 2。 |
| `offset`、`rotation`、`scale` | 作品空间偏移，按 X、Y、Z 顺序旋转的角度，统一空间缩放 0.001–1000。默认零偏移、零旋转、原大。 |
| `tint`、`jitter` | 0–1，默认 0。前者把源色混向父色，后者按稳定种子调整每份实例的尺度和 Y 轴旋转。 |

联合触发以同一规则、同一触发刻和实际开始刻分批。邻近按稳定输入顺序，以每组首点为半径中心，避免相邻点串起整条长链。计数组只接受完整组，余数不跨批累计。均值组取平均位置、速度、颜色和大小，沿用首点的编号及种子。规则的 `align` 让局部 Y 轴对齐父速度，`inherit` 让中心随时间平移。实际图案结束后，`child_end` 每个实例只从末刻中心接续一次。触发和实例在编译期展开，导出后不为每个图案生成实体。

同一作品按源内容、源区间和播放刻数缓存至多 64 份模板。每份源文档最多 4,000,000 字节，每个采样帧至多 4096 点，模板合计至多 500,000 点。保留空帧，但整个区间不能全空。事件计划仍受 100,000 个触发点和 500,000 个子采样点的保护。禁用规则也检查图案依赖。禁止自引用、嵌套与循环，工程内缺失引用时报错。写回共享源前校验直接引用它的作品。

按每帧实际点数和本批实例数预留整个播放段，先尝试完整图案，再尝试半量和约四分之一的轮廓。两档保留标记点。轮廓档对至少八点的帧额外优先选取两个最大跨度方向上的投影外缘，因此保留点数可高于名义比例。开启 `flash` 时，前三档都不满足再尝试单闪，否则整批跳过。选择结果、首次短缺时刻和实际借用量可在事件页检查。

## 0.47 粒子事件与二次发射

在 `emitters[].emission` 下添加可选的 `events`。原有文档无需迁移。仅轨迹与混合模式能计算触发点。混合模式每条轨迹只触发一次相应规则，原版飞散部分不另触发。下面这一组在寿命过半时扩散一圈，末端再亮一刻。没有可调配的装饰层，显式允许每刻最多新增 16 点。

```json
{
  "events": {
    "extra": 16, "limit": 16, "max_events": 96, "max_depth": 2,
    "rules": [
      {"on": "progress", "progress": 0.5, "style": "ring", "count": 4, "ticks": 5,
       "delay": 1, "inherit": 0.2, "end_color": [1, 0.46, 0.16]},
      {"on": "child_end", "parent": 0, "style": "flash", "delay": 1}
    ]
  }
}
```

### 事件来源

| `on` | 触发点 |
|---|---|
| `birth` | 当前轨迹的出生位置。默认值。 |
| `progress` | `progress` 取 0 至 1，默认 0.5。乘以寿命减一，再取最近的离散年龄。 |
| `arrival` | 到达编队位置，或确实走到首条有效引导路径的终点。 |
| `stay_end` | 第 `key` 个造型帧的驻留末刻。 |
| `exit` | 从驻留末刻到实际离场终点的时间比例 `progress`。适配过的短段使用缩短后的时长。 |
| `death` | 原轨迹的自然末刻。片尾截断不会伪造死亡。需要跟随接力时选 `exit`。 |
| `enter` | 与球心 `center`、半径 `radius` 指定的球首次接触。在相邻采样点间求交，以后一刻记时，位置取交点。出生在球内时记出生刻。 |
| `child_end` | `parent` 指向同层前面的规则，按实际输出的每条子轨迹的最后一个采样点触发。禁止自引用和前向引用。 |

文件中的规则、造型帧和位置编号从 0 开始，界面从 1 开始。`slots` 为空时取全部，非空时选位置编号。到达和驻留使用编队位置，其他原轨迹使用该出生刻内的序号，后继使用原位置编号。`protected` 仅筛选驻留和离场的保护点。驻留和离场只取实际存在的点。交界处沿用到达姿态的颜色和尺寸，用出发时的编号筛选。同刻不同到达批次分别统计。

### 外观与运动

- 默认 `delay=1`，`cooldown=0`，单位为刻。冷却按整条规则计算，成功发射后才占用。`chance` 默认 1，沿用源轨迹的随机种子并区分规则和分支。延迟期间保存触发点的位置、速度和外观。
- `style` 支持 `cone`、`ring`、`rain`、`flash`。默认每点 3 条轨迹，连发 5 刻，`count` 为 1–64，`ticks` 为 1–80。运动段首刻已经走了一步。单闪在触发点原地只输出 1 点 1 刻。
- `axis` 为非零向量，默认朝上。`align` 用父速度定向，静止时回退到轴向。`speed` 是格数每刻，`spread` 为偏离轴向的角度，环形固定为 90°。`inherit` 叠加父速度，`gravity` 为向下加速度，`drag` 为每刻施加重力后扣除的速度比例。落雨使用确定性的方向和速度差异。
- 子轨迹输出单点 `minecraft:dust`。省略起始 `color`、`size` 时继承触发点，省略 `end_color`、`end_size` 时保持不变。颜色与尺寸按发射年龄线性插值。发到客户端的粒子自行衰减。

### 预算和调试

`enabled` 在事件组和规则上都默认开启。最多 16 条规则。先完成造型和驻留接力，再按触发刻、层、规则和到达批次排序。装饰层 `donor` 须可调配且每个位置只发一粒彩尘。扣除已借用点数，遵守共用该来源的各事件组最高 `reserve` 以及同刻驻留的保留量。每层每刻最多显式新增 `extra` 点，默认 0。默认 `limit=128` 限制该层所有二次发射每刻合计。层内 `max_events` 默认 1024，按实际触发起点累计。首轮深度为 1，`max_depth` 默认 2，最多 4。每件作品最多十万个候选点、五十万次子轨迹采样，越界时拒绝本次修改。

发射前检查整个寿命区间，按最紧的一刻对同批所有起点等量减少分支。无法保留一条完整轨迹时，启用 `flash` 会尝试每点原地亮一刻，仍无额度则跳过。首刻就超出片尾、达到连锁上限或被冷却拦截的事件不会触发后续。所有检查都在编译阶段完成。质量抽稀、距离档位和游戏粒子设置仍会影响显示。

`Effect::particle_events` 提供触发批次、每批起点、首次短缺时刻、实际分支数和调配结果。`Effect::child_samples` 按层和作品刻返回实际子轨迹。按作品空间计算，帧内扣除路径位移，避免播放时重复变换。详见[星雨制作手册](../examples/RAIN.md)和[逐刻回归](../tests/secondary.rs)。

## 0.46 跨关键帧接力与离场

在 `formation.track.keys[].stay` 里增加可选对象 `exit`。旧作品省略该对象，保留原有驻留淡出和自然轨迹。下面是自由离场的一种写法，所有数值以格、刻、角度为单位。

```json
{
  "ticks": 5, "mode": "outline", "points": 6, "donor": "points_1", "reserve": 24, "limit": 6,
  "exit": {
    "mode": "gravity", "ticks": 11, "order": "petal", "stagger": 0.27,
    "travel": 2.06, "spin": -32, "drift": [0.41,0,-0.2], "bend": [-0.17,0.26,0.28],
    "middle_color": [1,0.71,0.21], "end_size": 0.31, "fade": 4,
    "marks": [{"index":0,"delay":0.4,"delta":[0.4,0,0]}]
  }
}
```

| 离场字段 | 含义 |
|---|---|
| `ticks`、`fit` | 末帧自由离场长 1–80 刻，默认 8。默认允许按片尾或首个接力缺口缩短。首刻就缺点时保留原请求，显示缺口。指定后续帧时严格跟随其时刻。 |
| `mode` | `target` 接续、`fade` 消散、`radial` 扩散、`gravity` 坠落、`tangent` 切线、`spiral` 回旋、`wind` 乘风、`path` 弯曲路径。默认接续。界面预设会同步填写运动量，消散预设也设置淡出。 |
| `travel`、`inherit`、`spin` | 幅度 ±100，默认 1。继承末刻位移的倍率 ±4，额外旋转 ±1440°，均默认 0。 |
| `drift`、`bend` | 三轴沿途或末端偏移、弧顶弯曲量。分量 ±100，默认零。接续到目标时附加运动在每个关键帧归零。 |
| `order`、`stagger` | 按位置 `slot`、花瓣 `petal`、稳定随机 `random` 错开。最大延迟占比 0–0.95，默认逐点且延迟 0。 |
| `marks` | 最多 16384 项。按本帧造型位置编号 `index` 唯一，范围 0–16383。`delay` 直接给出延迟比例，`delta` 为叠加到公共偏移的三轴向量，范围同上。 |
| `end_points`、`steps` | 末段保护 0–16384 点，省略则保持原数。2–32 级，默认 3。各级取驻留优先顺序的前若干项，仍在原寿命内的发射保留。 |
| `middle_color`、`end_color`、`middle_size`、`end_size`、`fade` | RGB 分量 0–1，尺寸 0.01–4，淡出 0–80 刻。沿用驻留末刻的颜色、尺寸和扫光，省略中间值时直达末值。接到下一个驻留时继承它的入场外观，忽略离场末值与淡出。 |

相对时钟从驻留末刻的下一刻开始，一直走到下一处驻留或最后一帧。普通中间帧沿用已有位置对应与插值，后一段驻留独占交界刻。运行时按原出生刻和序号保持身份，活跃样本替换位置和外观，缺席的保护点共享同刻装饰层。自由离场缩短时按时长比例收短位移，最多再分配一次。末端后仍排定的原轨迹停在终点，启用淡出时缩至最小。驻留和离场共用 50 万个位置采样上限。

`departure_report` 统计每批逐刻的发射、缺口、借用、新增、完整覆盖末刻、超出作品的刻数以及缩短原因。交界点可供前段统计可达性，实际成本按最终帧计一次。统计在发布抽稀前进行，和游戏端由余辉叠加产生的同屏数分开看。示例见 [星落、余芒与风种](../examples/METEOR.md)。

## 0.45 造型驻留与粒子接力

造型帧可以带可选的 `stay`。省略时保持原行为。下面是一帧灯河示例，所在作品需要一个启用的单点彩尘层 `points_1`，上一帧结束必须早于 +10。

```json
{
  "at": 10,
  "pose": {"shape": "petal", "petals": 6, "radius": 2.34, "phase": 90, "tilt": 6},
  "mapping": "lifetime",
  "stay": {
    "ticks": 9, "fade": 2, "mode": "outline", "points": 18,
    "donor": "points_1", "reserve": 32, "limit": 18, "extra": 0,
    "weights": [[0, 100], [3, 0]],
    "spin": 10, "spread": 1, "breath": 0.055, "bob": 0.055,
    "color": [1, 0.52, 0.095], "end_color": [1, 0.89, 0.42],
    "size": 0.5, "end_size": 0.46, "light": 0.54, "cycles": 1
  }
}
```

| 字段 | 含义 |
| --- | --- |
| `ticks`, `fade` | 入场之后再驻留 1–80 刻，默认 6。入场与末刻都计入。结束不晚于 +80，必须早于下一帧。末尾缩小 0–ticks 刻，默认 0。作品之外的部分提示截断。 |
| `mode` | `natural` 默认只改变存活轨迹。 `outline` 保护部分位置。 `full` 保护全部已抵达且未排除的位置。 `flow` 让轮廓沿曲线移动，开口线往返，球面与图层绕轴旋转。 |
| `points`, `weights` | 每组默认优先 12 点。权重表用不重复的零基位置编号 0–16383，与百分数 0–100 配对。0 排除接力，未填取 50，同权重按花尖、开口端点或均匀分区排序，再看剩余寿命。入场未抵达的粒子不会凭空出现。 |
| `donor`, `reserve` | 可选的同作品装饰层 ID。仅允许启用、无自身发射流、非轨迹的单点彩尘层。同刻共享时取最高保留数，默认 0。优先等量置换，不能预借未来帧。 |
| `limit`, `extra` | 同层同一造型帧所有批次每刻合计最多接力 64 点，可调 0–16384。其中允许的新发射默认 0，需显式开启。余额不足时按优先级分配，报告未补位置。 |
| `spin`, `breath`, `bob`, `spread` | 全段总转角 ±1440°，半径起伏 0–0.95，垂直起伏 ±100 格，花瓣两侧展开 0–1。均默认 0。 |
| `color`, `end_color`, `size`, `end_size` | 可选起止 RGB 各通道 0–1，尺寸 0.01–4。起止色平滑变化，尺寸线性。两端都留空时原粒子保留自身曲线，接力点以图层当刻输出为基础。 |
| `light`, `cycles` | 沿位置编号扫光 0–1。流动、浮动、呼吸与扫光共用周期数，默认 1，可设 -16 至 16。 |

驻留坐标固定在引导终点的造型空间。下次过渡从驻留结束的姿态开始。接力按刻烘焙在原位置编号上，不重启路径、物理、事件或发射时钟。每个效果最多 50 万个驻留位置采样，按成员数乘包含两端的刻数累计。启用质量抽稀时优先留下已保护的点，最终仍受硬上限与观察距离约束。驻留诊断在发布抽稀之前计算。请用逐层负载和实机对照检查实际输出。

## 0.44 连续编队与造型关键帧

[从空白重做](../examples/ASTER.md) · [分配与运动](../src/effect/emission/formation/sequence.rs) · [回归测试](../tests/sequence.rs)

在跟随路径行为的 `formation` 中可添加 `track`。Schema 1 不变，省略该字段时仍执行原编队。下面的片段可以放进 `formation`，先用 4 刻展开圆环，再用 6 刻变成花瓣，保持 2 刻，最后向外散开。

```json
{
  "shape":"ring","radius":1.65,"expand":4,
  "track":{
    "start":4,
    "keys":[
      {"at":10,"pose":{"shape":"petal","radius":2.14,"phase":90},"mapping":"lifetime"},
      {"at":12,"pose":{"shape":"petal","radius":2.14,"phase":90}},
      {"at":20,"pose":{"shape":"sphere","radius":3.24},"offset":[0,0.42,0],
       "mapping":"shortest","motion":"random","stagger":0.38,"ease":"in"}
    ]
  }
}
```

| 参数 | 约定 |
|---|---|
| `start`、`keys[].at` | 每颗粒子相对自身到达时刻的整数刻。起点 −80 至 +79，随后 1 至 24 帧严格递增，末帧至多 +80。到达前可使用负刻。 |
| `pose` | 取编队的几何字段，默认圆环。支持 0.43 八种轮廓和姿态。不能嵌套轨道。位置数、分组、初始分配和到达动作由外层编队确定。图层在关键帧的作品时刻取样，超出时间线时取最近边界。 |
| `offset` | 相对引导中心的 XYZ 平移，默认零，各分量绝对值不超过 1000 格。 |
| `mapping` | 默认 `order` 保持原序。`contour` 尝试闭合轮廓循环平移，最多取 48 个成员估算。`shortest` 以矩形匈牙利算法最小化总直线距离，组内上限 96 位。`lifetime` 优先将余寿长者放在花尖、端点或分散的扇区。`manual` 读取 `pins`。 |
| `pins` | 最多 512 对上帧与本帧位置，编号均为 0 至 16383，界面显示时加一。例 `[[0,3],[3,4]]`。源和目标分别唯一，余位交换补全。超出当前组大小的整对跳过。 |
| `motion` | 默认 `line`。弧线 `curve` 按 Y 轴抬高，`spiral` 绕局部 Z 轴旋转，`outline` 沿目标轮廓移动。`amount` 默认 1，范围 ±32。球面、图层的沿轮廓过渡使用回旋。 |
| 错峰 | `radial`、`wave`、`random` 分别按目标半径、目标编号、稳定的编号随机值推迟起动。`stagger` 取 0 到 0.95，默认 0.45，为最大延迟占段长的比例。 |
| `ease` | `linear`、`smooth`、`in`、`out`，默认平滑。先统计延迟，再在剩余区间应用缓动，终点强制等于目标偏移。 |

**求值顺序**　先烘焙引导与基准编队，到起点时接管偏移。按出生刻及批内编号固定成员，逐帧计算对应，编队成员离开时不再重新编号。引导开始前的造型标记为过早，首个有效过渡从真实起点衔接。抵达后保留引导原本的误差和漂移，末帧后保持最后一个造型偏移。达到寿命或工程结束便停止，不补发粒子。单件作品限制为 100 万条对应记录和 1 亿匹配计算估值。原生粒子脱离后仍由客户端模拟。

**诊断**　`formation_stage(id, due, key, spacing)` 返回选定引导层、到达批次、造型帧的可达性与本段最大单刻位移。推荐时刻先最大化本批可达人次，再选离当前最近的值，保持邻帧次序。近交用每刻两点的相对位移求开区间内部的最近距离，低于间距即计一对。端点或静态堆叠使用 `formation_density`。诊断不改变输出，近交及对应线最多取 128 条，密度取 512 点。

## 0.43 粒子编队与到达造型

[创作参数与实机验收](../examples/CROWN.md) · [轨迹与分配](../src/effect/emission/formation.rs) · [轮廓、时钟和密度测试](../tests/formation.rs)

在 `guide` 行为里加入可选的 `formation` 对象。每个发射器只能有一条已启用的编队引导。省略时沿用之前的计算。适用于轨迹和混合模式的烘焙部分。原生粒子的后续移动由游戏决定。以下是共用中心的引导片段。

```json
{
  "kind":"guide", "shared":true, "target":[1.32,5.12,0],
  "start":0,"end":100,"percent":true,"strength":1,
  "tempo":{"arrival":60,"period":20,"lead":41},
  "formation":{"shape":"ring","order":"spread","radius":1.65,"phase":12,
               "tilt":56,"roll":24,"expand":4,"spin_start":2,
               "spin":3,"hold":8,"collapse":8}
}
```

| 参数 | 规则 |
|---|---|
| `shape` | `point`、`ring`（默认）、`arc`、`helix`、`sphere`、`petal`、`path` 或 `layer`。开曲线包括两个端点，满圆不重复端点。球面使用斐波那契点列，折线按弧长取样。 |
| `radius`、`phase`、`tilt`、`yaw`、`roll` | 半径默认 1，局部 XY 面内起角和三轴旋转默认 0 度。圆弧 `span` 为 1 至 360 度。花瓣 `petals` 为 2 至 32。螺旋 `height` 为单位造型的轴向高度，`turns` 为 0.1 至 32 圈。 |
| `points`、`layer` | 折线使用 2 至 128 个局部坐标点，相邻点不可重合。图层模式指定启用的几何图层 ID，取完整采样点、变形、父组和副本姿态，忽略显隐揭示和发射流。中心用于缩放旋转，`radius` 在此用作倍率。 |
| `order`、`reverse` | `spread` 用与位置数互质的步长跳排，`birth` 按脱离顺序，`color` 按出生色排序，`nearest` 依次取离引导起点最近的空位，同距取小编号，每组最多 512 位。另可反转取样方向。 |
| `slots` | 0 按同一发射器的到达刻分组，1 至 16384 按有效脱离顺序每 N 颗开新组。不同组可能同时占用同一位置。以发射器 ID、脱离刻和批内序号记录每条轨迹的分配结果，跳帧和中途退场不会触发重排。修改发射顺序、时钟或分配参数会重新规划。 |
| `direct`、`approach`、`delay`、`expand` | 默认先抵达中心，等待 0 刻，用 4 刻平滑展开。直接成形模式在最后最多 12 刻转向目标，可调为 1 至 80 刻，受引导有效长度限制。直接成形在预定到达刻保留原有引导偏差。 |
| `spin_start`、`spin`、`hold`、`collapse`、`scatter` | 相对抵达刻延迟起转，旋转速度单位度每刻。成形后默认保持 8 刻。收尾时长为 0 时保持，否则平滑变到收尾半径（默认 0）。`lift` 沿 Y 轴每刻升降，`bob` 控制周期 24 刻的起伏幅度。 |

引擎在原轨迹上叠加位移，不追加发射或延长寿命。成形后仍会受到原行为、力场和引导残差影响。迟到、提前截断的轨迹不参与分配。轮廓线给出基准造型，实际位置取当前轨迹。到达分布、可用尾段和逐刻最大位移来自已编译数据。当前密度统计只含进入靠拢或展开阶段的成员，最近邻分析上限 512，合看各层时总数仍计全体。每层按完整位置数估计环或弧的最小半径，跨层相交、旋转、投影和客户端余辉需另行检查。

## 0.42 路程、时钟与局部覆盖

[作品与面板](../examples/TEMPO.md) · [行程计算](../src/effect/emission/tempo.rs) · [到达分析](../src/effect/emission/rhythm.rs)

仅 `guide` 行为可带 `tempo`。省略时保留原求值。空对象按三维弧长和可用行为窗口匀速行进。每颗粒子进入引导时，逐段按二次曲线中点偏差选择 4 至 128 个小段，累计长度，再二分反查位置。曲线起点取该粒子当时的真实位置。零长段不参与除法。弧长是数值近似，弯道上相邻采样点之间的直线距离可以短于弧长。

| 时钟字段 | 含义 |
|---|---|
| `duration` | 1 至 72000，指定行程需要多少次位移。|
| `speed` | 0.0001 至 1000000 格每刻，末步走完剩余距离。不可同时指定 `progress`。|
| `arrival` | 0 至 72000，作品中的绝对到达刻。与定时、定速互斥。|
| `period`、`lead` | 以首拍为基准的周期和最短行程。周期为零时只到一次。周期大于零时，取不早于起步刻加最短行程的首个拍点，至少留一步。|
| `closing` | 周期模式的可选末拍，不得早于首拍。最后几批允许提前进入引导，最早从脱离刻起步。仍不足时压缩行程，早于末拍脱离才有机会到达。|
| `progress` | 起止固定为 (0,0)、(100,1) 的递增或持平关键帧，时间为整数百分比，禁用阶跃。速度柱编辑分段路程，按剩余距离归一。仅保存一条进度曲线。|
| `spread` | 按行程时间取样的束宽倍率常量或曲线，范围 0 至 4。行为自身的 `curve` 继续控制跟随力度。|

```json
{"kind":"guide","start":0,"end":100,"percent":true,"strength":1.0,
 "uid":"arc_l","shared":true,"control":[0,3,2],"target":[1,5,0],
 "tempo":{"arrival":60,"period":20,"lead":41,
          "progress":{"keyframes":[{"tick":0,"value":0},{"tick":50,"value":0.35},{"tick":100,"value":1}]}}}
```

到拍后引导目标保持在终点直到窗口结束。已经错过的单次拍点不会触发瞬移。时长超过可用窗口时按原计划前进并报告截断。分析比较同一粒子在缓存中的实际轨迹和中心线，终点偏差大于 0.001 格记为偏离。其他行为可以影响结果。工程中的新行为有可选的行标识 `uid`，同组内唯一。共享重排按标识保留局部参数，定时选项作为一个整体覆盖，进度和束宽各自覆盖。共享端删除有局部修改的行会中止更新。对缺少标识的旧资产，仅在能明确对应时自动合并。增删或重排本地组合会保留当前组合。

## 0.41 运动路径、曲线与行为引用

[制作引星与归萤](../examples/RIVER.md) · [行为资产结构](../schema/behavior-v1.schema.json) · [运动求值](../src/effect/emission/behavior.rs) · [粒子调试](../src/effect/emission/inspection.rs)

行为按 `emission.behaviors` 顺序作用。主时间轴决定何时发射，曲面附着结束后轨迹年龄为 0。每组最多 32 项。0.40 旧文档保持固定刻和原始求值方式。以下字段在 Schema 1 上扩展。

| 参数 | 约定 |
|---|---|
| `percent` | 缺省为 false，`start`、`end` 为 0 至 79 的整刻。true 时取 0 至 100 的整数，按每颗粒子实际寿命减一换算并四舍五入。未来被作品末尾裁掉的部分不提前播放。 |
| `curve` | 可选标量常量或关键帧，局部时间 0 至 100，值 0 至 1，缓动作用于出段。运动以曲线乘强度。变色、缩放和淡出用曲线决定混合进度，无曲线时线性变化，结束后保留末值。 |
| `variation` | 0 至 1，按发射种子、脱离时刻、序号和行为行稳定衰减。回放及倒拖不会重新抽签。 |
| `kind = guide` | 二次曲线从行为起点出发，经 `control`、至多 16 个 `via` 中间手柄和 `target`。相邻段以控制边的中点接合。各段均分进度，弧长速度可随形状变化。 |
| `shared` | false 时各点是相对于行为起点的偏移。true 时控制点和终点位于作品实例空间，只有起点随粒子变化。 |
| `width` | 路径中段的散开半径。首尾收至零。按比例运行时，最后一次位移在最后一个可见采样之前完成。以 100% 强度结束的跟随可命中终点。随机衰减、后续行为或提前截断均可改变落点。 |
| `kind = orbit` | 按发射轴绕实例内的 `target` 环行，`strength` 以度每刻计。环行引起的位移独立于下一刻的速度修正。 |

工程目录 `content/mcfx-behaviors/<id>.behavior.json` 保存 `format = mcfx-behavior-v1`、`id`、`label` 与非空 `behaviors`。引用处 `emission.behavior_link` 保存 `id` 和上次载入的 `base`，当前可播放动作仍存入 `behaviors`。独立打开使用快照。工程解析按行及字段保留局部差异，曲线和控制点数组按整个字段覆盖。改变本地行数或行为类型顺序会保留本地组合。如果共享端改变类型顺序而本地还有参数覆盖，先解除关联或还原再更新。0.41 不包含行标识，升级后的处理见上节。

工程读取、场景引用、MCP 及编译缓存使用展开后的内容。保存时另外检查原文件版本。缺少共享资产会使工程构建失败。调试器以「发射器 ID、脱离刻、批内序号」标识轨迹，与编译器共享动态轨迹缓存。原版自由飞行没有逐刻轨迹，混合输出中只跟踪烘焙轨迹。

## 0.40 多重发射与粒子行为

[从空白制作流萤](../examples/FIREFLY.md) · [行为求值](../src/effect/emission/behavior.rs) · [材料空间笔迹](../src/effect/emission/brush.rs)

沿用 Schema 1。旧版曲面内的 `emission` 仍然有效。每个额外的发射器是独立的 `emitters[]` 行，带唯一 ID、名称、开关、时段、粒子输出和 `emission`。来源使用下面的引用。

```json
{"type":"generator","kind":"surface_stream","settings":{"parent":"surface_1"}}
```

`parent` 必须指向同作品内真实的曲面。关联行必须有 `emission.surface`，`draw_source` 固定为 false，不能挂自己的曲面副本。隐藏父面会隐藏关联发射。单组的发射率作用于该面与全部关联副本，跨面纹路共用同一份发射率。按源面与副本各自的形变、可见时间和色层求值，定义顺序不影响绑定。曲面原有的内联发射仍逐副本计算。

| 新增字段 | 用途 |
|---|---|
| `emission.surface.own_color` | 默认关。开启后使用该发射器出生刻的输出颜色。独立轨迹使用这一行的粒子类型，大小和颜色受原版粒子能力限制。 |
| `priority`、`quota` | 同属 `surface`。优先级 0–3 降序分配，同级每刻轮换。配额 0–16384 为单组每刻上限，0 不限。主体和已分配的附着、完整轨迹优先，混合模式额外预留一次原版释放。作品末刻截断。 |
| `solo` | 启用的曲面发射器有独奏标记时，只计算被标记的曲面发射。普通图案和非曲面发射仍按原计划。 |
| `continuous` | 默认关，0.40 新建的独立组默认开。光带相位速度和宽度决定相邻两刻间的细分数，最多 64 段。控制网位移按 0.18 格细分，最多 8 段，取两者较大值。两条光带在同一子步判定汇合。每个位置每刻至多贡献一次触发权重，子步不会增加配额。极短闪烁仍可能漏采。 |
| `marks` | 逐段记录实际面片 `patch`、局部坐标序列 `path`、半径 `radius`、强度 `strength` 和笔刷 `mode`。最多 128 段，每段 1–256 点，合计最多 4096 点。关联副本共享主面的笔迹。 |
| `emission.behaviors` | 最多 32 项。每项有 `kind`、`start`、`end`，可选 `enabled`、`strength`、`target`、`control` 和 `color`。年龄为 0–79 的整数，起止均包含。 |

笔刷包括 `region` 画允许区、`thin` 减量、`recover` 恢复、`gradient` 从稀到密、`direction` 沿最近笔段的曲面切向喷射、`speed` 调初速。强度 0–1，速度笔 0–3 倍。半径 0.001–2。连续模式按笔宽、遮罩和光带宽度将候选增加到每段最多 4096 个常规位置，极细区域和画笔另保留落笔坐标。总计算保护计入每刻子步。相邻跨面区间采用左闭右开。速度继承只取同一材料位置的位移，光带移动不会被当作表面速度。

行为按数组顺序执行，年龄零为脱离时刻。运动操作依次修改到下一刻的位移，寿命曲线和力场仍提供基础运动。`glide` 恢复初速度，`accelerate` 沿速度加减速，`gravity` 沿负 Y 轴施加加速度，`drag` 按比例减速，`spin` 旋转速度，`spiral` 让半径与速度共同绕发射轴旋转，角度单位为度/刻。`float` 是确定性周期扰动。`attract` 的目标为作品空间坐标，`guide` 使用相对行为开始位置的控制点与终点，按二次贝塞尔路径插值。`wait` 在窗口内保持位置。`color`、`size` 与 `fade` 在窗口内过渡，之后保持终值。原版释放不参与烘焙行为，混合模式只有轨迹部分受影响。

## 0.39 曲面局部发射与脱离

[三件作品](../examples/GILT.md) · [发射规划](../src/effect/emission/release.rs) · [行为测试](../tests/release.rs)

Schema 1 在既有 `emitters[].emission` 下增加可选的 `surface`。此处描述 0.39 内联方式。每个源层保留一份内联发射器，关联副本复用源层设置。逐刻发射率对整条纹路或一张源面生效，乘以该层的显现与密度。省略此对象时仍按原先的图案采样点发射。

| 字段 | 约束和含义 |
|---|---|
| `source` | 缺省 `face`。可选 `base`、`tip`、`left`、`right`、`paint`、`route`。 |
| `slot`、`route` | `paint` 取本面从 0 开始的可编辑色层序号。跨面纹路按 ID 引用，所有段共用一次发射配额。 |
| `trigger` | 缺省 `steady`。带动画色层或纹路可选 `light` 亮区、`pass` 首次变亮、`fade` 从亮变暗、`end` 末端亮起。每次重新越过阈值可以再次触发。 |
| `partner` | `meet` 指向另一条带流光的跨面纹路。按同一张面内两条路径的局部邻域和亮度重叠判断。两条路径彼此分离时没有发射。 |
| `threshold` | 0–1，判定光带和逐段显现后的强度，0 仍要求正强度。预设使用 0.48。遮罩、可见性和透明度参与采样。 |
| `density` | 最多 128 笔局部 UV 遮罩，结构与 `inkMask` 相同。按笔顺减弱或恢复密度。影响发射总量和位置，底色不变。跨面时同一笔作用于各面。 |
| `hold`、`inherit`、`flip` | 缺省分别为 0 刻、0、关闭。等待 0–80 刻，脱离时继承系数为 −4 至 4。`flip` 翻转喷射方向。 |
| `budget` | 0–16384。0 不设额外限制。所有启用的曲面发射层共享最小正上限，单位为每刻发射点。 |

发射方向沿用 `emission.direction`。新增 `normal` 取控制网的局部法线，`stroke` 沿参考笔顺切线，`edge` 从指定边向外或从面心向外。三维手柄使用第一条当前释放或附着轨迹所在面和副本的变换，手动拖动方向转为 `axis`。

关闭连续采样时，候选点从参考面和整条弧长直接求取。面内用 1024 个面积采样，边和描线用 512 个候选位置，接缝按左闭右开分段。候选只用于求值。极细遮罩、瞬时跨过多个位置的高速光带可能漏采。按刻判断明暗变化，不做刻内连续检测。固定种子保证跳时、回放和烘焙一致。密度变化用确定性取整，整份效果的局部发射限制为一亿候选点刻。

命中时保存色层合成色与曲面坐标，附着阶段跟随同一点。释放初速度叠加该坐标在释放刻与前一刻的位置差乘以继承系数，包含形变、变换、组和作品路径。光带相位变化不贡献物理速度。随后使用发射器的寿命、风场、阻力和重力。显式寿命颜色可接管色彩。空间以已烘焙的作品为准，不推算游戏里未来的实体移动。原版模式只在脱离时发射，客户端自行模拟后续运动。

先占用主体与普通发射层的成本，轮换局部发射层的优先次序。每条轨迹在出生时为附着期、有效寿命和混合模式额外指令预留余量。余量不足时减少新轨迹，已获分配的轨迹持续到寿命或时间轴末尾。主体自行超出上限时仍予保留并在 Studio 提醒。该上限与部署预算独立，启用更严格的强制质量策略仍会二次抽稀，优先保留主体。图案预算不等同于客户端存活数或多实例总开销。

## 0.38 曲面连接与连续流光

[游金、素金、回环](../examples/FAN.md) · [跨面求值](../src/effect/weave.rs) · [测试](../tests/weave.rs)

- `emitters[].seam` 用 `master` 指定驱动面，用 `from` 和 `to` 指定两侧边，`flip` 反向映射参数，`smooth` 同时约束相邻控制行。驱动链从根到叶求值。一张从面只有一条输入边。允许树形连接，拒绝循环、跨变换、跨组和不同阵列的连接。散射和风偏移作用于独立粒子。
- 顶层 `routes` 最多 128 条。每条由 `id`、`style`、`parts` 和可选的 `branch`、`adaptive` 组成。每条 1–128 段，文档合计最多 1024 段。`parts[]` 保存 `surface`、局部 `path` 和可选 `masks`。两段首尾落在同一接缝，按方向映射后参数误差小于 0.00001。`style` 复用色层，不存路径和遮罩。控制点、渐变、描线与遮罩使用归一化 UV。`domain` 是细分保留的原绘色坐标区间，由两角坐标组成。局部描线的几何坐标随切分重建。
- 每段用参考曲面的弧长确定起止进度，共用全线颜色参数和时钟。描线从所属面的现有点数中分配，沿路径顺序稳定处理余数和容量上限，重复进入同一面共用余量。`adaptive` 额外考虑局部转角。共享接缝只保留后一段起点。闭合路径尾点不重复。求值中的 `span` 为内部字段。
- `flow.travel` 支持 `pass`、`loop`、`bounce`，默认 `pass` 延续原行为。`bands` 指定 1–12 束等间距高亮。`tracking` 仅用于带 `along` 动画的描线，启用时每段至少 3 点，动态调动其中 1 点。`branch` 用 `parent` 引用上游纹路，`mode` 选 `fork`、`relay`、`gather`，`at` 取上游首轮时间比例，`delay` 按作品刻数偏移。接力取结束刻。汇聚用自身末帧反向对齐。时间依赖不能成环。
- `Effect::continuity` 统计给定源面或整条纹路在各有效刻的发射选点。比较保留与关闭该光带后的最终 RGB，使用三个通道的最大绝对差。没有发射但光带处于有效期的刻也会标出。启用图案预算时复用该距离档保留的原始索引。区分光带未启用、没有高亮、估计余辉也已消失。单次分析限制为 800 万点刻，不含观察角度、后续场景预算、客户端余辉与遮挡。

## 0.37 曲面绘色与流光动画

[制作手册](../examples/GLOW.md) · [求值](../src/effect/ink.rs) · [回归测试](../tests/ink.rs)

Schema 1 在曲面 `source.settings` 新增可选 `paint` 数组。省略时沿用原有采样。色层从数组开头向末尾叠加。引擎预计算每个点的覆盖权重与沿程位置，预览、粒子出生色与原版命令共享同一套求值。

| 字段 | 含义与边界 |
|---|---|
| `kind` | `fill` 整面、`gradient` 两端渐变、`brush` 局部笔触、`line` 随形描线、`erase` 恢复底色。仅能用于有颜色参数的粒子。 |
| `path`、`color`、`end` | 最多 256 个归一化 UV 点，起色与末色为 0–1 RGB。渐变使用两个不同端点。闭合描线按参考曲面近似弧长排点，去除重复终点。 |
| `visible`、`opacity`、`radius`、`hardness`、`masks` | 每层最多 64 笔局部遮罩，按顺序减弱覆盖或用 `restore` 恢复。透明与擦除影响混色，保留原始点位。 |
| `samples` | 仅描线非零。可见描线从原有 `count` 内预留 2–4095 点，底面至少留 1 点。勾选额外加点时 Studio 也增加 `count`。有逐点偏移的面无法重排成带描线的采样。先细分再绘色。 |
| `flow` | `motion` 可选 sweep、across、along、radial、ripple、breathe、reveal、fade、spark。光带全宽 0.01–2，次数 1–64。可选 `draw` 为先绘制的起止刻。 |
| `flow.keys`、`flow.local`、`flow.clock` | 2–128 个严格递增的源时间关键帧，`phase`、`strength` 取 0–1。勾选跟随副本时，实例会合成时间倍率与偏移，解绑后仍保留。默认时钟为 [1, 0]。 |

每面最多 32 层，笔迹与遮罩合计最多 4096 个路径点，路径点数乘曲面点数不超过 4,194,304。静态覆盖反馈在 33 个等间隔位置检查移动光带内是否有采样，忽略动画时刻、后续色层及客户端余辉。

## 0.36 多曲面与协同形变

现有 Schema 1 增加可选字段。旧的独立曲面、轨道和点集仍按原来的方式解析。一个源面对应一层，图案文档保留源面和关联信息。编译器会在发射、预算和烘焙前展开副本。

| 位置 | 说明 |
|---|---|
| `source.settings.weights` | 16 个 0–1 的控制点权重，与 net 索引相同。缺省全 1。先对形变帧插值，再用参考网与姿态的线性插值固定各点。风、散点与残差按 UV 对权重曲面求值。 |
| `emitter.copies` | 关联副本数组。每份必须有图案内唯一 id。mirror 沿局部 X 镜像，rotation 为三轴角度，pivot 为局部中心，translation 为位移，scale 为等比系数，tint 为颜色乘数。 |
| `copies[].delay / rate / reverse` | 以首个形变帧为锚点，先按方向选取帧，再按速率缩放相对刻数，取整后加有符号时差。倒放会反转缓动和阶梯保持。图层的普通属性与发射区间不改。帧重叠、越界或超过 128 帧时拒绝。 |
| `emitter.seam` | master 指向独立曲面。from、to 可选 left、right、base、tip。flip 反向对应四个点。smooth 将从面相邻行设为共边点的两倍减去源面内侧点，在不同关键帧时刻之间保持一阶连续。仅约束几何控制网。 |
| `clips[].tracks.morph.keyframes` | 使用完整形变键 tick、net、wind、spread、easing、offsets。保留目标面的权重、参考面和采样方式。点云残差需要与目标点数一致。 |

局部空间匹配才可共边。每张从面只有一个源面，不能串接、循环或再持有副本。可先细分独立曲面或解除副本再造型。细分采用 de Casteljau 在 0.5 处二分参考面、加权位移与权重。含副本总数最多 128 层，副本展开内容最多 32 MiB，Studio 仍限制源稿 4 MB。参见[三件图形界面习作](../examples/WINGS.md)。

## 0.35 形变曲面

`source.type=generator`、`kind=surface` 是一张双三次 Bézier 曲面。单层支持 1–4096 个采样点和 1–128 个形变帧。多个面可用多层组合。详见[花信](../examples/PETAL.md)。

| settings 字段 | 语义 |
|---|---|
| count、layout | 总点数。area 根据参考面积分布，grid 在参数网格内取格心，border 按边界弧长，mixed 取约七成轮廓，其余填充 |
| reference | 16 个局部三维坐标，4 行 4 列。从根部到尖端按行排，每行沿 U，行间沿 V。面积采用 24 × 24 单元近似，边界每边 64 段。仅在这里分配 UV |
| seed、tip | 散点种子，默认 0。可选尖端 RGB 与粒子根部颜色沿 V 插值，仅支持着色的粒子生效 |
| keys | tick 严格递增且小于总长。net 与 reference 同形。easing 作用于出帧段，支持 smooth、linear、ease_in、ease_out、step。区间外保持首尾姿态 |
| keys 中的 spread、wind | 三轴非负散开半径和局部风位移。确定性散点和扰动由点序号与种子生成 |
| keys 中的 offsets | 可选逐点偏移，省略或空数组表示全零。非空时长度必须等于 count。点云目标用局部残差保存，无外部图层依赖 |

稳定标识由图层 ID、阵列副本索引和采样序号构成。对等长点集可按序或按两组点跨度之和最大的轴递归二分配对。配对只在取样时执行，重复位置不会丢失。形变在图层局部坐标中求值，再应用阵列、图层和父级变换及路径位移。控制网可收拢到一点，按面积采样的参考面仍需非零面积。

## 0.27 自适应曲率采样

`source.settings.adaptive` 默认关闭。开启后从已有点列筛选，首尾截面保留，直线段允许相邻截面合并，弯曲、变宽、色变和密度突变处加密。先应用图案内变换，再检验中线与两侧边缘。`tolerance` 是相对源折线的几何容差，0.0001 至 0.5 格，默认 0.02。`gap_factor` 是合并时允许的弧长与 `spacing` 之比，1 至 4，默认 2.2。保留源序号来决定密度随机数。

它只能在既有截面中取舍。源点上限、密度、图案外的技能缩放与后续画质分级仍影响最终间距。需要更平滑的急弯时先降低 `spacing`，检查采样上限，再调误差。技能的 `quality.adaptive` 可为本次排练与导出启用图案和纯视觉子场景中的参数轨迹采样，不写回工程源文件。

## 0.26 参数轨迹

`source.type=generator`、`kind=trajectory` 的 `settings` 使用普通 JSON 字段，见[横斩](../examples/shade/sharc.mcfx.json)和[飘带](../examples/shade/shlift.mcfx.json)。转换旧作品时保留原有生成器的参数包装。

- `form` 选 `arc / ribbon / beam / helix / wave / spline`。角度用度，长度用格。飘带和样条共用 2 到 32 个控制点、最多 128 个 `{tick,points}` 造型帧，帧之间按时间线性插值，空间使用 Catmull–Rom。`reverse` 切换行进方向。
- `width / colors / sizes / density` 的三项对应参数 U 在起点、中段和末端的取值，`edge / edge_size / edge_density` 沿 V 向两边过渡。`rows` 为 1 至 9。图层的颜色、大小和密度动画提供随时间的变化。图层 `role` 可指定 `auto/main/edge/spark/after/impact`，参见[技能样式](GAME-RUNTIME.md)。
- `sweep` 以发射次数计，0 表示反复完整绘制。`follow` 按运动首点的实际距离补点，`tail` 为 0 至 32 刻的衰减重发。`spacing` 是世界距离目标，`cap` 是每层每刻 1 至 1024 个轨迹采样点的上限。阵列共享此上限，余辉在图案末尾裁剪。原生多粒子请求还要计入每点 `count`。
- 父级、图层、阵列和图案路径先作用到曲线，再按折线弧长采样。余辉保留出生位置。通用发射器取初始中线作为发射源，「保留原图案」控制是否同时绘制轨迹。游戏中锚点后续运动由外层运行时处理。

## 0.25 粒子类型与配置

`output.particle` 使用完整的原版 ID。可输出集合见 [Schema](../schema/effect-v1.schema.json)。目录中其余 ID 仅可查阅。以下配置对应 `output.config`，普通数值和资源使用 `{"const":值}` 包装。

| 类型 | 必填 | 可选 |
|---|---|---|
| `dust` | `color` RGB，`scale` 0.01 至 4 | 颜色和大小支持关键帧 |
| `dust_color_transition` | 同粉尘，另有固定 `to_color` RGB | 起始色也接受 `from_color`，保存时规范为 `color` |
| `entity_effect`、`flash` | `color` RGB | `alpha` 固定值 0 至 1，默认 1 |
| `block`、`item` | 分别用 `block_state`、`item` 资源 ID | 仅允许粒子面板或 MCP 列出的各 12 个预设 |
| 其余 14 种 | 省略 `config` | 可指定数量、速度和偏移 |

`point_color=replace` 只支持可着色输出。普通图层 `count=0` 表示一颗，`delta × speed` 为传入速度。`spray` 使用正数量和非负位置偏差。`burst` 控制初速，非粉尘要求 `count=0` 且不设重力，双色和普通粉尘要求 `count=1`。图案发射器的原生部分采用所选非粉尘粒子，选粉尘时用末地烛。轨迹部分采用所选粉尘，其他类型回落到彩色粉尘。

清单 `stats.particles.types` 按 ID 汇总命令和请求数。`queues` 按不透明、半透明、地形三种实际客户端队列累计各年龄段存活量。`expected` 为期望峰值，`upper` 是寿命上界下的需求峰值，`capacity` 是每个队列的独立容量。按类型统计不可当成独立容量。参考[制作手册与实测](../examples/TEMPER.md)。

## 0.13 主轨与智能预算

场景保持 Schema 1，新增字段可省略。示例见[双星陨](../examples/twins.scene.json)。效果文档即一个可复用的 Pattern，主轨由场景的 `clips` 组成。源 ID、裁剪、采样和叠加沿用下节规则。

- 片段 `lane` 取 0 至 64，0 独立成行。同一正编号的片段可以拼接，重叠时分行。它不影响时序、采样或导出。`swap_rb` 默认关闭，打开后粉尘色的红蓝通道先互换再乘 `tint`。
- 片段 `priority` 取 `decorative`、`normal`（默认）、`important`、`core`。最后一档保护当前画质。时间保护仍由省略 `window` 控制。保护画质并不关闭已有的距离分档。
- `budget` 的 `commands`、`requested`、`queue` 分别为近景每 tick 命令、请求和单类预计存活上限，默认 2400、2600、16384。`reserve` 是预留百分比 0 至 90，默认 5。`instances` 为 1 至 64 个同刻启动的场景，默认 1。`distance_lod` 默认关闭。`observers` 支持 1 至 8 个相对位置，用于观察模拟。
- `scene --smart` 返回 `plan`。`before`、`staggered`、`after` 按实例合计，`scene` 和 `staggered_scene` 为独立候选文档。`observers` 和 `together` 分别是独处和共同在场预测。顶层 `before` 与 `after` 仍是指定距离的单实例负载。MCP 的 `scene_plan` 直接返回计划对象。

## 0.12 场景引用

[场景 Schema 1](../schema/scene-v1.schema.json)使用 `mc-particle-scene`，独立于 `mc-particle-effect`。参考[天陨源文件](../examples/skyfall.scene.json)和[编排步骤](../examples/SCENES.md)。工程使用 `content/mcfx-scenes/<id>.scene.json`，来源放在 `content/mcfx/<effect>.mcfx.json`，可附同名 `.budget.json`。独立保存把引用与场景放在同一目录。

- `duration_ticks` 限定场景长度，`loop` 只控制整个场景。`clips` 按轨道顺序排列。每轨按 `effect` 引用一个效果，允许重复引用。禁用的轨道仍需能解析引用。
- `start` 是场景起点，`first` 是源起点，`length` 是每次取用的长度。`repeats` 默认 1。满足 `start ≤ t < start + length × repeats` 时，局部时刻为 `first + (t - start) % length`。源效果的循环标志不额外延长片段。
- `window` 为绝对场景起点的闭区间，省略或 `null` 时固定。当前起点必须在区间内，允许的最晚起点加上重复后的长度必须在场景内。Rust 校验各轨的源区间、依赖 ID、组合约束与成本限制。
- `offset` 和 `rotation_deg` 都用 XYZ 三元组，`scale` 为统一倍率。作用于原稿的整体路径和发射点。定向粒子的速度向量随轨道旋转与缩放。正 count 的随机散布宽度沿世界三轴缩放。`tint` 按 RGB 分量乘到粉尘颜色，白色为原色。
- `quality` 省略时继承原稿预算。显式设置 `high`、`balanced` 或 `economy` 时覆盖近景质量，保留已启用的预算与距离规则。原稿只做分析时，指定质量会启用本轨抽稀，距离剔除仍关闭。

## 1. 保存单位与兼容性

建议文件名：`<id>.mcfx.json`。文件必须是 UTF-8 JSON，顶层包含：

```json
{
  "format": "mc-particle-effect",
  "schema_version": 1,
  "minecraft_version": "1.21.8",
  "id": "example_ring",
  "timeline": {"duration_ticks": 40, "loop": true},
  "emitters": []
}
```

上例仅展示顶层字段；正式结构要求至少一个 Emitter，完整示例如下文。

- `id`：小写字母、数字、下划线，1–48 字符；Emitter ID 在同一效果内唯一；
- `schema_version`：文档结构版本，不等于 App 发布版本；
- `minecraft_version`：语义校验选择注册表和命令规则的依据，不由编译器悄悄猜版本；
- `seed`：可选，默认 0，用于可复现的生成和噪声；
- `parameters`：可选，声明允许游戏实例修改的输入；
- `timeline`：整数 tick 时长和循环行为；
- `emitters`：效果的实际发射组成。

草案阶段不承诺兼容。Schema 1 冻结后：读取器不得静默丢弃未知字段；破坏性变更升级 Schema 版本并提供显式迁移。新增可选字段是否保持版本不变，必须在冻结前形成兼容策略。

## 2. Value<T>：统一值表达式

所有可动画或可绑定的值使用同一种显式包装，不把任意对象同时解释成“常量”或“指令”。

### 固定值

```json
{"const": 2.0}
```

### 时间关键帧

```json
{
  "keyframes": [
    {"tick": 0, "value": 1.5, "easing": "linear"},
    {"tick": 20, "value": 2.5, "easing": "step"}
  ]
}
```

规则草案：

- keyframe 按 tick 严格递增，不能重复，并满足 `0 <= tick < duration_ticks`；
- `easing` 描述该关键帧到下一段的插值，0.6 支持 `linear`、`step`、`smooth`、`ease_in` 和 `ease_out`。
- 第一段之前使用第一段值，最后一段之后保持最后值；
- 非整数 number、vec3、rgb、rgba 可按分量 `linear`；**integer 只能 `step`**，包括 count、生成器数量和整数 delay/duration，禁止产生 1.5 颗之类的中间值；
- boolean、字符串、资源 ID 和嵌套 SNBT 等离散值只允许固定值或 `step`，不得做数值插值；
- 循环只在整条时间轴结束时发生，不自动把最后一个关键帧插值回第一个；
- 关键帧使用 Effect 的逻辑 tick，不是粒子寿命，也不是 App 渲染帧。

### 0.6 实现的关键帧与笔顺

下表中的字段均相对单个 `emitters[]`。已有常量形式保持可读。可选字段 `density` 和 `reveal` 缺省为 `{"const":1}`。两者取连续比例，生成器 `count` 与粒子 `output.count` 仍使用整数常量。

| 字段 | 值 | 作用 |
|---|---|---|
| `transform.translation` | vec3 | 图层偏移，单位为方块 |
| `transform.rotation_deg` | vec3 | 绕 X、Y、Z 顺次旋转，逐分量按角度值插值，保留整圈 |
| `transform.scale` | vec3 | 图层缩放。允许负值。任意轴为零时不能用逆变换编辑形状 |
| `source.settings.radius` | 正数 | 仅适用于含半径的生成器 |
| `output.config.color` | RGB 各分量 0 到 1 | 点颜色优先时只影响无独立颜色的点 |
| `output.config.scale` | 0.01 到 4 | dust 的粒子大小 |
| `reveal` | 0 到 1 | 按顺序绘制的比例 |
| `density` | 0 到 1 | 采样保留比例 |

插值按相邻关键帧的相对时间 u 计算。线性使用 u，阶梯保持前值到下一关键帧，平滑使用 u²(3−2u)，渐入使用 u²，渐出使用 u(2−u)。示例片段在 40 tick 内逐份绘制阵列，至第 72 tick 保持完整。

```json
{
  "reveal": {"keyframes": [
    {"tick": 0, "value": 0, "easing": "linear"},
    {"tick": 40, "value": 1},
    {"tick": 72, "value": 1, "easing": "smooth"},
    {"tick": 96, "value": 0}
  ]},
  "reveal_mode": "sequential"
}
```

每次发射先取 N = round(每份原始点数 × density)，在原点序中均匀选取 N 个点。N ≥ 2 时保留首尾。`reveal_mode` 默认 `together`，各份同时取前 round(N × reveal) 个点。`sequential` 将副本按编号串联，取前 round(N × copies × reveal) 个点。全空 tick 不生成帧函数或增加发射帧计数。原始点数与副本数乘积仍受单层上限约束。

线框的绘制顺序单独生成，按边走访顶点与内部点。星形有多个独立闭环时不补连接线。显式点集依文件顺序。选点保留原始索引。静态整层的指令顺序沿用 0.5。轨道在效果时间轴上求值，发射时刻由 schedule 决定。示例可见[绽星](../examples/bloom.mcfx.json)与[羽书](../examples/glyph.mcfx.json)。

### 运行时参数引用

```json
{"param": "radius"}
```

参数必须先在顶层 `parameters` 声明。示例：

```json
{
  "parameters": {
    "radius": {
      "type": "number",
      "default": 2.0,
      "minimum": 0.1,
      "maximum": 16.0
    },
    "enabled": {"type": "boolean", "default": true}
  }
}
```

初版参数类型：`number`、`integer`、`boolean`、`vec3`、`rgb`、`rgba`。vec3 是通用三维数值向量；rgb/rgba 分别为 3/4 个 0..1 分量。它们是不同类型，不做隐式 RGB↔RGBA 转换。`minimum/maximum` 只允许用于 number/integer，并要求 `minimum <= maximum`；整数上下限本身也必须是整数。

语义校验负责检查 `const`、keyframe 和参数引用的实际类型是否符合字段要求。JSON Schema 只检查共同结构，不能替代这一层。

初版不支持 `x * 2 + sin(t)` 一类任意表达式，避免过早引入解析器、类型系统和游戏内解释成本。

### 0.7 片段库

可选顶层 `clips` 最多保存 128 个片段。每个片段保存一个对象的属性关键帧。以下片段可以在图层、分组或整体上应用。

```json
{
  "label": "脉冲",
  "duration_ticks": 21,
  "tracks": {
    "scale": {
      "keyframes": [
        {"tick": 0, "value": [1,1,1], "easing": "smooth"},
        {"tick": 8, "value": [1.2,1.2,1.2], "easing": "smooth"},
        {"tick": 20, "value": [1,1,1]}
      ]
    }
  }
}
```

- `label` 去空白后须非空，原文最多 64 字符。`duration_ticks` 在 2 到 72000 之间，独立于当前效果时长。每条轨道从第 0 tick 到第 `duration_ticks - 1` tick，首尾都有键，严格递增。
- `tracks` 至少一条，可用 `translation`、`rotation_deg`、`scale`、`radius`、`reveal`、`density`、`color`、`size`、`rate`、`speed` 和 `cone_deg`。最后三项写入目标图层已有的 emission。其中 `scale` 是几何缩放，`size` 是粒子大小。类型、数值范围和插值与相应的图层轨道相同。
- 片段库会随真源校验与保存。只有应用到对象的普通关键帧参与发射。复制片段可跨效果使用，已应用的副本独立编辑，删除库中的原片段不影响播放。
- 截取和写入区间均包含两端。写入第 i 层的起点为起始 tick 加上 i 倍的逐层延迟，i 从 0 开始。每次重复间隔为调整后的单次长度。目标不支持任一轨道或区间越界时整次拒绝。
- 完整曲线段保留插值，被截开的非线性区段在整数 tick 上采样。缩短时若多个键落到同一 tick，按新时刻映射回原片段最近的整数 tick 并采样。倒放交换渐入与渐出，对阶梯跳变补键。超长片段可能因补键而达到 4 MB 工程上限。详见[编辑实现](../desktop/src/studio/clips.rs)。

## 3. Timeline 与 Schedule

Timeline：

```json
{"duration_ticks": 40, "loop": false}
```

- `duration_ticks >= 1`；
- Instance 的 tick 0 是首个逻辑时刻；
- 非循环效果在 duration 结束并清理；循环效果在 duration 处回到 tick 0；duration 本身是回绕/清理边界，不是可发射 tick；
- App 可以显示秒，但保存和求值只以 tick 为准。

每个 Emitter 选择一种 Schedule。

### 单次发射

```json
{"type": "once", "at_tick": 0}
```

每个效果周期在 `at_tick` 发射一次，适合静态图形、爆发和 Legacy Matrix 的帧起点。必须满足 `0 <= at_tick < duration_ticks`。

### 周期发射

```json
{
  "type": "repeating",
  "start_tick": 0,
  "end_tick": 40,
  "interval_ticks": 2
}
```

在 `start_tick + n × interval_ticks < end_tick` 时发射；`end_tick` 为排他端点。必须满足 `0 <= start_tick < end_tick <= duration_ticks` 且 `interval_ticks >= 1`。

这描述的是**何时执行发射命令**，不是每颗粒子的寿命，也不承诺模拟粒子之间的物理。

### 3.1 整组路径 motion（0.3 可选扩展）

在顶层 timeline 旁添加可选 motion。不填写时沿用原来的固定偏移。每个效果只有一条共享路径。运动相对于实例锚点，计算顺序为局部点、阵列、图层变换、分组变换、整体变换、路径平移、世界锚点。以下三种对象可任选一个。

```json
{"kind":"orbit","radius":2.35,"height":1.15,"phase_deg":-22.5,"turns":1}
```

```json
{"kind":"bezier","start":[-2,0,0],"control1":[-1,2,1],"control2":[1,-1,-2],"end":[2,1,0],"ping_pong":true}
```

```json
{"kind":"polyline","points":[[-2,0,0],[0,2,0],[2,0,0]],"ping_pong":true}
```

- 路径至少需 2 tick。环绕使用 XZ 平面，起始角 0 为 +X，正圈朝 +Z。整圈数非零且绝对值小于周期 tick 数。按 t / duration 取样，末尾不重复起点。
- 折线至少 2 个点、最多 4096 个点，相邻点不能相同。贝塞尔先取 1025 个近似等距样本。两者均以累计距离确定每 tick 位置。单程用 t / (duration − 1) 含终点。往返至少 3 tick，在 floor(duration / 2) 到达终点，周期边界接回起点。
- 路径位置按整条时间轴求值，发射间隔独立。无发射的 tick 不补点。大量折点配短周期可能跳过拐角。世界方向保持固定，尚无沿切线旋转或碰撞约束。
- [Godot PathFollow3D](https://docs.godotengine.org/en/stable/classes/class_pathfollow3d.html) 的距离进度与预采样设计可供对照。这里由 Rust 在载入时算出每 tick 的偏移，预览器和游戏命令共用这份结果。参见 [运动求值](../src/effect/motion.rs)。

## 4. Source

### 4.1 显式点集 `points`

```json
{
  "type": "points",
  "points": [
    {"position": [0.0, 1.0, 0.0], "color": [1.0, 0.6, 0.2, 1.0]},
    {"position": [0.5, 1.0, 0.0]}
  ],
  "provenance": {
    "format": "svg-raster",
    "name": "emblem.svg",
    "settings": {"sample_width": 128, "alpha_threshold": 0.5}
  }
}
```

- `position` 是 Effect 局部坐标，单位为 Minecraft 方块；
- `color` 可省略，是否使用由 Output 的 `point_color` 决定；
- `provenance` 只记录来源和采样参数，不要求游戏访问原素材；
- 点顺序是文档的一部分，用于稳定诊断和 seed 派生；编译器若重排必须保持定义好的随机语义。

初版导入默认产生内部点集，以获得可编辑、可复现的结果。大型点集是否允许外部快照引用，留待真实文件规模测试后决定；不能为了提高保存速度悄悄改成不可移植的绝对路径引用。

### 4.2 参数生成器 `generator`

```json
{
  "type": "generator",
  "kind": "ring",
  "settings": {
    "count": {"const": 64},
    "radius": {"const": 2.0}
  }
}
```

0.5 版按下表读取生成器。所有设置都使用 `{"const":值}`，半径也可写成按 tick 排序的关键帧。通用 JSON Schema 检查字段结构，Rust 核心校验具体种类、字段及取值范围。示例见[星涌](../examples/nova.mcfx.json)、[星晷](../examples/sigil.mcfx.json)和[星棱](../examples/crystal.mcfx.json)。

| kind | settings 中的必填字段 | 局部采样规则 |
|---|---|---|
| ring | count、radius | XZ 平面从 +X 朝 +Z 等角度采样，不重复终点 |
| sphere | count、radius | 等面积纬度带中点，按黄金角绕 Y 轴分布，只有球壳 |
| helix | count、radius、height、turns | 从 (radius, −height/2, 0) 到 Y=height/2，转过 turns 圈，含两端，可为负数或小数圈 |
| line | count、start、end | 三维直线段，含两端，起终点必须不同 |
| bezier | count、start、control1、control2、end | 三次贝塞尔，先用 256 至 65,536 段折线近似，再按累计弧长均匀取点，保留首尾，拒绝零长度 |
| polygon | count、radius、sides、step | 在 XZ 面按圆环取顶点，将 i 连接到 (i + step) % sides。边数 3 到 128，跨步为正整数且小于边数的一半。6 与 2 得到两个独立三角形 |
| stroke | count、vertices、closed | 顶点是 2 到 4096 个三维坐标，依次连线。闭合时至少 3 个，首尾自动相连。相邻顶点不可重合 |
| box | count、radius | 8 顶点 12 条棱，半径为正方体边长的一半。非等比缩放得到长方体 |
| octahedron | count、radius | 6 顶点位于正负三轴，距中心为 radius，12 条棱 |
| prism | count、radius、sides、height_ratio、top_ratio | XZ 底面外接圆半径为 radius，边数 3 到 128。以原点为中心沿 Y 轴排布上下底面。总高和顶面半径分别为 radius 乘高度比 (0,1000]、顶面半径比 [0,1000]。顶面半径比为零时合并为一个锥顶 |
| disc | count、radius | XZ 圆盘按黄金角和等面积环带中点取样 |
| wave | count、radius、height、turns | X 从 −radius 到 +radius 均匀取样，两端均含，Z 为 height × sin(2π × turns × 进度) |
| random_cloud | count、radius | 在球体内按体积均匀采样。文档 seed 与图层 ID 决定随机序列，各 tick 沿用相同点位 |

`count` 为每份图形的发射点数，上限 16,384。线框至少覆盖所有顶点。棱锥至少 `sides + 1` 个点，棱柱和棱台至少 `2 × sides` 个点。线框先按顶点索引各取一次，再按边长比例用最大余数法把剩余点分配到边内部。边长按最长边归一化，乘以 10¹² 后取整。余数相同按边的定义顺序分配，消除对称棱的浮点差异。交叉点和其他重合位置不做全局合并。返回的点序不表示沿边行进的路径。

圆环、球面、圆盘至少 3 点，球内点云至少 1 点，直线、贝塞尔、螺旋和波形至少 2 点。半径在 (0, 1000000]，高度或振幅绝对值在 (0, 1000000]，螺旋和波形圈数绝对值在 (0, 16384]。局部顶点、端点和控制点单轴绝对值不超过 1000000。非等比缩放可能改变点距。半径动画保留螺旋高度和正弦波振幅。

显式点集使用 §4.1 的独立 `type=points`，允许 1 到 16,384 个点。dust 以 replace 使用点色时仅接受 alpha=1，缺色点沿用图层颜色。ignore 时不使用点色。

## 5. Transform

```json
{
  "translation": {"const": [0.0, 1.0, 0.0]},
  "rotation_deg": {"const": [0.0, 90.0, 0.0]},
  "scale": {"const": [1.0, 1.0, 1.0]}
}
```

省略时使用恒等变换。字段可分别使用 Value<T>。

局部坐标采用 Minecraft X/Y/Z，单位方块；角度使用度。使用列向量，正角按右手规则绕对应正轴旋转，基础矩阵为：

```text
Rx = [[1, 0, 0], [0, cos, -sin], [0, sin, cos]]
Ry = [[cos, 0, sin], [0, 1, 0], [-sin, 0, cos]]
Rz = [[cos, -sin, 0], [sin, cos, 0], [0, 0, 1]]
Re = Rz × Ry × Rx
```

Emitter 对点 `p` 的语义为：

```text
p_emitter = translation_e + Re × (scale_e ⊙ p)
```

也就是先逐分量缩放，再按 X、Y、Z 顺序旋转，最后平移。

### 0.10 生命周期与共享力场

[归墟](../examples/abyss.mcfx.json)给出完整实例。[动力学实现](../src/effect/emission/dynamics.rs)让预览、负载统计和导出共用出生参数。Schema 1 新增三个可选位置，文档根部的 `fields` 声明共享力场，图层 `emission.fields` 按 ID 引用，`emission.life` 描述自身的年龄曲线。0.9 的文档省略这些成员时保留原求值路径。

**按粒子年龄求值**　下面对象放在 `emission.life`。启用后，粉尘轨迹颜色和大小覆盖图层及点色。原图案和原生白色粒子保持原规则。只有 `trail` 和 `hybrid` 的轨迹部分使用这些参数。

```json
{
  "enabled": true, "shorten": 0.2, "size_variation": 0.15,
  "color": {"keyframes": [
    {"tick": 0, "value": [0.04, 0.32, 1], "easing": "smooth"},
    {"tick": 100, "value": [0.92, 0.8, 1]}
  ]},
  "size": {"const": 0.6}, "speed": {"const": 1},
  "gravity": {"const": 0}, "drag": {"const": 0.01}, "spin_deg": {"const": 2}
}
```

- 上例各成员均需提供。`shorten` 与 `size_variation` 范围为 0 至 1。令最长寿命 N 为 `trail_ticks`，出生时从 0 至 round((N−1) × shorten) 等概率抽取整数并从 N 扣除，得到 L。大小独立乘以出生时抽取的 1 ± size_variation 范围内的均匀随机倍率，最终限制在 0.01 至 4。同一批次每颗粒子各有固定取样，重播、倒序和导出一致。
- 六条曲线沿用常量或关键帧格式。这里的 `tick` 为 0 至 100 的整数百分比，按 100 × 年龄 / max(1, L−1) 连续插值。第一个样本为 0%，L 大于 1 时最后一个为 100%。效果末尾截断新发射，原寿命与百分比保持不变。
- `color` 的三个分量各为 0 至 1，`size` 为 0.01 至 4。`speed` 是初速度的 0 至 10 倍系数，`spin_deg` 为 ±360 度/t，`gravity` 为 ±10 格/t²，正值向下，`drag` 为 0 至 1。以当前年龄推进一步时，先用速度倍率平移，再绕出生轴旋转相对位置及速度，最后乘以 1 − drag。重力和力场加速度另行累计，位移增量为受力速度加半步加速度，受力速度更新后同样乘以 1 − drag。速度倍率为零时仍可被力场推动。

**按场景时间求值**　根部 `fields` 数组最多 32 项。下例为其中一项，在相应的 `emission` 加入 `"fields": ["sink"]` 即可关联。多个图层可引用同一项，同一层不能重复引用，引用必须存在。

```json
{
  "id": "sink", "label": "归心", "enabled": true, "kind": "attract",
  "center": {"const": [0, 1.6, 0]}, "radius": {"const": 4.55},
  "strength": {"keyframes": [
    {"tick": 0, "value": 0, "easing": "smooth"},
    {"tick": 20, "value": 0.002}
  ]},
  "axis": [0, 1, 0], "falloff": 0.65
}
```

- `id` 唯一，1 至 48 个小写字母、数字或下划线。`label` 可省略。`axis` 是非零向量。`center`、`radius`、`strength` 支持场景时间轴关键帧，按出生 tick 加年龄求值。半径 0.01 至 1,000,000 格，强度 ±10 格/t²。场坐标相对实例锚点，独立于发射图层及其父级变换。图案路径在出生时确定发射位置，已有轨迹仍能受后来移动的场影响。
- `attract` 向心，`repel` 离心，`vortex` 沿轴与径向的叉积方向，`wind` 沿轴，`turbulence` 使用随空间和时间连续变化的三维向量。`guide` 另需 `points`，为相对力场中心的 2 至 32 个三维点，相邻点不能重合。引导方向由最近线段的切线和指向折线的分量合成。
- 设 d 为到中心的距离，引导场使用到折线的最短距离。d ≥ radius 时没有作用。内部按 (1 − d / radius) 的 `falloff` 次方衰减，指数 0 至 4，取零时等强。多个已启用场的加速度相加。未启用生命周期时保留 0.9 的轨迹公式，单独叠加力场位移。
- 每个效果的动态轨迹最多 100 万个有效位置。解析时统计实际寿命和每个样本的大小，按出生批次延迟计算位置。逐层曲线另有图层数乘以时长不超过 100 万的展开限制。显示某一层的曲线不会更改场景或导出。预计存活基于所发出的原版粒子，轨迹寿命和游戏中单颗粉尘的寿命独立。

### 0.9 图案发射器

每个图层可选一个 `emission` 对象。省略时按原图案输出。启用后使用同层的来源、阵列、变换、分组、绘制进度、密度和时间区间。设置齐全才可保存，`enabled=false` 保留设置并恢复原图案输出。例见[升华](../examples/rise.mcfx.json)及[求值代码](../src/effect/emission.rs)。

```json
{
  "enabled": true, "draw_source": true, "mode": "native",
  "timing": "follow", "delay": 0, "interval": 2, "period": 20, "width": 5,
  "direction": "axis", "axis": [0, 1, 0],
  "region": "point", "extent": [0.3, 0.5, 0.3],
  "rate": {"const": 16}, "speed": {"const": 0.18}, "cone_deg": {"const": 12},
  "variation": 0.25, "seed": 0, "reroll": true,
  "trail_ticks": 12, "gravity": 0.002, "drag": 0.02, "spin_deg": 0
}
```

- `draw_source` 另按原计划画出图案。发射器的有效区间沿用图层的左闭右开区间，单次图层只包含 at_tick。延迟 delay 取 0 至 71999 tick。follow 仅保留延迟结束后命中原间隔的时刻，once 在延迟结束时取一次，stream 从此时起每 interval 发射，pulse 在每个 period 的前 width 个 tick 内按 interval 发射，每次开窗重新计时。interval 和 period 在 1 至 72000 之间，width 为 1 至 period。
- `rate` 为每次 0 至 16384 颗，`speed` 为 0 至 100 格/tick，`cone_deg` 是 0 至 180 度半角，均为标量动画轨道。令 N 为完整采样点数（含所有副本），M 为当刻按密度、绘制进度和绘制模式选出的点数，发射数为 round(rate × M / N)。按序均匀取点，超过可见点数时允许复用。每点一颗对应 rate = N。
- `axis` 为非零局部向量。direction 支持 axis、outward、inward、tangent。离心方向由各副本原点指向随机偏移后的点，向心反向，切向取轴与径向的叉积，退化时回退到局部轴。锥内方向按立体角均匀抽取，速度乘以 [1 − variation, 1 + variation] 中的均匀随机数，variation 为 0 至 1。随机序列取决于效果种子、图层 ID、无符号 32 位 seed 和发射序号。reroll 为真时还包含触发 tick 和采样起始偏移，重播同一周期可重现。
- `region` 在每个局部采样点周围按体积取点。point 不偏移，box 与 ellipsoid 用三轴半尺寸，cone 沿 axis 延伸，extent 顺序为两个底面半径之间夹一个完整锥高。三项均为 0 至 1000000。区域向量受图层、阵列和父级完整变换影响，方向轴只受旋转影响。
- `mode=native` 在出生时发出白色 end_rod，delta 为速度向量，speed=1，count=0。之后由游戏模拟。trail 在出生后的第 0 至 trail_ticks − 1 tick 逐点发出 dust，持续 1 至 80 tick，使用当刻的图层颜色和大小，保留独立点的颜色覆盖。end_rod 源层没有颜色设置，轨迹默认白色。hybrid 同时输出两者，轨迹参数只作用于 dust。
- 若年龄为 a，速度位移系数为 (1 − (1 − drag)^a) / drag，drag 在 0 至 1 之间，接近零时取 a。围绕出生时的副本中心，按局部轴旋转 a × spin_deg 度，再沿世界 Y 下降 gravity × a² / 2 格。spin_deg 范围为 ±360 度/tick，gravity 范围为 ±10 格/tick²。图案变换和效果路径按出生时刻取样，导出时抵消当前路径偏移。绑定实体的实例仍随实体移动。
- 轨迹可延续到图层停发之后，效果周期末停止生成新点。负载图用每层出生数量前缀和求出当刻仍在绘制的批次总量，再按输出类型计算存活估算。每 tick 总发射点和整周期上限仍包含原图案、原版粒子与轨迹点。原生粒子和已经发出的粉尘在游戏里可跨周期存活。

### 0.8 区域散射

完整输入见 [burst.mcfx.json](../examples/burst.mcfx.json)。保留 Schema 1，两个生成器都接受图层、组、整体变换和阵列。发射时序仍由 schedule 控制。编辑器的框选、缩放、负载图、渲染设置和本地贴图都不进入真源。

| source.kind | settings 各字段用 const 包装 | output |
|---|---|---|
| burst | count 为 1 至 16,384，region 为 ellipsoid 或 box，extent 为三个非负半尺寸，cone_deg 为 0 至 180，speed_min 和 speed_max 满足 0 ≤ 最低 ≤ 最高 ≤ 100，可选 gravity 为 −10 到 10 | 白色 end_rod 需 count=0，省略 config，gravity 为零。彩色 dust 需 count=1，保留颜色和大小。两者的 output.delta 和 output.speed 留空或全零 |
| spray | 空对象 | end_rod 无 config，count 为正，delta 三分量为非负位置标准差，speed 为速度标准差 |

burst 按效果种子和图层 ID 生成固定随机序列。椭球按体积均匀采样，方盒各轴独立均匀。方向在局部 +Y 周围的锥形立体角内均匀分布。半角 180° 覆盖球面。每条射线独立抽取速度。

白色爆发把旋转后的每个矢量写成 `particle minecraft:end_rod ~x ~y ~z vx vy vz 1 0 normal`。原生速度独立于缩放和平移。随机扩散每个阵列副本用一条正 count 的命令，客户端独立抽样。可参考 [Java 粒子命令](https://minecraft.wiki/w/Commands/particle)。

粉尘尾迹按发射计划起始时刻计算年龄 t，局部位置为起点加速度矢量乘以 t，再沿 Y 减去 0.5 × gravity × t²，随后应用空间变换。每个命中 tick 产生一批新粉尘，单次计划只产生起点。

逐 tick 负载图与清单共用 Budget。每条命令请求 max(1, count) 颗。end_rod 寿命均匀取 60 至 71 tick，dust 依赖大小，出生 tick 计入队列。循环按取模累积，非循环报告到最后一格。两类分属不同队列，警告检查每个队列的峰值，合计仍用于预计存活曲线。图表允许检查超出构建点数上限的效果，超过一百万次图层触发时跳过寿命卷积。

### 0.7 分组与整体变换

可选顶层 `groups` 最多 128 项。每项有组内唯一标识 `id`，同一文档内组 ID 不能重复，可选 `label`、`enabled`、`transform` 和 `pivot`。图层通过可选 `group` 引用一个已有的组 ID。组不可嵌套。关闭组保留成员自己的开关，预算和生成只计算组与自身均启用的图层。至少需要一个实际启用的图层。

顶层可带同样的 `transform` 与 `pivot` 控制整体。组与整体的 `pivot` 是固定三维坐标，默认 `[0,0,0]`，在上一级的局部空间中给出。图层仍用自身原点。旧文档省略这些字段时效果保持不变。以下为顶层字段片段，完整用例见[星仪](../examples/orrery.mcfx.json)。

```json
{
  "groups": [
    {"id":"sun","label":"日轮","pivot":[1,0,0],"transform":{"rotation_deg":{"const":[0,90,0]}}}
  ],
  "transform":{"translation":{"const":[0,1,0]}}
}
```

把图层的 `group` 设为 `"sun"` 后，先绕日轮的中心旋转，再随整体升高一格。令 `c` 为当前级的变换中心，定义

```text
F(p) = c + translation + Rz × Ry × Rx × (scale ⊙ (p − c))
p_effect = F_whole(F_group(p_emitter)) + motion(t)
```

没有分组时跳过组变换。路径平移仍单独交给游戏后端，以复用不随路径改变的帧函数。对未来的固定 Instance 变换，规范化世界位置为

```text
p_world = translation_i + Ri × (scale_i ⊙ p_effect)
```

Attachment 只是为 Instance 提供世界参考系；目标旋转和附着偏移如何组合仍需探针，不能用上述固定变换公式暗示它已经实现。IR 可改用四元数或矩阵，但必须保持这些顺序和正方向。

Transform 对其他输出字段采用不同规则：

- **位置**：按上述完整 Transform；
- **count=0 的方向 delta**：依次应用阵列、图层、组、整体的旋转，忽略平移、中心和几何缩放。speed 由 Output 单独控制。
- **count>0 的散布 delta**：是游戏命令世界轴上的散布参数，初版不随 Emitter/Instance 旋转或缩放；旋转非各向同性散布涉及协方差，单条 `/particle` 无法通用地表达，不能假装只旋转向量就等价；
- **speed 和粒子 config 中的 size/scale**：不因几何 scale 自动改变，需要独立关键帧或参数；
- **config 中的空间字段**：Schema 1 不含 local/world 模式。凡配置含位置坐标（例如 `trail.target`、`vibration.destination` 的 block `pos`），一律按游戏要求的绝对世界/方块坐标解释，Emitter/Instance Transform 不应用；局部或附着目标请求统一返回 `unsupported_local_particle_target`。实体 destination 等非 block 形式由版本化规则另行校验和探针，未来若支持局部目标必须升级/扩展 Schema 并定义转换规则。

这里的数学变换不表示 marker 会自动旋转 `~` 相对坐标；游戏后端如何落实旋转需要编译和真服探针共同保证。Legacy 只有 origin 平移，因此上述新增旋转规则不得反向改变旧导入的原始输出。

## 6. Output

```json
{
  "particle": "minecraft:dust",
  "config": {
    "color": {"const": [1.0, 0.55, 0.15]},
    "scale": {"const": 1.2}
  },
  "count": {"const": 1},
  "delta": {"const": [0.02, 0.02, 0.02]},
  "speed": {"const": 0.0},
  "visibility": "normal",
  "point_color": "replace"
}
```

字段语义：

| 字段 | 含义 |
|---|---|
| `particle` | 目标版本注册表中的粒子 ID；Schema 1 中不随时间或参数改变 |
| `config` | 该粒子的 SNBT 配置，每个配置值使用 Value<T> |
| `count` | 非负整数；保留 `/particle` 的 count 语义；`count=0` 是特殊单粒子模式，不是“不发射” |
| `delta` | count>0 时表示 XYZ 散布；count=0 时表示运动方向。空间变换规则见 §5 |
| `speed` | 对应命令的 speed；count=0 时是方向倍率。不再用 `motion` 隐式改写 count/speed |
| `visibility` | `normal` 或 `force`，替代旧布尔 `force` |
| `point_color` | `ignore` 或 `replace`；后者用点颜色替换粒子支持的主颜色 |

省略 Output 可选字段时，规范默认值为：`config={}`、`count={"const":1}`、`delta={"const":[0,0,0]}`、`speed={"const":0}`、`visibility="normal"`、`point_color="ignore"`。App 保存时推荐写全这些字段，减少审阅差异；导入带颜色素材时必须显式选择 `point_color=replace`，不能依赖默认值。

`point_color=replace` 对不支持主颜色的粒子必须给出诊断。

点颜色按以下顺序解析，避免混合有/无颜色点时丢语义：

1. `ignore`：忽略全部点颜色，只使用 Output config；
2. `replace` 且点带颜色：替换目标粒子的主颜色，其他配置保持不变；
3. `replace` 但点不带颜色：**完整保留该 Emitter 的基础 config**，不能用黑色、白色或全局默认色覆盖；
4. 目标不支持主颜色且实际存在带颜色的点：错误；所有点都无颜色时只是无效设置，可警告但不改变输出。

颜色映射由版本化粒子规则定义。初版候选：dust/tinted_leaves 替换 RGB；dust_color_transition 只替换 `from_color`，保留 `to_color`；entity_effect/flash 替换 RGBA。RGB 目标没有 alpha 通道，导入器必须在采样阶段处理透明度，或在报告中明确 alpha 不会进入游戏配置。其他粒子只有在规则明确登记后才能接受点颜色；UI 和导入器不得各自猜一套。

一个 EmissionSite 是一条潜在命令，不是一颗粒子；预览若展开 `count` 或随机分布，必须标明这只是近似。

## 7. Modifier

0.5 版每个发射器可省略 `modifiers`、使用空数组或传入一个 `radial`。以下片段为该数组的值。

```json
[
  {
    "type": "radial",
    "settings": {
      "copies": {"const": 6},
      "distance": {"const": 2},
      "phase_deg": {"const": 0},
      "turns": {"const": 0.25}
    }
  }
]
```

`copies` 为 1 到 256 的总份数。沿局部 X 轴偏移 `distance`，再绕局部 Y 轴从 +X 向 +Z 旋转。第 i 份从零编号，角度为 `phase_deg + 360 × (i / copies + turns × tick / duration_ticks)`。距离与起始角绝对值不超过 1000000，圈数绝对值不超过 16384，可为零、负数或小数。非整圈循环想要无缝衔接，可让 `turns × copies` 为整数。

阵列之后依次应用图层缩放、旋转、平移和整组路径偏移。`output.count=0` 的方向向量只受旋转影响，正 count 的随机散布不随阵列旋转。当前视口对第 0 份做逆变换，修改源顶点会更新所有副本。

每层点数乘阵列份数不得超过 16,384。编译前按各图层实际发射时刻合计，每 tick 最多 16,384 个发射点，每周期最多 1,000,000 个发射点和 4,096 个有发射的 tick。

## 8. 完整结构示例

以下示例只用于说明 Schema，不是 white-scroll 内容，也不是已验证的游戏效果：

```json
{
  "format": "mc-particle-effect",
  "schema_version": 1,
  "minecraft_version": "1.21.8",
  "id": "example_ring",
  "label": "Schema 示例环",
  "seed": 7,
  "timeline": {"duration_ticks": 40, "loop": true},
  "emitters": [
    {
      "id": "ring",
      "enabled": true,
      "source": {
        "type": "generator",
        "kind": "ring",
        "settings": {
          "count": {"const": 64},
          "radius": {
            "keyframes": [
              {"tick": 0, "value": 1.5, "easing": "linear"},
              {"tick": 20, "value": 2.5, "easing": "step"}
            ]
          }
        }
      },
      "schedule": {
        "type": "repeating",
        "start_tick": 0,
        "end_tick": 40,
        "interval_ticks": 2
      },
      "transform": {
        "translation": {"const": [0.0, 0.0, 0.0]},
        "rotation_deg": {"const": [0.0, 0.0, 0.0]},
        "scale": {"const": [1.0, 1.0, 1.0]}
      },
      "modifiers": [],
      "output": {
        "particle": "minecraft:dust",
        "config": {
          "color": {"const": [1.0, 0.55, 0.15]},
          "scale": {"const": 1.2}
        },
        "count": {"const": 1},
        "delta": {"const": [0.02, 0.02, 0.02]},
        "speed": {"const": 0.0},
        "visibility": "normal",
        "point_color": "ignore"
      }
    }
  ]
}
```

## 9. 语义校验清单

**Schema 通过只表示结构合法，不等于 Effect 语义有效或目标后端可编译。** JSON Schema 通过后，核心校验仍需检查：

1. Emitter ID 唯一，参数引用存在且类型匹配；
2. 默认值、keyframe、Schedule 和 Transform 数值有限且范围合法；minimum/maximum 只用于数值且顺序正确，integer 与离散值不做 linear；
3. 所有时间位于 Timeline 内，重复 tick 和无效区间被拒绝；
4. 粒子 ID 存在于目标版本清单，config 字段与该粒子匹配；
5. 特殊配置还要校验坐标/目标语义；Schema 1 中 `trail.target`、block 型 `vibration.destination.pos` 等位置只能是绝对坐标，局部/附着目标返回 `unsupported_local_particle_target`；动态绝对坐标也只有后端明确支持时才可编译；
6. `count` 为整数，`delta` 为 vec3，`point_color` 对目标粒子可用；
7. 每个 Generator/Modifier 的设置符合其专属规格；机器可读能力集只开放已实现类型，保留或未知类型返回稳定 `unsupported_*` 诊断；
8. Baked 目标没有未冻结的运行时绑定，Hybrid 的依赖图与后端组合能力完整；
9. 超预算时给出路径、测量值和严重级别，不静默删点；
10. 导入结果若为空、颜色全部丢失或采样数异常，必须明确警告。

错误应包含 JSON 路径，例如 `emitters[0].output.count`。警告与错误分开，构建失败时不得写出看似成功的完整产物。

## 10. EffectIR 草案

IR 不需要逐字使用 JSON 保存，它是核心内部的规范化语义：

| IR 概念 | 规范化内容 |
|---|---|
| EffectIR | 效果 ID、目标版本、时长、循环、参数类型、seed |
| EmitterIR | 稳定序号、Source、Schedule、Transform、Modifier、Output |
| BindingSet | 该 Emitter 引用的运行时参数及类型 |
| BackendAnalysis | 字段/发射点依赖图、`bakeable/runtime_required/unsupported` 分类与原因 |
| EvaluationInput | tick、实例变换、已校验参数、后端允许的有效 instance/编译 seed |
| EmissionSite | 世界/局部位置、粒子与配置、count、delta、speed、visibility、来源 ID、请求粒子计数 |
| EmissionFrame | 某 tick 的 EmissionSite 集合及预算统计 |
| Diagnostic | 严重级别、文档路径、稳定错误码、可读消息 |

预览与 Baked 对同一 EvaluationInput 应得到相同的规范化 EmissionFrame；wgpu 的随机展开、插值显示和原版客户端自身随机性不属于该相等断言。

IR 不规定函数文件数量、宏命令、scoreboard 或 storage；这些属于后端实现。

## 11. Legacy Matrix 迁移规则

> 0.5 桌面端实现了 `minecraft:dust` 的帧导入和拆层报告。会拒绝其他粒子，未移植 `burst`、广播控制或独立量化模式。`mc.py test engine --desktop` 在临时工程构建旧版 `boss_ring`，对照第 0、3、6、9 tick 的 128 个发射点。下文还包含未来兼容目标。

旧 `content/fx/*.json` 采用以下语义迁移，而不是把旧字段原样塞入新 Schema。旧字段缺省时先按下表补全：

| 旧字段 | 缺省/基础语义 |
|---|---|
| `cell` | 0.25 方块 |
| `origin` | `[0,0,0]` |
| `default.particle` | `minecraft:dust` |
| `default.config` | 先取 `{}`，再由旧编译器按有效粒子的 config 类型补 catalog 默认值 |
| `default.count` | 1 |
| `default.spread` | `[0,0,0]` |
| `default.speed` | 0 |
| `default.motion` | `[0,0,0]` |
| `default.force` | false，即 `visibility=normal` |
| `loop` | false |

迁移规则：

1. 每个非空旧 frame 转成一个 `points` Source + `once` Schedule，发射时刻为之前所有 frame 的 ticks 之和；空 frame 仍贡献时长；
2. 旧 `ticks` 只决定下一帧起点和总时长，不把该帧错误迁移成持续期间每 tick 重复发射；
3. `cells × cell` 转为局部方块坐标；EffectDocument 目前没有公共 Transform，因此把同一 `origin` 复制到每个迁移 Emitter 的 `translation`；
4. 先逐格计算旧编译器的有效粒子与基础 config，再按 `(particle, normalized_base_config, schedule)` 分组，不能只按粒子 ID：无第 5 元素时继承旧默认 config；只要有显式粒子覆盖，即使 ID 与默认粒子相同，也改用该粒子类型的 catalog 默认 config；
5. 颜色先规范化：`#RGB` 展开为 `#RRGGBB`，再转换为 RGBA 点颜色并补 `alpha=1`；只接受旧编译器实际支持的 3/6 位十六进制，4/5 位按迁移错误处理；无颜色格在 `point_color=replace` 下完整保留该组基础 config；
6. 旧编译器支持的颜色映射使用 `point_color=replace`；旧编译器本来会忽略的颜色为保持旧输出使用 `ignore`，同时产生“旧颜色未生效”的迁移警告，不得静默丢弃；
7. 旧 `motion` 非零时迁移为 `count=0`、`delta=motion`、`speed=1`；否则继承旧 `default.count`、`default.speed`，并令 `delta=default.spread`；`count=0` 不能用于禁用发射；
8. 旧 `force=true` 迁移为 `visibility=force`；
9. 循环沿用旧效果总时长；非循环结束后清理；
10. `burst` 迁移为独立的 **Burst Artifact**：只对旧第 1 帧求值并立即发射一次，不创建 Instance，不支持 pause/resume/kill/stats，也不等于完整非循环效果；需要参数或随机时必须使用编译时冻结值和 seed；
11. 旧 `play/stop/kill` 是对同 Effect 全部 marker 的广播，Legacy 适配器必须显式做 Effect 范围选择，再逐个执行新 pause/resume/kill；不能把单实例函数简单改名字后宣称等价。

迁移必须输出点数量、帧数量、拆分数和警告报告，并用旧编译器产物作对照。黄金对照不应直接比较命令字符串：粒子 ID、count、tick、visibility 等离散字段必须完全一致；旧编译器把颜色、坐标、delta、speed 量化到三位小数，因此这些数值默认使用绝对容差 `5e-4`。若确实需要逐字节文本对照，可启用独立的 legacy 精确量化模式，复现旧 `num/hex_rgb` 的三位输出；新 Schema 文档不默认采用旧量化。

最低黄金用例包括：`#RGB` 与 `#RRGGBB` 颜色、默认 dust 与显式同名 dust 覆盖、同帧有色/无色格、旧不支持颜色的粒子、count=0 motion、空帧、循环/非循环和独立 burst。没有这些对照测试前不能声称“完全兼容”。
