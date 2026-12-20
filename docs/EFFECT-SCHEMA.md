# EffectDocument 与 EffectIR · Schema 草案

> 2026-12-10 的完整模型草案。2026-12-20 已实现 [16 种生成器、独立点集、环形阵列、图案发射器、粒子生命周期、六种空间力场、11 种图层关键帧轨道、图层分组、整体变换、动画片段库与 20 种粒子输出](../README.md)，其他类型仍在规划中。
> 0.11 的命令上限、质量与距离分档保存在独立的 [预算配置](../schema/budget-v1.schema.json) 中，与效果文件同名，后缀 `.budget.json`。参见[归墟案例](../examples/QUALITY.md)。效果文档的 Schema 1 保持原样。
> 结构检查草案：`schema/effect-v1.schema.json`（JSON Schema 2020-12）。
> 这里的 Schema 1 属于新格式 `mc-particle-effect`，与 Legacy Matrix 的 `frames + cells` 不是同一格式。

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
