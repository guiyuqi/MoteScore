# 星尘谱 · MoteScore

用图案和时间轴编排 Minecraft 原版粒子特效，预览后导出为 Java 版数据包。

**产品目标**是让不熟悉 Minecraft 底层命令的人，也能像使用专业特效软件一样，在三维视口中直接创作、编排、测试和发布自己的作品。

**Studio 0.78.0 开发预览版** · Minecraft Java 1.21.8 · Windows x64 优先 · Rust / egui / wgpu

[下载 0.13.0 稳定版](https://github.com/guiyuqi/MoteScore/releases/tag/v0.13.0) · [稳定分支 main](https://github.com/guiyuqi/MoteScore/tree/main) · [开发分支 dev](https://github.com/guiyuqi/MoteScore/tree/dev)

本地开发版 Studio 和编译器已更新到 0.78.0，旧作品可以直接打开。`main` 维护已发布的稳定版。

[服务端内存页诊断与标记对照](docs/PAGES.md) · [艺术创作版本验收标准](docs/ART-ACCEPTANCE.md)

## 0.78 · 共享动作与空间风场

打开「同起同落」，把第 102 刻的标记拖到第 112 刻，观察三株草如何同时改节奏。再切到「风过草低」，这一次，风先吹到最左边的草梢。选「借风而去」，看一小簇絮在风力达到阈值后离开。

「墨境 · 芦雪」将一条动作分给三茎、两叶、三穗和一簇白絮。用「一穗」练习更简洁的构图。旧作「风竹」提供原版、提取共享动作和加入空间风场三个版本。共享动作、单笔修正和风场路径可以在时间轴上分别修改。Agent 也能试算动作并交回 Studio 预览。

[动作编辑](docs/MOTION.md) · [八件作品](examples/SNOW78.md) · [芦雪原版与光影](dist/studies/snow78/gallery/index.html) · [MCP 动作编辑](docs/MCP.md) · [安装独立画廊](docs/DISTRIBUTION.md)

「芦雪」与三个风竹版本每刻最多 45 条、全程 9,138 条。「一穗」每刻最多 12 条、全程 2,022 条。原版 32 轮实时播放均未触发间隔或长帧告警。「芦雪」实测同时在场最多 501 颗，超过预算 488。[八件作品的实测峰值和余量试算](examples/SNOW78.md) · [0.78 实机与宿主记录](docs/playback-0780.json)

## 0.77.1 · 播放稳定性与运行环境隔离

在独立世界和专用客户端中对照本地空场、零粒子计时、只收包、回放和正常播放。每次换配置都启动新的双端 JVM。Studio 的预算页可读取逐轮记录，预热与中断试验单列。详细步骤见[运行环境对照](docs/ISOLATION.md)。

## 0.77 · 笔触关联与柔性动画

打开「一枝三叶」，点「形状 → 书写笔 → 编辑已有 → 关联」。把金色叶柄拖到枝条上，按住 Alt 再拖出一片叶。拖薄荷色笔梢让枝条弯曲，双击副本回到母版修改叶形。

「墨境 · 风竹」第 142 和 164 刻各有一片金叶离枝。「墨境 · 一枝」把同样的动作压到每刻最多 12 条粒子命令。风柳三版依次展示原稿、仅弯枝、叶随枝动，三版每刻最多 45 条命令，全片各 9,138 条。

[关联与离枝](docs/FLEX.md) · [八件作品的制作步骤](examples/REED77.md) · [原版与光影对照](dist/studies/reed77/gallery/index.html) · [MCP 定向复测](docs/MCP.md) · [便携包与独立画廊](docs/DISTRIBUTION.md) · [0.77 实测与告警](docs/playback-0770.json) · [0.76 播放记录](docs/playback-0760.json)

## 0.76 · 分段视觉保真与自适应预算

从「徐行」开始，在「形状 → 书写笔 → 编辑已有 → 补笔 → 分段」里拖出一段慢笔。选择「细节」后试算，对照平均缺口和最长断口。切到「折返」观察转弯，再用「借墨有度」查看两条线如何共享有限的点数。

打开「墨境 · 风柳」与「墨境 · 柳梢」，看第 143 刻金叶离枝和第 164 刻枝条回摆。用「点睛 · 守形、匀锋、行笔」比较相同 4,546 条粒子命令下的三种调配方式。性能面板可以读入 Observer 的同包复测和停顿窗口，Agent 也能建立候选并对比实测回执。

[分段操作](docs/SEGMENTS.md) · [从空白重做八件作品](examples/WILLOW76.md) · [实机自动优化](docs/MCP.md) · [0.75.1 停顿与基线](docs/PULSE.md) · [上版完整告警](docs/playback-0750.json)

## 0.75 · 关键轮廓保护与视觉连续性

从首页打开「一线不断」，在「形状 → 书写笔 → 编辑已有 → 补笔 → 连续」看第 96 刻。点击时间轴的色块，定位到出问题的镜头，试修后拖动划屏分界线。用「双翼齐展」练习把粒子留给更重要的一翼，用「断墨留白」保留有意的断笔。

打开「墨境 · 纸鸢」和「墨境 · 牵丝」比较翻身时的翼尖，再打开「点睛」三版对照。先看近景第 250 和 258 刻，再检查上下尾线的相邻帧。三版每刻最多 42 条命令，全程都是 4,546 条。Agent 可以自动试算并筛选候选，作者在 Studio 内决定是否应用。

[操作手册](docs/CONTINUITY.md) · [从空白重做八件作品](examples/KITE75.md) · [Agent 自动优化](docs/MCP.md) · [Observer 后台异常留档](docs/JOBS.md) · [播放记录](docs/playback-0750.json)

## 0.74 · 屏幕空间保真与智能补笔

打开「墨境 · 跃鲤」，将播放头停在第 164 刻，选中「金线长尾」。在「形状 → 书写笔 → 编辑已有 → 补笔」的「检查」里点「看这一段」。换到近景，在断线区域框选一段，点「试算」。先看尾鳍是否连起来，再看让出粒子的笔触。点「应用」后仍可用 Ctrl+Z 一次撤销。

第一次尝试可以从「断线重连」开始，接着用「疾笔留形」试时间范围，用「主次分明」练习跨层借点。完整版和简约版都能从空白造型重做。三版「点睛」保持单刻峰值 42 和全程 4,546 条粒子命令。想交给 Agent 试几个方案时，复制当前草稿，要求返回相同镜头、相同时刻和相同预算的候选。

[屏幕补笔操作](docs/SCREEN.md) · [八件作品制作步骤](examples/LEAP74.md) · [计算方法与限制](docs/SCREEN-ENGINE.md) · [MCP 协作流程](docs/MCP.md) · [实机记录](docs/playback-0740.json)

![跃鲤的屏幕补笔工作台](docs/images/leap74.png)

## 0.73.1 · 网络传输与客户端收包

在「性能预算 → Observer · 网络传输与收包」查看旧版告警，放大第 133 刻附近的记录。可在同一客户端上分别连接 WSL 和 Windows 预览服，核对每一刻的粒子数量、服务端写入、网络回调和游戏线程处理间隔。六轮新对照未复现旧停顿。

[读数与边界](docs/TRANSPORT.md) · [双端收据和旧告警](docs/playback-0731.json)

## 0.73 · 轮廓保真与时空联合采样

打开「墨境 · 回锋」，选择「水墨飞白」，停在第 164 刻。在「书写笔 → 编辑已有 → 节奏」里切换机位，查看哪段笔迹在转弯时断开。按 F6 进入「笔迹检查」，用「原排程对照」回放同一个动作。「一划」只留下简练的线条，适合观察余辉如何接住下一笔。

「点睛」的三版尾鳍对照都锁在每刻 42 点、全程 4,546 条粒子命令。试着交给 Agent 比较随势、四点保底和衡锋，让它指出哪一刻让出了点、哪一刻借到了点。可以直接用 Studio 里的未保存草稿，先预览再采纳，按一次 Ctrl+Z 就能撤销。

[四视角热图与借点操作](docs/CONTOUR.md) · [从空白工程重做八件作品](examples/EDGE73.md) · [轮廓算法与边界](docs/CONTOUR-ENGINE.md) · [和 Agent 一起试画](docs/MCP.md) · [播放记录](docs/playback-0730.json)

![回锋的笔触与节奏检查](docs/images/edge73.png)

## 0.72 · 自适应发射与运动连续性

打开「发射节奏」里的「一线疾行」，按 F6 进入「笔迹检查」，打开「原排程对照」。在第 100 刻附近慢放，左侧每三刻一批，右侧把同一批点分到相邻时刻。按 Esc 回到「书写笔」的「节奏」页，沿线拖出一段需要保留的轮廓。

用「墨境 · 燕回」和「墨境 · 一掠」比较同一个俯冲动作的两种密度。再打开「点睛节奏」的三版鱼，在第 254 刻比较原排程、匀时和随势。三件作品都是单刻最多 42 条、全程 4,546 条粒子命令。

[节奏与保护段](docs/CADENCE.md) · [从空白重做八件作品](examples/SWIFT72.md) · [编译与分析](docs/CADENCE-ENGINE.md) · [播放记录](docs/playback-0720.json)

![燕回左翼的笔触和发射节奏](docs/images/swift72.png)

## 0.71 · 让相邻几刻的彩尘连成一笔

先打开「时域采样 → 连点成线」，将播放头停在第 102 刻。按 F6，打开「笔迹检查 → 固定对照」，看原来反复打在同一处的点，怎样填进两点之间。按 Esc 回到「书写笔 → 采样」，沿线拖出一段留白，观察它与普通缺口的区别。

[视口操作与对照](docs/TEMPORAL.md) · [行云与一缕、幽兰、练习和快速回归](examples/CLOUD71.md) · [采样原理](docs/TEMPORAL-ENGINE.md) · [测试记录](docs/playback-0710.json)

![行云长线上的弧长标记和保护点](docs/images/cloud71.png)

## 0.70 · 在三维视口里写出一朵兰花

打开「空白造型 → 形状 → 书写笔」，拖出第一条弧线。双击修线，拖动底部时间轴上的金点改变收笔时间。打开「墨境 · 幽兰」，先选第 206 刻的长叶，再试着把一片花瓣的起笔时间向前移。按 F6 查看整段运动。

[书写笔与画笔库](docs/PEN.md) · [幽兰、一叶、点睛与三项练习](examples/PEN70.md) · [采样和笔触数据](docs/STROKE-ENGINE.md) · [0.69.1 系统 I/O 与呈现诊断](docs/IO.md)

![幽兰的书写时间轴与叶片控制点](docs/images/pen70.png)

## 墨境 · 点睛与留白

打开「墨境 · 点睛」，把时间轴拖到第 91 刻，给刚刚浮现的眼睛换一种红色。在「视图 → 局部绘制」选择眼睛的图层，调小颗粒，按 F6 看它转身时是否清楚。用「游鱼」的三版对照和「逐流 · 护月」检查不同机位下的细节。

[局部绘制](docs/BRUSH.md) · [从空白画布重做九件作品](examples/BRUSH69.md) · [轮廓保护与属性层](docs/BRUSH-ENGINE.md)

![点睛的局部绘制](docs/images/brush69.png)

## 墨境 · 游鱼与一尾

从「一笔留痕」开始，用 F6 分开看本刻发射与历史余辉。再到「游鱼」第 180 刻看双鱼交错，试着保护白鲤，让后方的墨鲤留下淡一些的笔触。打开「逐流」三版可以只改变余辉，逐刻比较同一场运动。

[视觉寿命与动态轮廓](docs/VISION.md) · [从空白画布制作八件作品](examples/INK68.md) · [后台长测](docs/JOBS.md) · [服务端分配报告说明](docs/ALLOCATION.md)

![墨境 · 游鱼的动态轮廓](docs/images/ink68.png)

## 水镜 · 逐流与借道

在「逐流」第 211 刻打开「视图 → 运动引导」。移动路线点就能改整队灯的河道，选中其中一盏可以画出临时分流的位置。打开「借道」，在「交会」中查看两灯最靠近的时刻和让行前后的距离。

[视口操作](docs/GUIDANCE.md) · [从空白工程重做八件作品](examples/STREAM67.md) · [客户端 JVM 对照](docs/CLIENT-JVM.md)

![在视口编辑逐流的路线与分支](docs/images/stream67.png)

## 水镜 · 流灯与双灯

打开「水镜 · 流灯」，把主轨移到第 187 刻，在「视图 → 空间编排」拖动河道控制点。继续播放，五盏灯会从河道合成圆环，再沿月弧散开。切到「双灯」的第 219 刻，从侧面看两盏灯如何错身。

[空间构图与多机位检查](docs/SPATIAL.md) · [从空白工程制作八件作品](examples/LANTERN66.md) · [查看长期播放告警](docs/STABILITY.md)

![在三维视口中调整流灯的河道](docs/images/lantern66.png)

## 水镜 · 并蒂与双生

打开「双生」，将主轨移到 199 刻。两滴水在同一处入池，水纹只画一圈，花朵逐渐分向左右。切到「并蒂」看第三滴点亮金蕊，或在「视图 → 粒子物理 → 图案 → 仅这一次 → 编排」中调整其中一朵的时间和位置。

[实例与群组](docs/EVENT-GROUPS.md) · [视口与时间轴](docs/GROUP-EDIT.md) · [制作八件作品](examples/TWINS65.md) · [轻量导出和服务端内存对照](docs/COMPACT.md)

![在三维视口中编排两朵花](docs/images/twins65.png)

## 水镜 · 花时与初绽

[事件图案动画与分层编排](docs/EVENT-ANIMATION.md) · [从空白工程画一朵花](docs/CLIP-EDIT.md) · [八件作品与对照](examples/BLOSSOM.md) · [播放停顿定位](docs/CLOCK.md)

在「水镜 · 初绽」的第 138 刻进入「视图 → 粒子物理 → 图案」。选中水滴入池事件，点「编辑片段」。往前拖动 +16 的菱形，看这朵花早一点打开。再打开「水镜 · 花时」，看看八滴水怎样各自开花。

![在视口中编辑花时的造型与分层时间轴](docs/images/blossom.png)

## 水镜 · 生莲与一瓣

[独立粒子外观与事件图案](docs/EVENT-PATTERN.md) · [从空白工程制作八件作品](examples/LOTUS.md) · [生莲工程](examples/slian.mcfx.json) · [一瓣工程](examples/yiban.mcfx.json)

打开「水镜 · 生莲」，把时间轴移到第 148 刻。进入「视图 → 粒子物理 → 图案」，点池面上的莲花。试着拖动金色圆心调整落点，用蓝环转动花瓣，用绿色方块缩放。水滴入水后消失，花纹仍会留在水上。按 F6 看渲染预览。

![第 148 刻的花纹和三维编辑手柄](docs/images/lotus.png)

想看同一滴水的三种画法，可以对照「一倾」原版、预设版和自绘版。五滴水的物理轨迹相同，第一滴在第 117 刻抵达筒口，第 120 刻离开，第 138 刻入水。「落水生纹」「旋盾留印」「光丝断落」分别演示世界定位、随面运动和跟随粒子。点数有限时，编辑器优先保证图案能连续播放。

[实机计时指南](docs/CLOCK.md)介绍了 0.62.1 新增的服务端安全点、写入完成回调和独占采样。诊断工具供配套实验环境使用，导出的数据包按原版播放。

## 水镜 · 听竹与一倾

[交互面造型指南](docs/SURFACE.md) · [制作八件作品](examples/BAMBOO.md) · [听竹工程](examples/tingzhu.mcfx.json) · [一倾工程](examples/yiqing.mcfx.json)

从首页打开「水镜 · 一倾」，进入「视图 → 交互造型 → 动画」。把时间轴拖到第 117 刻，用方向键逐刻看筒口如何带动水珠。到第 120 刻水珠飞出。把运动继承从 1 改成 0，落点会往回收约 0.38 格。按 Ctrl+Z 恢复，再试试在视口转动橙环，或者在时间轴拖动菱形来改变倒水的节奏。

![听竹的转轴、运动手柄与角度关键帧](docs/images/bamboo.png)

「听竹」让雨滴走过两段竹槽，再分成击石和直入池塘两条水路。「水珠滑落」保留旧画法、共用几何和动态倾转三版，可逐刻比较。初学者可以从「斜面描边」「旋盾弹火」「两段引流」开始。Studio 导出时计算运动，原版数据包按时间轴播放。

## 水镜 · 檐雨与余滴

[独立粒子操作指南](docs/INDEPENDENT.md) · [从空白画布制作八件作品](examples/EAVES.md)

先打开「余滴」，在「视图 → 粒子物理 → 调试」里选中第一滴雨，点「下次碰撞」。它在第 12 刻接触斜檐，第 37 刻滑到檐角，停留 10 刻后滴落，第 71 刻入水。把边沿停留调到 0，可以看到水纹提前出现。再试「檐雨」，跟着一颗溅起的水滴找到它的母粒子。

![雨滴沿檐滑落的路径与碰撞标记](docs/images/eaves.png)

每个粒子有独立的位置、速度、半径、寿命和接触历史。编辑器使用工程内的交互面或导入的场地快照计算轨迹，在导出时把结果写进原版数据包。降低视觉采样频率能减少绘制，碰撞时刻保持不变。实机临时搭建或拆除的方块需要重新采集和导出。

## 水镜 · 点波与一滴

[空间交互](docs/CONTACT.md) · [八件作品的制作步骤](examples/CONTACT.md) · [工程安全与崩溃恢复](docs/RECOVERY.md)

把交互面放到翼尖经过的位置，接触、掠水和离开就能分别驱动涟漪、短痕和水花。拖动水面或修改飞行路线，触发时刻会跟着改变。三版「衔月」共用飞行动画，便于比较固定水纹、自动接触和完整联动。物理检测在视觉抽稀前完成。

![翼尖离水时的位置和接触分析](docs/images/contact.png)

按 F8 可查看编辑快照，异常退出后可打开独立副本。Observer 支持按完整轮次续测。

## 水镜 · 衔月与云海 · 明珠

初次使用可从首页打开「灯下浮尘」。进入「视图 → 视觉焦点」，让浮尘在靠近灯盏时主动让位。按 F6 打开「构图检查 → 同帧对照」，观察留白前后的差别。打开「明珠」并转到侧面第 141 刻，检查龙首和光珠的层次。

![衔月 · 在机位热条定位遮挡和出画](docs/images/mirror.png)

[操作说明](docs/FOCUS.md) · [八件作品从空白开始](examples/MIRROR.md) · [四机位实机对照](dist/studies/mirror/gallery/index.html) · [衔月实机短片](dist/studies/mirror/gallery/mirror.mp4) · [格式和分析限制](docs/EFFECT-SCHEMA.md)

### 发行包和实测档案

`dist/` 不随 Git 提交。默认 Windows 便携包包含可编辑示例和制作手册，实机画廊可按组安装。构建与校验见[发行说明](docs/DISTRIBUTION.md)。原始测量保存在 `dist/studies/`，请独立备份。新版验收后，执行 `python3 ../mc.py engine archives status` 查看旧便携包占用，改用 `clean` 清理。此命令会保留桌面上的应用目录、离线包、独立画廊、工程、数据包与原始实测。

## 云汀 · 回风与云海 · 环珠

从首页打开「风吹余烬」，停在第 38 刻。拖动蓝点转动阵风，点「重播」看同一阵风如何吹动先后升起的火星。在「云海 · 环珠」的「分析」中定位三颗珠子最接近的一刻，调整散开距离，再从侧面看。

![在 Studio 拖动回风的力场](docs/images/wind.png)

[从空白制作五份作品和三个练习](examples/WIND.md) · [四机位对照](dist/studies/wind/gallery/index.html) · [回风实机短片](dist/studies/wind/gallery/wind.mp4) · [动力学格式](docs/EFFECT-SCHEMA.md)

## 云汀 · 羽雨与云海 · 连珠

从「示例与教程」点「白色爆破」，拖动紫色半径柄后重播。想看多个图案如何各自飞行，可以打开「云海 · 连珠」。第 137 刻三颗琉璃珠同时在空中，点轨名展开实例，单独拖动一颗，再双击它修改源图案。带标记的发射器可双击轨道增删标记。完整示范工程里的左右翼共用金羽图案。

![在 Studio 查看羽雨的发射轨与实例](docs/images/fall.png)

[从空白制作五份作品与三个练习](examples/FALL.md) · [四机位对照](dist/studies/fall/gallery/index.html) · [羽雨实机短片](dist/studies/fall/gallery/fall.mp4) · [发射器格式](docs/EFFECT-SCHEMA.md)

## 云汀 · 落羽与云海 · 吐珠

从「示例与教程」打开「云汀 · 落羽」，暂停到第 120 刻，选中「金羽 · 起」。拖动底轨的金色菱形改脱离时刻，拖蓝点改抛出方向。双击羽毛进入源图案，改一笔再返回。想从简单的动作开始，可以打开「云汀 · 一翎」。

工程中可共用带动画的图案，也能将整组挂点、运动联动和外观存为预设。「云海 · 吐珠」保留「衔光」原版、固定配额和智能调配三版。第 114 刻光珠离口，试着从近景比较第 145 刻的光珠与龙首。

[从空白制作五份作品](examples/FEATHER.md) · [四机位对照](dist/studies/feather/gallery/index.html) · [落羽短片](dist/studies/feather/gallery/feather.mp4) · [Windows 开发版](dist/MCFX-Studio-0.56.0-windows-x64.zip)

![金羽的飞行轨迹和脱离时刻](docs/images/feather.png)

## 云汀 · 流羽与云海 · 衔光

在示例与教程中打开「云汀 · 流羽」，暂停并跳到第 107 刻。进入「骨架 → 随动特效」，选中底部的「翼尖光迹」，把视口中的金色挂点拖到羽尖。播放时，金色沿羽缘流动。展翅加速时，碎光会带着翼尖的速度飞出去。简约版「一痕」只给翼尖留两道笔触。

「云海 · 衔光」以「幼龙」的接触保护版为起点。逐张对照第 121 刻的原版、固定配额和智能调配三张图，注意光珠转向时的位置和龙须后方的空隙。三版的发射峰值都是每刻 97 点。

[从空白画布制作五份作品](examples/PLUME.md) · [四机位实机对照](dist/studies/plume/gallery/index.html) · [流羽短片](dist/studies/plume/plume.mp4) · [Windows 开发版](dist/MCFX-Studio-0.55.0-windows-x64.zip)

![流羽的挂点、局部速度和随动轨](docs/images/plume.png)

## 云汀 · 青鸾与云海 · 幼龙

从首页打开「云汀 · 青鸾」，暂停后进入「骨架 → 适配」。左侧是「惊鸿」的 17 关节起飞动作，右侧是 21 关节的青鸾。拖线配对，再按「C 接触保护」保留起飞前的着地动作。想看同一动作在 26 点下的效果，打开「云汀 · 素翎」。幼龙的三个对照版本展示 13 节脊柱到 8 节的转角分配、动态注视与尾部 IK。

[从空白制作五份作品](examples/RETARGET.md) · [新旧骨架同步对照](examples/retarget_reference.html) · [四机位实机画廊](dist/studies/retarget/gallery/index.html) · [青鸾短片](dist/studies/retarget/retarget.mp4) · [Windows 开发版](dist/MCFX-Studio-0.54.0-windows-x64.zip)

![青鸾与惊鸿的动作适配工作台](docs/images/retarget.png)

## 云汀 · 惊鸿

首页打开「云汀 · 惊鸿」，按空格暂停，在「骨架 → 姿态」把播放头移到 107 刻。选翼根，启用镜像，拖旋转环就能调整起飞姿势。切到「动态 IK」可查看仙鹤在展翅时如何保持双足着地。工程动作库可以在「惊鸿」和「一羽」之间分享整段动作。

[从空白工程制作四个新作](examples/POSE.md) · [四机位实机画廊](dist/studies/pose/gallery/index.html) · [惊鸿短片](dist/studies/pose/pose.mp4) · [Windows 开发版](dist/MCFX-Studio-0.53.0-windows-x64.zip)

![惊鸿的姿态编辑界面](docs/images/pose.png)

## 云海 · 盘龙

从首页点「云海 · 盘龙」，暂停后选择「骨架 → 路径」，拖动蓝色控制点。切换到「动作轨」拖动或裁剪回望片段。按 F6 观察无手柄预览。「云海 · 行墨」用 24 点演同一条路径。「灯河 · 洄游」展示鱼身逐节经过弯道的效果。

[从空白重做与动作编排](examples/CHOREO.md) · [四机位实测](dist/studies/choreo/gallery/index.html) · [盘龙短片](dist/studies/choreo/choreo.mp4) · [0.51.1 客户端诊断](docs/FRAMES.md) · [查看帧时间](dist/studies/frames/index.html)

![盘龙路径与动作轨](docs/images/choreo.png)

## 云海 · 游龙

从首页点「云海 · 游龙」，暂停并切到「骨架 → 点线」，试着拖动鼻尖。再到「动作」调整游动波周期，或者从单点起稿制作自己的造型。「云海 · 一笔」保留同一套动作，每刻只发 24 点。「灯河 · 灵鲤」把锦游的子图案改为可摆尾的四关节造型。

[造型操作与四条复现路径](examples/RIG.md) · [四机位实测对照](dist/studies/rig/gallery/index.html) · [游龙实机短片](dist/studies/rig/rig.mp4) · [0.50.1 播放诊断](docs/CLOCK.md)

![点线与骨架动作](docs/images/rig.png)

## 灯河 · 锦游

从首页打开「灯河 · 锦游」，在第 105 刻按 F6。打开「跟拍循环」，轮流看「当刻」「余辉」和「轮廓」。按 Esc 回到外观页，放大造型并缩小颗粒，给鱼头或尾尖刷保护权重。喜欢留白可以试「灯河 · 白描」，花瓣与蝶翼的冷暖配色见「花信 · 蝶醒」。

[制作手册与三组对照](examples/FIN.md) · [锦游](examples/jin.mcfx.json) · [白描](examples/bai.mcfx.json) · [蝶醒](examples/wake.mcfx.json)

![锦游的外观分层、保护权重和逐刻调配](docs/images/fin.png)

## 灯河 · 游鳞

从首页打开「灯河 · 游鳞」，暂停在第 105 刻。按住 Alt 框选两尾鱼，横拖「播放相位」使它们错开摆尾。双击其中的金圈，源图案会停在这一尾鱼正播放的那一帧。回到作品，播放到第 110 刻，看三条路线合成一圈水纹。

[从空白重做与实机对照](examples/SHOAL.md) · [游鳞](examples/shoal.mcfx.json) · [一尾](examples/koi.mcfx.json) · [逐香](examples/nectar.mcfx.json) · [实例参数](docs/EFFECT-SCHEMA.md)

![游鳞在第 105 刻的动态附着、局部轴与相位手柄](docs/images/shoal.png)

## 灯河 · 星漪

首页点「灯河 · 星漪」，第 109 刻能看到六颗星合成的一圈金光。拖「图案旋转」把环斜过来，双击金圈进入源图案，改好后点「应用并返回作品」。在事件页拖色条改变延迟，拖右端白点改变时长。

[从空白重做与实机对照](examples/RIPPLE.md) · [星漪](examples/starlet.mcfx.json) · [微澜](examples/eddy.mcfx.json) · [香痕](examples/aroma.mcfx.json)

![星漪的第 109 刻，视口可拖动图案的中心、大小和角度，下方显示每刻调配](docs/images/ripple.png)

## 灯河 · 星雨

首页打开「灯河 · 星雨」，把时间轴从第 106 刻拖到 111 刻。六个花尖各散开四缕金色雨丝。按住 Alt 点一个金圈，拖动方向手柄改变初速，拖张角控制散开的宽度。右边「预算」能看到这些点从哪里来。

「灯河 · 点星」把每次下落收束成一刻的闪光。「花信 · 留香」让风种在途中分出两缕慢慢上浮的花粉。三件作品都从原有装饰层调配，184 刻中每一刻的发射量都与上一版一致。

[从空白重做与实机对照](examples/RAIN.md) · [星雨](examples/rain.mcfx.json) · [点星](examples/twinkle.mcfx.json) · [留香](examples/scent.mcfx.json)

![星雨事件页展示触发位置、二次发射和逐刻调配](docs/images/rain.png)

## 灯河 · 星落

首页打开「灯河 · 星落」，先看第 103 刻。第 80 刻汇合的金色灯流已经过了驻留期，12 个金点正向下一个花形移动，到第 106 刻只留下六个花尖。拖动视口中的「弯曲」改变路线，拖动目标帧的中心改变落点。在「余芒」里拖紫点调节自由离场时长，在「风种」里用延迟笔刷错开起飞时刻。

[从空白重做与实机对照](examples/METEOR.md) · [星落](examples/meteor.mcfx.json) · [余芒](examples/vesper.mcfx.json) · [风种](examples/zephyr.mcfx.json)

![星落的离场轨迹、装饰层余额和接力时间条](docs/images/meteor.png)

## 灯河 · 长明

从首页打开「灯河 · 长明」，在第 97 刻切换「发射 → 行为 → 编队」中的灯岸与月色。金色花瓣有 9 个活跃原点、9 个接力点，蓝色轮廓接力 2 点，星芒从 64 点降到 53 点。拖动下方金色方块改变驻留时间，框选花尖提高优先级，按 F6 观察余辉。

[从空白重做与实机对照](examples/EVER.md) · [长明](examples/ever.mcfx.json) · [六芒](examples/six.mcfx.json) · [凝光](examples/gleam.mcfx.json)

![长明的驻留条、接力点与装饰层余额](docs/images/ever.png)

## 灯河 · 星绽

在首页点「灯河 · 星绽」。先在作品时间轴看第 80 刻汇聚、第 84 刻双环和第 90 刻六瓣星花。下方青色柱子显示选择的这一批里有多少粒子能赶上造型。双击菱形之间的空白加帧，拖动视口手柄改变这一帧的造型，按 F6 看独立渲染。

[从空白重做三件作品](examples/ASTER.md) · [星绽](examples/aster.mcfx.json) · [月弦](examples/bow.mcfx.json) · [露华](examples/pearl.mcfx.json)

![星绽的造型帧、空间手柄和可达人数](docs/images/aster.png)

## 灯河 · 星冕

首页打开「灯河 · 星冕」。点下方第 80 刻的柱子看灯流交汇，再拖到第 84 刻看双环展开。在「发射 → 行为 → 编队」拖动视口里的半径、倾角或展开时间，打开密度查看落点。切换到「直接成形」体验同一批粒子提前分开的效果。

[从空白跟做与实机对照](examples/CROWN.md) · [星冕](examples/crown.mcfx.json) · [月弧](examples/lune.mcfx.json) · [凝露](examples/dew.mcfx.json)

![星冕的双环、到达分布和寿命提示](docs/images/crown.png)

## 灯河 · 合星

在首页打开「灯河 · 合星」，暂停在第 80 刻。拖动视口里的金环，观察下方路程曲线和右侧的轨迹速度图。点「多路径同步」让长短不同的灯流在同一刻抵达。旧作品在「发射 → 行为 → 节奏」里选「等弧长」即可试用。

[创作与实机对照](examples/TEMPO.md) · [合星](examples/tempo.mcfx.json) · [一线](examples/line.mcfx.json) · [引星等距版](examples/even.mcfx.json) · [归萤同步版](examples/chime.mcfx.json)

![合星的视口节拍、路程曲线与逐粒速度分析](docs/images/tempo.png)

## 灯河 · 引星

在「曲面作品」打开「灯河 · 引星」，暂停在第 80 刻。拖动弯道的控制点，看金色与蓝色的光流如何交错。按住 Alt 点选一颗亮点，可以沿年龄标尺回看它离开灯岸、转弯、汇入星心的全过程。切换到「资产」，在同一个工程里让多个发射器共用动作。

[从空白跟做](examples/RIVER.md) · [引星](examples/river.mcfx.json) · [疏星](examples/reed.mcfx.json) · [直升对照](examples/drift.mcfx.json) · [归萤](examples/home.mcfx.json) · [运动与行为格式](docs/EFFECT-SCHEMA.md)

![引星的运动路径、行为时间轴和强度曲线](docs/images/river.png)

## 花信 · 流萤

首页打开「曲面作品 → 花信 · 流萤」，按空格播放。右键点「萤点」旁的小灯独奏，观察花瓣尖端的光点。再选「掠光 → 行为」，交换阻力和漂浮的顺序。左栏的两组发射共用一套花瓣，七片花瓣各预留 5 点后，峰值保持在每刻 410 条命令。

[从空白跟做](examples/FIREFLY.md) · [流萤](examples/firefly.mcfx.json) · [萤火](examples/ember.mcfx.json) · [星屑](examples/stars.mcfx.json) · [结构与预算](docs/EFFECT-SCHEMA.md)

![流萤的发射器、粒子轨迹与预算](docs/images/firefly.png)

## 折扇 · 飞金

首页点「曲面作品 → 折扇 · 飞金」，在第 105 刻拖动发射方向，或用「发射密度笔」给扇缘留一段空白。光带扫过时，金屑先贴着曲面走，随后带着挥扇的速度飞出。把「速度继承」改为 0，回放 96 至 114 刻观察差别。

[从空白跟做](examples/GILT.md) · [飞金](examples/gilt.mcfx.json) · [疏金](examples/fleck.mcfx.json) · [鳞光](examples/scales.mcfx.json) · [曲面局部发射参数](docs/EFFECT-SCHEMA.md)

![飞金的三维初速、方向、锥角与曲面发射设置](docs/images/gilt.png)

「星图工坊」默认装入纸鸢，素材库仍然完整。打开已有作品后选择「工程 → 只构建当前」。本次打开的工程会缓存已编译的图案和场景，修改素材或预算后自动重算。完整构建仅建议用于全量验证。普通工程继续按原有设置构建。

## 折扇 · 游金

首页点「折扇 · 游金」，打开「绘色 → 检查 → 检查连续性」。金线横跨八面，开合时跟随折痕，光带穿过七道接缝。选「色层」可以改整条纹路，分叉、接力和汇聚共用时间轴。点「开始 → 曲面作品」可以对照更轻的「折扇 · 素金」，也可以在「蝶梦 · 回环」第 80 刻观察金环越过起点。

[从空白跟做](examples/FAN.md) · [游金](examples/fan.mcfx.json) · [素金](examples/silk.mcfx.json) · [回环](examples/halo.mcfx.json) · [跨面绘色](docs/images/fan.png) · [连续环行](docs/images/halo.png)

## 蝶梦 · 流光

点首页「曲面作品 → 蝶梦 · 流光」，在第 72 刻点「绘色 → 色层」。选中翅脉，用「修线」在一边的翅面上拖一下，再按空格观察两侧同步的光带。也可以从「空白造型」画出自己的图案。曲面上的颜色、遮罩和线条会一起形变，右侧显示覆盖点数、采样缺口和当前预算。

[从空白跟做](examples/GLOW.md) · [流光](examples/glow.mcfx.json) · [微光](examples/glint.mcfx.json) · [花信 · 朝露](examples/pollen.mcfx.json) · [绘色面板](docs/images/ink.png)

![翅面描线与流光关键帧](docs/images/glow.png)

## 蝶梦 · 振羽

在首页打开「空白造型」。加一张上翅，点「左右镜像 → 固定根部 → 展翼 → 振翅 → 飘散」。在笔刷页调节局部权重，或点「形变总谱」同时编辑多张曲面。只想看成片可点首页「曲面作品 → 蝶梦 · 振羽 → 从头播放」。

[从空白跟做](examples/WINGS.md) · [振羽](examples/wing.mcfx.json) · [轻羽](examples/airwing.mcfx.json) · [花信 · 重绽](examples/flora.mcfx.json) · [权重画笔](docs/images/weights.png) · [形变总谱](docs/images/morph.png)

![蝶梦在 Studio 中的组合造型视口](docs/images/wings.png)

## 花信 · 一瓣春风

点首页「曲面作品 → 花信 · 一瓣春风 → 从头播放」，看散点收成花苞、内外两轮花瓣错开舒展、随风飘走。停在第 89 刻，选「视口造型 → 柔拉」，拖动花瓣中部的控制点。移动播放头再拖一次，底部自动多出一个形变帧。

[制作步骤与 Observer 对照](examples/PETAL.md) · [完整图案](examples/petal.mcfx.json) · [留白版](examples/petal_s.mcfx.json) · [曲面数据结构](docs/EFFECT-SCHEMA.md)

![花信的形变时间轴和控制网](docs/images/petal.png)

## 实战基础特效合集ⅩⅥ · 穿隙

从首页「穿隙 · 连续碰撞」打开「横穿」。第 19 刻，目标从箭路左侧冲到右侧。打开「角色战场 → 碰撞」查看这一刻内的交点，或切换到「闪移」比较冲刺与瞬移。进入「验证与发布」运行十组视觉参数回归。[五种演示、制作步骤与精度说明](examples/SLIP.md)。

![穿隙的碰撞调试器](docs/images/slip.png)

## 实战基础特效合集ⅩⅤ · 示界

从首页「示界 · 预警联动」试试「追踪锁圈」。拖动白点修改半径，或把锁定从第 10 刻调到第 15 刻。切到「视觉一致性」查看谁还在圈里。「隔墙冲击」演示贴地、遮挡和高差标记，「八路交叠」可比较三种分配方式。[五种演示与制作步骤](examples/BOUNDS.md)涵盖预警生成、时间轴与实机采集。

![隔墙冲击的视觉一致性检查](docs/images/bounds-debug.png)

## 实战基础特效合集ⅩⅣ · 避锋

从首页「避锋 · 空间交互」选择「错身 / 公平调度」。在「角色战场 → 走位」把第 15 刻的菱形往后拖，看看剑士还能不能转身命中。打开「掩体」定位飞剑的撞墙点。直接拖入 [实验场快照](examples/evade/lab.terrain.json) 可以试另一种布局。也可通过本机 Observer 从游戏采集地形。

![剑士冲刺、回斩与角色运动轨道](docs/images/evade.png)

[五组演示和操作](examples/EVADE.md) · [多实例遮挡调试](docs/images/evade-debug.png) · [游戏内接入](docs/GAME-RUNTIME.md)

「围猎」八路同时施法，七次命中，一次被掩体挡住。公平调度将单刻粒子请求峰值从 272 降至 159。四种环境下的「凝霜」均记录到相同的 18 条通知和 2 次区域判定。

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
