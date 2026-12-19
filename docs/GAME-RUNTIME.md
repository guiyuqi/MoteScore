# 游戏内运行时与实例接口

适用于 Minecraft Java 1.21.8。按版本列出已经实现的功能，文末保留早期设计供参考。

## 0.17 交互式场景

[万象 · 星裁的三条演示与逐条命令](../examples/VERDICT.md)覆盖独立包和工程中的函数路径。编译器根据 [runtime](../src/scene/runtime.rs) 生成[交互式函数](../src/pack/interactive.rs)。省略 `runtime` 的旧场景沿用原来的分发流程。

- 主轨阶段以 0 开始，按 `start` 升序划分左闭右开区间。`next` 顺序进入下一段，`hold` 循环本段，`end` 清理实例。在 `release` 段之前可以执行释放或打断，也可以指定段名直接跳转。
- `manual` 从第一段启动。`spawn` 使用保存的默认入口。`demo/<名称>` 根据实播时钟设置参数，并在预定时刻跳转。手动控制跳转后不会继续执行演示脚本。
- 每个实例使用 `.t` 记录累计实播时间，`.pos` 指向下一主轨时刻，`.at` 记录本次发射与回调使用的时刻。暂停冻结时钟，已发射的粒子由客户端自然清理。
- 参数按实例保存。`when` 使用闭区间判断 Clip 本轮是否发射。游戏内设置超出声明范围的值会被忽略。原有自动化仍然预先编译进帧。
- 事件回调可跟随主轨编排事件或固定时刻。每次经过该时刻都会触发一次，包括有意循环或回放。回调在发射后按列表顺序执行，`@s` 为当前实例。回调可以读取实例参数。回调函数由项目作者提供，请避免递归分发。
- 编译报告的 `runtime.demos` 对有限演示逐刻计算。主轨的静态预算包含全部条件片段和分支，无法给出无限等待时长。Observer 采样使用有限演示，导回时按实播轨迹定位。

## 0.13 场景预算

[智能分配](../src/planning.rs)在编译前试算。Studio 需先「应用方案」再导出，CLI 可直接使用 `scene --smart --namespace … --out …`。预算限制用于排期和画质建议，超出时保留提示。每次调用 `spawn` 只建立一个场景实例。`instances` 用于多实例同刻压力预测，游戏运行时没有全局动态限流。`lane` 是编辑器布局信息。

启用场景距离分档时，没有启用独立距离策略的片段获得 12、20、28 格分档。游戏按每个运动原点与最近玩家的距离选档。模拟器的 P 点只参与分析，无法改变游戏中实际玩家的位置。多人同场值表示按最近者选择的发射成本，不能直接乘人数当成实际网络流量。每个主轨片段共享同一时钟，时间交叠时各自发射。见[双星陨真服收包测量](../examples/TWINS.md)。

同一工程有多个场景时，编译器按完整帧的命令内容做哈希，相同帧共用 `mcfx/scenes/_frames/` 下的函数。片段仍在各自变换后的原点调用它。每个场景事件先清零共享的 `#sent` 临时标志，顺序执行本事件的片段后，按标志更新自身的 `.frames`。每个场景的暂停、实例标签和计时目标独立。共享只减少加载量，不减少实际发射量。

## 0.12 场景实例

[场景编译器](../src/pack/sequence.rs)把多条轨道的发射时刻合并为一棵时间分发树，相同发射帧按内容去重。一次 `spawn` 创建一个 marker。所有轨道共享实例时钟和暂停状态，`.frames` 在这个 tick 至少一轨进入发射帧时增加一次。绑定已有实体用 `attach`，解除用 `detach`。独立包沿用 `<命名空间>:spawn` 等入口，工程内场景用 `<命名空间>:mcfx/scenes/<场景 ID>/spawn`。同一场景内的轨道没有额外的实例编号。已经发出的粒子会继续自然消失。

启用距离分档时，每个片段按应用源路径和场景变换后的发射原点选档。编译前用近景负载检查每 tick 的峰值。`scene --auto` 在构建前按允许区间改动出场安排，游戏按生成的固定时序运行。用户可以在 Studio 预览建议、应用排布、另存和撤销。跨实例的实时配额仍在规划中。

[天陨复现和网络测量](../examples/SCENES.md)包含两个独立包的命令以及 1.21.8 观察者对照。测试覆盖场景暂停、恢复、结束、主动清理、峰值时刻和全程包数。绑定朝向和多人客户端观感没有在本轮验证。

## 0.11 单实例部署与距离分档

- [预算配置](../schema/budget-v1.schema.json)默认仅分析。启用 `enforce` 后按单实例、单 tick 的粒子命令与请求数上限预生成各档。近景按图层权重和组大小分配点位。中、远景逐级取子集。输出顺序与原帧一致。使用 `--check` 可验证部署参数及产物。
- 每个发射时刻先计算路径偏移，再使用 `@a[distance=..半径]` 从近到远依次检查，命中就返回相应帧。超距和无人时跳过发射，外层时钟保持运行。`force` 照常参与抽稀与分档。单个实例的所有观众共用最近玩家的档位。
- 启用分档后，短计分项前缀下的 `.lod` 记录上次分档结果（近 3、中 2、远 1、剔除 0），`.out` 累计同维度有人但超距的次数，`.none` 累计同维度无人的次数。`.frames` 只在实际进入粒子帧时增加。编译期已全部舍弃的帧不进入分档。未发射时不会自动补播。
- [四实例实测与边界](../examples/QUALITY.md)说明错峰使用方式。当前未实现跨实例共享配额、自动调度或 spawn 限流。下文第 8 节保留长期候选方案。

## 0.3 引入的基础实例

独立包用 `fxwisp:attach` 等函数，工程用 `<namespace>:mcfx/<id>/attach`。工程下各效果以命名空间和 ID 的 SHA-256 前 8 个十六进制字符加前缀 m 构造短计分项前缀，项目内检查冲突。每个效果的映射、统计和源码哈希写入生成目录的 mcfx-manifest.json。不同包应使用不同命名空间。

- spawn 创建固定 marker。attach 直接使用调用实体充当实例，每个实体每种效果一个绑定，已有绑定返回原 ID。两个模式共享逻辑时钟。detach 按执行实体解绑，kill 按编号清理，只有自身生成的固定 marker 会被移除。暂停保留状态。清理前应保证目标已加载。
- dispatch 在实例当前位置执行 tick，沿路径按发射时刻添加相对 positioned，再调用局部粒子帧。同一帧可在不同位置复用。每个效果仍有逐 tick 的选择器和分支判断开销，帧体去重减少的是存储量。路径和局部点均按 6 位小数分别写入指令。
- 已测 1.21.8 临时世界内静态 marker、同一盔甲架双效果及外来 marker 解绑。未测玩家重生、断线重连、跨维度和实际客户端观感。已发出的原版粒子不能绑定回宿主，运动的是后续发射位置。

## 1. 两种运行时不能混淆

- **App 运行时**：Rust 桌面程序，负责编辑、近似预览、编译与打包；
- **游戏内运行时**：数据包中的函数、计分状态、实体和 storage，负责实际播放。

最终数据包只能使用原版能力。模组可用于开发期测试设施，但不能成为播放依赖。

## 2. 三种执行方式与独立 Burst

| 方式 | 效果数据 | 适用内容 | 主要代价 |
|---|---|---|---|
| Baked | 展开为帧函数 | 固定几何、固定配置、时间关键帧 | 文件和命令数量随内容增长 |
| Runtime | 数据 + 通用解释器 | 运行时参数、动态变换、跟随 | 宏/data/函数调用成本，调试更复杂 |
| Hybrid | 同一 IR 的能力驱动拆分 | 依赖关系允许拆分的静态与动态部分 | 依赖分析和一致性测试更复杂 |

Baked 是第一条验证链路和长期保底后端，不是“最终只做导出器”。Runtime 是否适合某类效果必须由测量决定，不能假设数据驱动一定更快。

**Burst Artifact** 是独立一次性产物：对 tick 0 求值并立即发射，不创建 Instance，因此不支持 pause/resume/kill/stats。它需要固定或显式冻结的参数与 seed；Legacy `burst` 只迁移旧第 1 帧，不等于完整非循环效果。

## 3. 后端支持规则

### Baked

- 支持固定值和可预先求值的时间关键帧；
- 可包含轻量实例播放器，以保留 spawn、pause/resume、loop 和 kill；
- 遇到未冻结的运行时参数必须拒绝；
- 用户显式选择“冻结参数”并确认冻结值时，才允许生成专用**编译变体**；
- manifest 记录 `frozen_parameters`、实际值、编译 seed 和可接受运行时输入；冻结参数不再属于该变体的可修改参数；
- 已展开随机结果的 Baked 变体固定其编译 seed，不能接受任意 instance seed 覆盖；
- 不能因为后端不支持而静默丢 Emitter、颜色或发射时刻。

### Runtime

- 效果定义与实例状态分离；
- 同一效果可同时存在多个实例，参数和时间互不串扰；
- 对动态值的支持范围按探针逐项登记；
- 无法表达的粒子配置应在编译期拒绝，而不是把任意 SNBT 注入命令。

### Hybrid

- 对 IR 做**依赖图和发射点级能力分析**，不是把任意 Emitter/Value 独立切开；
- 动态 Source 的数量/半径会改变 EmissionSite 数量、位置和身份，动态 Transform 会影响相关位置；这些发射链必须整体由动态后端处理，或在无法组合时拒绝；
- 静态 Output 不能脱离动态位置另行发射，也不能与动态部分重复发射；
- 只有依赖关系和后端组合能力都允许时，某个字段或片段才可独立烘焙；
- 静态与动态部分共享实例时间、变换和生命周期；产物逐项说明 `bakeable/runtime_required/unsupported` 及原因。

## 4. 逻辑接口

以下是领域操作，不是已经确定的 `/function` 名称：

| 操作 | 输入与语义 |
|---|---|
| `spawn` | 指定 Effect、世界参考、可选参数和 seed；分配唯一 InstanceHandle，先登记 pending，应用后进入 playing；输入范围受后端能力限制 |
| `pause` | 冻结指定 Instance 的逻辑时间与发射，保留实例和参数 |
| `resume` | 从暂停的逻辑 tick 继续，不重播已过去的时间 |
| `attach` | 把 Instance 绑定到实体或固定参考，应用定义的偏移和跟随方式；受后端能力限制 |
| `set_param` | 对已声明且后端可变的 RuntimeParameter 写入类型正确的值；未声明、已冻结或不可变名称返回稳定错误 |
| `kill` | 在控制操作生效后停止并清理指定 Instance；不能回滚此前已经发生的发射；重复 kill 安全无效果 |
| `stats` | 返回/展示活跃实例、发射命令、请求粒子、拒绝、剔除和预算丢弃统计 |

### 为什么不把 `stop` 作为新核心操作

`stop` 在旧工具里实际表示暂停，在其他工具里常表示终止。新核心使用 `pause/resume/kill`。

Legacy `play/stop/kill` 是对同 Effect 全部 marker 的**广播**，而新核心操作默认针对一个 Instance。Legacy 适配器必须显式选择该 Effect 的全部存活 Instance，再逐个 pause/resume/kill；不能只改函数名后宣称语义等价。

### 实例身份

- 每次 spawn 都获得独立 InstanceHandle，不能用“最近的同名 marker”代替；
- 完整 InstanceHandle 永不复用；若底层资源槽复用，句柄必须包含递增 generation；
- 清理后的旧句柄不能操作复用槽位中的新实例，应返回 `stale_instance` 或等价稳定诊断；
- 对同一 Effect 的批量控制是显式选择功能，不应成为唯一控制方式；
- 具体 ID、generation、scoreboard、实体 NBT 或 storage 布局属于实现，待探针决定。

### 后端能力必须显式可见

统一逻辑接口不表示每种后端都支持所有输入。编译 manifest 和机器可读能力集应声明：

- 可运行时修改的参数、冻结参数及其值；
- 是否允许 instance seed 覆盖；
- 支持哪些实例变换分量与 Attachment；
- 支持的预算/剔除策略；
- 已实现的 Generator、Modifier、粒子配置及其诊断代码；
- 不支持的组合必须返回 `unsupported_*` 类稳定错误，不能静默忽略。

第一条 Baked 切片只承诺经测试的固定位置播放、pause/resume、loop 和 kill；动态 rotation/scale、seed 覆盖、attach 和参数修改不能从“接口名字存在”推导为“Baked 已支持”。

## 5. 生命周期与同 tick 顺序

```text
                 pause                  resume
pending → playing ───────→ paused ─────────────────→ playing
   │          │                │                       │
   │          │                └────── kill ───────────┤
   │          ├─ 非循环自然结束 → ended/cleaned         │
   └──────────┴──────────────── kill ──────────────────┤
                                                      ▼
                                               已清理/旧句柄失效
```

每个游戏 tick 的逻辑阶段为：

1. **Control Phase**：按调用先后顺序应用 spawn/pause/resume/attach/set_param/kill；
2. **Emission Phase**：按定义好的稳定顺序推进并发射活跃实例；
3. **Cleanup Phase**：处理自然结束和需要延迟释放的资源。

候选规则：

- **Emission Phase 开始是唯一截止点**：截止前已入队的操作在本 tick 的 Control Phase 按调用顺序执行；Control 中产生的后续操作追加到当前队列末尾并继续按序处理；
- 截止点及此后到达的操作一律进入下一 tick，不存在“Control 已结束但 Emission 未开始”的未定义空隙；
- spawn 的首次发射不早于其控制操作生效后的下一个 Emission Phase；在 Emission Phase 中请求 spawn 不会补进当前帧；
- pause/kill 不能撤销本 tick 已经发生的发射，只能阻止其生效后的发射；
- 同一实例多个控制操作按调用顺序应用，例如“本 tick 先 pause 再 resume”与相反顺序可以有不同结果；
- tick 0 是首个可发射时刻；playing 每 tick 推进一次，paused 不推进；
- loop 在 duration 处回到 tick 0；非循环在 duration 处结束并清理；
- set_param 在 pending/playing/paused 都可排队，但只接受后端可变参数；它从生效后的下一次求值开始使用，paused 时要到 resume 后才有新发射；
- kill 必须清理实体、scoreboard、storage 引用和 Attachment 状态，不能只停止发射。

这些阶段是待实现验证的语义候选。真服边界测试必须覆盖 dispatch 前、dispatch 后、pending kill、同 tick pause/resume 和旧句柄复用尝试。

## 6. 参数与随机性

- Effect 声明参数名称、类型、默认值和约束；
- 对支持运行时参数的后端，spawn 未提供参数时使用默认值；Baked 冻结变体只使用 manifest 中的冻结值；
- set_param 只修改指定 Instance 中后端声明为可变的参数，不改 Effect 定义、冻结变体或其他 Instance；
- Baked、Runtime、Hybrid 只有在相同冻结参数、相同有效 seed 和相同求值时刻下，才要求规范化 EmissionFrame 一致；
- 随机源由 effect seed、后端允许时的 instance seed、稳定 Emitter 和 EmissionSite 键派生；
- 动态 Source 改变点数时，只保证同一 EvaluationInput 下的结果确定，不承诺新建/消失的点跨时刻拥有永久粒子身份；
- 预览缓存键必须包含 seed；修改 seed 后不能只换颜色而保留旧位置缓存。

原版客户端自身对粒子寿命、散布等行为的随机性不由本引擎完全控制，因此“一致”指发射命令语义，不保证每颗客户端粒子的逐帧轨迹一致。

## 7. Attachment 草案

Attachment 至少区分：

- 固定世界位置；
- 跟随实体位置；
- 是否跟随实体旋转；
- Effect 局部 origin/rotation/scale 与跟随偏移的组合顺序。

第一版优先保证固定位置和实体位置跟随。**跟随旋转、目标跨维度、目标死亡、目标位于未加载区块等行为必须经真服探针后冻结。**

候选默认规则：附着目标永久失效时 kill Instance，避免留下不可见泄漏；是否需要 pause 或 detach 策略，在出现真实内容需求后增加，不提前扩大接口。

## 8. 调度、剔除与预算（长期候选）

预算和剔除由独立的 **Compile/Deploy Configuration** 拥有，不属于 EffectDocument Schema 1，也不得通过 `additionalProperties:false` 的私加字段塞入效果文档。该配置的概念接口必须包含：

- `budget.mode = report_only | enforce` 及 namespace 级命令/粒子/实例上限；
- 按 Effect ID 设置的 `culling.enabled` 与 `culling.max_distance`；
- 初版 spawn 不逐实例覆盖 culling，避免同一编译变体出现未记录的空间语义。

配置文件的最终保存格式仍未冻结，但 App/CLI 必须共享同一配置输入，manifest 记录有效值。

### 8.1 逻辑时间与剔除

Instance 的逻辑时间与是否实际发射分开：剔除或预算丢弃时逻辑时间仍前进，重新可见或预算恢复时不补播旧帧。

初版距离剔除候选规则：

- 参考点是 Attachment 和 Instance Transform 求值后的 **Instance 世界原点**，不是逐个 EmissionSite；
- 只考虑同维度玩家，使用该 Instance 原点到最近玩家实体位置的三维距离；
- 同维度无玩家时视为剔除；
- normal/force 都执行相同引擎剔除；force 只影响游戏粒子可见投递，不绕过预算或剔除；
- 大型效果可能因原点剔除而丢失边缘可见部分，因此必须允许通过编译/部署配置对指定效果关闭距离剔除；
- stats 分别记录 `distance_culled` 与 `no_player_culled`。

### 8.2 预算作用域与竞争顺序

初版候选采用**每个服务端、每个目标 namespace、每游戏 tick** 的发射预算，避免不同数据包 namespace 互相消耗未知规则。Effect/Instance 专属配额后续按需增加。

预算竞争顺序必须稳定：Instance 的 spawn 顺序 → Emitter 的 IR 稳定顺序 → EmissionSite 求值顺序。物理实现必须通过测试证明这一顺序；无法做到时不得宣称预算结果确定。

### 8.3 原子丢弃与实例准入

- 强制预算启用时，默认溢出策略为 **drop**，以一个 EmissionSite 为原子：要么完整发射，要么完整丢弃；
- 当前预算路径固定 **一 Site = 一条实际命令**：命令预算每发射一个 Site 收 1，粒子预算按该 Site 的请求粒子数收取；当前版本不允许合并/拆分 Site。未来 EmissionGroup 优化必须另立计费和原子性规格；
- 预算不足时允许一个 Instance/Emitter 帧只发射稳定顺序中的前缀，但必须记录部分帧统计；不得自动改小 count 或随机删点；
- 不累积“待发射债务”；defer、补帧、密度削减只能是后续显式策略；
- 每个被丢弃 Site 累加 `dropped_sites` 和其请求粒子数，逻辑时间继续前进；
- 活跃实例数采用 namespace 级上限；超限时新的 spawn 失败，不创建活跃实例、不替换旧实例，并记录 `spawn_rejected`；
- 实例数、命令数和请求粒子数分别限额，不能用其中一个指标代替其他指标。

每个 EmissionSite 的请求粒子计数为 `count > 0 ? count : 1`：`count=0` 仍请求一颗带特殊 delta/speed 语义的粒子，不能按 0 计入预算或用于禁用发射。count>0 时 delta 是散布；count=0 时 delta 是方向、speed 是倍率。预算、预览和 manifest 共用这一口径。

force 发射计入命令和请求粒子总预算，同时单列 `force_sites/force_requested_particles`。初始 **report-only** 阶段只报告测量值和超额警告，不执行 drop；只有显式启用强制预算后才按上述规则丢弃。默认阈值必须在基准测试后确定。

## 9. 物理布局尚不冻结

以下内容必须通过最小真服探针比较后再写正式规格：

1. storage 中效果定义和实例数据的组织；
2. 宏函数选择粒子、位置、配置和函数的成本；
3. marker/scoreboard 的 InstanceHandle 与 generation 方案；
4. attach 的目标解析、失效和卸载行为；
5. Control/Emission/Cleanup 阶段与稳定预算顺序的实现；
6. 循环、暂停、kill 和旧句柄的边界 tick；
7. 参数在控制阶段生效后，实际求值是否只发生一次且没有陈旧副本。

不得把现有 `ws.fx.t`、`ws_fx_*` 或“最近 marker”直接当作新引擎通用方案。所有生成标识必须按目标 namespace 隔离，避免不同包和不同效果互相操作。

## 10. 产物、统计与部署

每次编译应输出：

- 数据包函数和必要的运行时定义；
- 可选资源包部分；
- manifest：目标版本、Schema 版本、运行时版本、输入哈希、输出文件清单、后端能力、冻结参数和有效 seed；
- 效果统计与预算警告；
- 明确的接入说明，不擅自覆盖项目手写 load/tick。

统计不能只给动态效果一个伪精确数字，应区分：

| 统计类型 | 含义 |
|---|---|
| `static_exact` | 固定 Source/Output 可精确得到的 Site、命令和请求粒子数 |
| `default_estimate` | 使用默认参数和默认 seed 的估算，必须标注不是运行时保证 |
| `declared_max` | 由参数上下限推导的上限；无法推导时标 unbounded，不编造上限 |
| `runtime_observed` | 真服运行时实际观测的发射、拒绝、剔除和丢弃数量 |

生成产物只能从真源重建。`--check` 需要发现“真源已改但产物未重建”和“删除效果后遗留孤儿文件”。

## 11. 验证矩阵

| 层 | 必须证明的内容 |
|---|---|
| Schema | 合法文档通过；未知字段、错误类型、坏时间、错误 rgb/rgba 和参数引用会失败 |
| Core | 同输入求值确定；整数 step、Transform/delta、Schedule、loop、seed 有边界测试 |
| Golden | App/CLI 产物一致；Legacy 对照可解释；删除后无孤儿产物 |
| 真服语法 | 所有粒子配置和宏形式被 1.21.8 接受，负向用例也能被抓到 |
| 真服行为 | 两实例独立、控制阶段顺序、旧句柄失效、暂停不推进、恢复不重播、kill 无残留 |
| 预算 | spawn 拒绝、Site 原子丢弃、稳定顺序、force 统计和动态统计口径均有测试 |
| 性能 | 分别记录函数/data/宏成本、MSPT、命令和粒子规模，不只看“能运行” |
| 人眼 | 用户在真实客户端确认颜色、密度、速度和可见距离 |

只有真服实际执行过的项目才能标“已验证”。0.1 的真服覆盖范围见 工作区进展记录 `PROGRESS.md`。

## 12. 第一批探针的验收问题

在完整 GUI 之前，最小探针应回答：

1. 一个固定环形 Baked 效果能否在 tick 0 发射，并正确 loop/pause/resume/kill？
2. 在支持动态参数的后端，两个同 Effect 实例是否能独立暂停、修改参数和清理？Baked 冻结变体是否会明确拒绝这些修改？
3. 动态修改一个数值参数需要多少宏/data/函数操作？
4. Runtime 与 Baked 在相同 EmissionSite 数量下的服务端成本差异如何？
5. 附着目标死亡或卸载后是否残留实体、分数或 storage？
6. 预算溢出时能否按 Site 原子丢弃，保留统计且不打乱定义好的顺序？
7. dispatch 前后的控制操作、pending kill 和旧 InstanceHandle 是否符合生命周期规则？

这些问题未回答前，不冻结 Runtime storage，不承诺 Hybrid 性能优于 Baked。
