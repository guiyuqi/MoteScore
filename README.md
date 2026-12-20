# 星尘谱 · MoteScore

用图案和时间轴编排 Minecraft 原版粒子特效，预览后导出为 Java 版数据包。

**产品目标**是让不熟悉 Minecraft 底层命令的人，也能像使用专业特效软件一样，在三维视口中直接创作、编排、测试和发布自己的作品。

**Studio 0.31.0 开发预览版** · Minecraft Java 1.21.8 · Windows x64 优先 · Rust / egui / wgpu

[下载 0.13.0 稳定版](https://github.com/guiyuqi/MoteScore/releases/tag/v0.13.0) · [稳定分支 main](https://github.com/guiyuqi/MoteScore/tree/main) · [开发分支 dev](https://github.com/guiyuqi/MoteScore/tree/dev)

`dev` 上的 Studio 和编译器已更新到 0.31.0，旧作品可以直接打开。`main` 维护已发布的稳定版。

## 实战基础特效合集ⅩⅢ · 交刃

从首页「交刃 · 角色战场」打开「碎冰」。点剑士、右键锁定首领、按 2 出招。把第 22 刻的碎冰拖到第 18 刻，看看哪一次请求能消费霜印。时间轴同时保留成功、拒绝、状态变化和打断。保存录像后可冻结技能与输入，拖回首页复盘。

![交刃的角色选择、霜印状态和施法时间轴](docs/images/clash.png)

五组示例均有独立原始、顺序共享、公平调度三版。「围攻」八人同时命中，单刻粒子请求峰值从 256 降到 159。「凝霜」四环境的 18 条轨道事件和 2 次区域判定一致。

[上手与实测](examples/CLASH.md) · [双人接力](examples/clash/csplitf.trial.json) · [八人围攻](examples/clash/craidf.trial.json) · [正式游戏接入](docs/GAME-RUNTIME.md)

## 实战基础特效合集Ⅻ · 试剑

从「试剑 · 技能工作台」打开霜印，双击时间条查看飞行命中后的延迟判定。把完整技能拖入三维视口，可重复施放、设置物品或定时触发器，并导出正式数据包。星图工坊中的 `tduelf` 跟随四份工程技能，支持搜索、查看引用与锁定版本。

日常游玩建议导出单个技能组。星图工坊完整工程保留历代预计算函数，本次用 1500 MiB 的验证服加载时耗尽 Java 堆，临时提高到 3200 MiB 后通过。单独的试剑正式包在原配置下通过。

![试剑技能栏、八路施法点和事件时间轴](docs/images/trial.png)

八人论剑的单刻命令峰值从 204 降至 155。三种预算策略均保留 12 次区域命中。横斩、霜印、破阵分别通过了单技能、联合编排、自由施法的实机判定与事件对照。

[五组教程与实测](examples/TRIAL.md) · [论剑工程](examples/trial/tduelf.trial.json) · [触发器接入](docs/GAME-RUNTIME.md) · [发布](docs/PUBLISH.md)

## 实战基础特效合集Ⅺ · 乱战

首页点「乱战 · 自由施法 → 碎冰 → 动态智能」。拖到第 13 刻，看一名角色的曲刃如何引爆另一名角色施加的印记。再试「新建录制」，左键选施法者、右键选目标，按数字键出招，拖动角色走位。随时停下，回到触发前改一刀。

![围猎的三维自由施法与逐刻分配](docs/images/melee.png)

「围猎」六轮共 69 次施法，最多同时运行 10 个实例。动态调度把命令峰值从每刻 271 条降到 108 条，三版都保留 96 次命中和 6 次碎印。保存时同时生成工程与可重新计算核对的输入录像。

[五组示例与实机对照](examples/MELEE.md) · [围猎源文件](examples/melee/mhuntf.melee.json) · [游戏接入](docs/GAME-RUNTIME.md) · [Agent 预演](docs/MCP.md)

## 实战基础特效合集Ⅹ · 合击

打开「合击 · 联合编排」，试试「围攻」智能调度。点负载图第 16 刻，切换独立原始、顺序共享、智能调度三版，比较四路技能如何分配同一份预算。可把技能拖到时间轴，双击进入源技能编辑，再返回联合排练。

![围攻联合时间轴](docs/images/accord.png)

在 1.21.8 实测里，两路同款曲刃六轮的命令数差距由 306 条减至 6 条。破军同时运行八路攻击与首领预警，智能版相对独立版将命令峰值从 286 条降至 154 条，三版每遍均为 72 次区域检查、66 次命中。完整测量条件见[合击制作与复测](examples/ACCORD.md)。

[破军源文件](examples/accord/astormf.accord.json) · [运行时边界](docs/GAME-RUNTIME.md) · [MCP 联合预算](docs/MCP.md)

## 实战基础特效合集Ⅸ · 藏锋

打开「往期示例 → 藏锋 → 曲刃 → 动态调度」，选「画质优化」，把时间线拖到第 16 刻。左右画面共享镜头，试着调低每刻命令或颗数上限，观察弯折、命中闪光和余辉各保留多少。确认后点「应用到技能」，可一次撤销。

![同一刻的曲刃、两项预算和逐刻曲线](docs/images/qualitybench.png)

五种案例各有原始、静态优化、动态调度三个版本。八方交锋的八人六轮排练里，三版分别发送 14,424、6,780 和 8,238 条粒子命令，均完成 384 次判定、48 次命中。多技能可以合并导出，先为全体分配基本轮廓，再逐档增加细节。

[藏锋制作与对照](examples/VEIL.md) · [八人六轮真源](examples/veil/veightd.skill.json) · [共享预算命令](docs/GAME-RUNTIME.md) · [MCP 检查](docs/MCP.md)

## 实战基础特效合集Ⅷ · 掠影

首页点「往期示例 → 掠影 → 四式合练」，停在第 17 刻按 F6。横斩、上挑、回旋、交锋共用一套命中规则。要改笔触，回首页点「编辑横斩图案」，拖动端点、弓高、宽度和倾角。要改配色，在技能视觉轨中切换月白、朱砂、青碧、紫电，或关联工程的共享样式。

![轨迹造型与空间渐变](docs/images/trajectory.png)

「形状 → 参数轨迹」提供圆弧、飘带、光束、螺旋带、波形和多段样条。拖尾按实际移动距离补点，造型帧控制曲线弯折。新笔触优先占用单层点数预算。

![四式合练独立渲染](docs/images/shade.png)

[制作步骤与实机对照](examples/SHADE.md) · [四式合练真源](examples/shade/shfour.skill.json) · [工程样式](schema/style-v1.schema.json) · [样式轨道界面](docs/images/shadetrack.png)

## 实战基础特效合集Ⅶ · 淬锋

首页点「往期示例 → 淬锋 → 四相交锋」，停在第 17 刻按 F6。四个施法者使用同一条剑弧，分别配上金色火花、火焰、雪花和电光。想换一种搭配，选中「挥剑」轨道即可切换样式。

![四路同刻挥剑，使用程序材质独立渲染](docs/images/temper.png)

- 「编辑剑弧图案 → 粒子库」支持搜索、分类、收藏和本机样式。Java 1.21.8 的 114 项可查阅，20 种已完成输出与实机采样。[查看粒子面板](docs/images/palette.png)
- 图案、主轨和技能的独立渲染支持本地 PNG、客户端 JAR 及资源包叠加。工具包使用自绘程序材质，不分发客户端贴图。
- 在「测试发布」查看各类型命令和请求量、共享队列存活峰值。[五种演示、制作步骤与 Observer 实测](examples/TEMPER.md) · [格式](docs/EFFECT-SCHEMA.md) · [Agent 粒子库查询](docs/MCP.md)

## 实战基础特效合集Ⅵ · 破阵

首页打开「往期示例 → 破阵 → 交叉攻击」。在「调试」里选择第 2 路和「重复保护」，点「下一处断点」。第 20 刻会显示哪些目标刚受过攻击。切换施法者，检查同一目标在另一道剑气下的结果。

![四路攻击共享目标，时间轴逐个显示受击结果](docs/images/debug.png)

- [五种情况、制作步骤和实测记录](examples/BREACH.md) · [区域回调与计分板](docs/GAME-RUNTIME.md) · [区域文档格式](schema/skill-v1.schema.json)
- 在[「目标」视图](docs/images/targets.png)里拖动起点或终点。圆形、扇形、直线共用高度和冷却规则。关闭粒子反馈仍可检查判定。
- 把对应的 Observer `profile.zip` 拖进技能窗口，核对包版本、逐刻粒子请求和每个目标的结果。

## 实战基础特效合集Ⅴ · 霜印

在首页打开「往期示例 → 霜印」，选「正常命中」。下方各行共用一个播放头。点「范围判定」就能看见它从寒霜箭的命中刻起算。切到「移动目标」，命中从第 20 刻推迟到第 24 刻，破印也从第 30 刻移到第 34 刻。拖动条块会改变相对延时。

![霜印的统一技能时间轴](docs/images/skill.png)

- [五个样例与制作步骤](examples/SEAL.md) · [运行时接口](docs/GAME-RUNTIME.md) · [技能文档格式](schema/skill-v1.schema.json)
- 工程技能位于 `content/mcfx-skills/`。图案、纯视觉场景和飞行物可以跟随工程，也可以锁定版本或使用副本。发布会冻结所需素材。
- 使用 `mcfx skill examples/seal/icecast.skill.json --timeline` 检查每个片段的来源和命中上下文。游戏中可让技能自行判定碰撞，也可以由另外的数据包提供事件。演示默认不施加伤害。

## 实战基础特效合集Ⅳ · 连锁

从首页打开「连锁 → 涟漪」。在事件下方拖动水纹色条，调整第一圈出现的时间。改「间隔」即可拉开三圈的节奏。换到「跳雷」，双击一跳进入下一层，查看命中后怎样同时触发电花和下一次跳转。

![连锁编排、触发时序和负载](docs/images/chain.png)

[六个技能的制作与复测步骤](examples/CHAIN.md)涵盖完整 Pattern、场景、二次飞行、目标和施法者绑定，以及多实例预算。旧的「事件」保留单帧反馈与回调，新「编排」负责多刻效果。保护顺序与参数继承见[运行时接口](docs/GAME-RUNTIME.md)。

## 实战基础特效合集Ⅲ · 流矢

首页选择「流矢 → 追魂」。拖动黄色终点，让目标横向移动。把红色挡墙拉到靶前，点视口上方的事件跳到撞击时刻。按 F6 看纯粒子画面。底部青色柱是粒子指令，蓝色柱是分段检测。

![追魂的飞行轨迹、移动靶与挡墙](docs/images/flight.png)

[流矢制作与接入手册](examples/VOLLEY.md)包括六种单独技能、六路合练和 1、4、8、16 路耐久测试。`.flight.json` 可独立保存并嵌入事件 Pattern。`spawn` 用于安全排练，`live/N` 使用当前游戏世界。碰撞近似、回调上下文与成本口径见[运行时接口](docs/GAME-RUNTIME.md)。

## 实战基础特效合集Ⅱ · 追猎

首页点「追猎」，选「扇形横扫」。拖动黄色路线的终点，观察第 20 刻锁定时的蓝色轮廓与第 30 刻的判定。区域的尺寸同时控制预警、闪光和命中检测。也可以打开已有战斗，在实例下启用「空间锚定与目标」。

![拖动目标路线，观察预警锁定和命中预测](docs/images/hunt.png)

[追猎制作与接入手册](examples/HUNT.md)包含追踪落雷、扇形横扫、直线突刺、灵魂链接和守护光环。十实例合练的 Observer 双机位复测均记录到 6 次判定、4 次命中、2 次躲开，保障发射 96/96。使用 `spawn` 安全排练，用 `live/N` 绑定实战实体。伤害、阵营和治疗由数据包自行定义。

![十个实例同时运行的战斗模拟器](docs/images/hunt-arena.png)

## 实战基础特效合集

从「新建作品」直接进入落点编辑。选「开始跟做」可练习修改半径、移动命中时刻、检查并发与导出。顶部的制作、编排、测试和发布共用作品与播放头。「示例与教程」按实战基础、图案与动画、多轨编排、性能测试、追猎、流矢、连锁和霜印分类。

![工作区首页](docs/images/practice-home.png)

打开[七个基础效果及制作手册](examples/PRACTICE.md)。选择「测试 → 并发模拟 → 16」。每刻 100 条命令、每刻恢复 40 颗请求的实机对照中，开启每层 6 点轮廓保障后，整次停发从 38 次降到 0 次。两组都触发了 32 次回调。保障只覆盖预算分配，辨识度还需用目标场地和观察距离复核。

![相同预算下的十六处预警，辅助线连接已获配的采样点](docs/images/practice-guard.png)

完整工具仍在首页下方。单效果编辑器把生命周期和力场收进「运动」。多轨的「编排」包含排时间和摆位置，「测试」包含负载、并发和实机报告。

## 万象 · 星劫

在「示例与教程 → 性能测试」打开「万象 · 星劫」，把时间轴停在第 88 tick。切换原始、静态优化和动态调度三版，观察五个技能的画质变化。动态版按当前实例、关键时段和最近玩家距离分配额度。临时加入的独立施法也会参与同一份预算。

![星劫的五个实例和联合时间轴](docs/images/battle.png)

在「调度」把间隔改成 0，试试同时释放四个技能。原版 1.21.8 客户端广角逐刻回放中，默认五实例编排的队列淘汰从原始版的 227,313 颗降到静态和动态版的 0 颗。另一次动态版实时运行触及队列容量。条件、复测和约束见[制作与实机记录](examples/ECLIPSE.md)。

![调度参数、观察位置与并发预设](docs/images/battle-budget.png)

日常提示可以更简洁。打开「落点」，用一圈琥珀色粒子标出范围，第 32 tick 闪白。源文件为[单圈预警](examples/warning.mcfx.json)、[事件场景](examples/landing.scene.json)和[战斗预设](examples/landing.battle.json)。

![落点单圈预警](docs/images/landing.png)

## 万象 · 星裁

打开「万象 · 星裁 → 排时间 → 阶段」。点「手动启动」，在蓄力中把等级从 1 拉到 3，打开日冕，再点「释放」。重新启动后，在长矛落下前试一次「打断」。同一份场景里有三条可复现的路线。

| 入口 | 时长 | 游戏中的表现 |
|---|---:|---|
| `/function fxverdict:demo/normal` | 12 秒 | 蓄力一轮，第 168 刻触发冲击 |
| `/function fxverdict:demo/long` | 27 秒 | 蓄力六轮，第 468 刻触发冲击 |
| `/function fxverdict:demo/break` | 7.1 秒 | 第 78 刻打断，跳过冲击，碎晶散开 |

![星裁的阶段轨道、回调标记与手动控制](docs/images/verdict.png)

拖动阶段分界调整播放路径，双击打开编辑。事件可跟随编排标记，在空帧和距离剔除时仍然触发。各实例可以独立暂停、设置整数参数、跳转和清理。示例只记录回调，接入战斗时可填写工程中的函数 ID。

![编辑阶段、实例参数与事件回调](docs/images/stage-editor.png)

[制作和测试记录](examples/VERDICT.md) · [场景源文件](examples/verdict.scene.json) · [运行时接口](docs/GAME-RUNTIME.md) · [用 Agent 复核实播时刻](docs/MCP.md)

## 万象 · 星律

用三个 Pattern 编排九条轨道、十二个片段。打开「万象 · 星律」，在第 122 tick 看四颗巡天星核如何绕开中央悬心。拖动「天枢 · 启阵」的半径曲线，只改变地面星盘。双击片段进入源 Pattern，修改后返回原来的主轨位置，所有同源片段一起更新。

![星律第 122 tick，主轨和星盘半径曲线](docs/images/astral.png)

在空白处框选多个片段，按 Alt 拖动复制一组。在标尺上按 Shift 拖出循环区间，按 L 切换局部循环。查看[制作步骤、参数格式与三机位测量](examples/ASTRAL.md)。

![双击片段进入源 Pattern 编辑器](docs/images/pattern-source.png)

## 把 Pattern 排成一场演出

打开「跟做示例 · 天陨」，进入「排时间」。从右侧把「羽书」拖到第一行的轨道名，它会接在最后一段之后。拖到轨道中间可以指定出场时刻，重叠片段分行显示。右键轨道灯可以单独预览这一轨，再右键恢复之前的开关状态。

![从右侧选择 Pattern，在左下主轨拼接片段](docs/images/arrangement.png)

用 Ctrl + 滚轮在鼠标处缩放，按 Delete 移除选中的片段。原 Pattern 会保留，按 Ctrl + Z 可以撤销。轨道灯只影响预览，导出使用片段的「启用」状态。[查看操作表](docs/START-HERE.md#主轨操作)

## 双星陨 · 共鸣

在首页打开「双星陨 · 共鸣」。选中一条星翼，拖动色条让两翼同时出场。第 35 tick，地阵与星翼切换画质，为随后的双门留出空间。场景按原布局放大到 2.6 倍，保留单颗粉尘尺寸和采样点数。详见[制作步骤、实机数据与复现方法](examples/RESONANCE.md)。

![共鸣的事件组和分段画质时间轴](docs/images/resonance.png)

「看负载 → 实机」可以直接读取本地 Observer 的 `profile.zip`，并排检查两个版本的画面、粒子存活曲线与帧间隔。新采样需要另外配置本地 1.21.8 专用测试服和观察客户端。编排、预算、导出、读报告都能离线完成。

![双星陨在同一时刻的原稿与智能预算版](docs/images/twins-comparison.png)

*「双星陨」的同步对照。两边使用同一镜头和时钟，左侧为原稿，右侧为智能分配后的版本。画面来自编辑器的程序材质预览。*

## 第一次使用

在 MoteScore 中，一个单效果就是一个可复用的 **Pattern**。你可以先做一个圆环、一道符文或一颗坠星，再在场景主轨上安排出场时间、位置和重叠方式。导出后，一个 `spawn` 入口即可播放整段场景。

- **画第一个图案**。在首页选「从零跟做 · 光环」，按提示画出图案，再点「保存并放入场景」。
- **编排一场演出**。选「跟做示例 · 天陨」，在「排时间」拖动片段、切分或接续其他 Pattern。按 F6 查看叠加效果，Esc 返回编辑。
- **比较优化前后**。选「双星陨 · 从原稿开始」，点「预览智能分配」和「画面对照」。切换观察位置，检查密集处、尾迹与落地时刻，再决定是否应用。

[编辑器手册](docs/START-HERE.md) · [天陨编排练习](examples/SCENES.md) · [双星陨制作步骤与实测](examples/TWINS.md) · [单效果样例](examples/SHOWCASE.md)

## 只发布选中的场景

在星图工坊里点 `twins_smart` 旁的「发布」，勾选全量对比并预检。编辑器会收集六个引用效果，保留预算配置，省去八个未选场景和十一个未用效果。点击「导出游戏 ZIP」即可生成独立的数据包。工程里的三个对照稿都保留。

![发布前对比原工程和所选场景的堆用量、静态命令与依赖](docs/images/publication.png)

九场景示例工程包含 1,919,951 条静态命令。只发布「双星陨」智能版后保留 305,338 条，减少 84.1%。详见[发布操作、测量条件与 CLI 用法](docs/PUBLISH.md)。

## 从源码运行

使用支持 Rust 2024 edition 的稳定工具链。以下命令在仓库根目录执行。

```sh
cargo build --locked --release
cargo build --locked --release --manifest-path desktop/Cargo.toml --target-dir target
```

在 Windows 上打开 `target/release/mcfx-studio.exe`。同目录的 `mcfx.exe` 用于命令行和 MCP。编辑器需要图形驱动，命令行构建数据包无需图形环境、Minecraft 安装或 Python。

## 从命令行试做「双星陨」

```sh
# 先看原稿、错峰和智能方案的预测，不写入场景
cargo run --locked --release -- scene examples/twins.scene.json --smart

# 将已保存的智能版导出到专用目录，再核对生成物
cargo run --locked --release -- scene examples/twins_smart.scene.json --namespace fxsmart --out out/fxsmart
cargo run --locked --release -- scene examples/twins_smart.scene.json --namespace fxsmart --out out/fxsmart --check
```

把生成的 `out/fxsmart` 目录放入测试世界的 `datapacks`，执行 `/reload`，在空旷处执行 `/function fxsmart:spawn`。向后退约 8 格看全貌。游戏使用原版命令，数据包格式为 81。

| 版本 | 粒子命令峰值 / tick | 近景单人全程收包 | 预计单类存活峰值 |
|---|---:|---:|---:|
| [原稿](examples/twins.scene.json) | 5,184 | 227,764 | 25,471 |
| [仅错峰](examples/twins_shift.scene.json) | 3,096 | 227,764 | 24,597 |
| [智能分配](examples/twins_smart.scene.json) | 2,000 | 149,056 | 15,274 |

收包数来自隔离的 1.21.8 服务端测试。存活量来自引擎预测。智能版仍可能发生粒子挤出，实际画面和 FPS 需要在游戏客户端确认。

## 用 Agent 编辑工程

```sh
cargo run --locked --release -- mcp --project /path/to/project
```

MCP 服务经本地标准输入输出工作。默认只读，追加 `--write` 才会提供保存、构建和发布工具。Agent 与 Studio 共用已保存的工程文件。详见 [MCP 接入与权限](docs/MCP.md)。

## 开发和测试

```sh
cargo test --locked
cargo test --locked --manifest-path desktop/Cargo.toml
```

| 目录 | 内容 |
|---|---|
| [src](src) | 粒子求值、动画、场景预算、数据包编译、CLI 和 MCP |
| [desktop](desktop) | 桌面编辑器、三维视口、主轨和粒子预览 |
| [examples](examples) | 可编辑的效果、场景、预算配置与制作手册 |
| [schema](schema) · [data](data) | 文档格式和构建所需的版本、粒子信息 |
| [tests](tests) | 引擎、场景、工程和 MCP 回归测试 |

`workspace.py`、`tests/receiver.py` 和 `tests/load_probe.py` 用于开发工作区的跨工具集成与真服测试，依赖外部的 `mc-tools` 工具链和测试环境。源码仓库包含独立构建所需的示例和数据。手册中提到的 Windows 发行包、录屏、预编译数据包和完整示例工程属于发布产物。

[领域词汇](CONTEXT.md) · [架构](docs/ARCHITECTURE.md) · [效果与场景格式](docs/EFFECT-SCHEMA.md) · [游戏内运行时](docs/GAME-RUNTIME.md)
