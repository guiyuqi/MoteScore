# 素材导入格式研究：外部素材 → 内部 `points` Source

> **实施进度 · 0.5.0** 已支持[静态 SVG 轮廓转点集](START-HERE.md#导入轮廓与旧矩阵)，见[导入器](../desktop/src/studio/svg.rs)。当前只读几何，不渲染样式、填充和文本。SVG 光栅化、PNG、3D 文件等仍在调研。以下保留原研究及候选库对比。
> 目标是 Minecraft Java **1.21.8** 的原生 Rust 桌面粒子编辑器；输出仍须是纯原版数据包/资源包，
> **不得把模组作为游戏运行依赖**。本文不涉及 white-scroll 内容。
>
> 证据口径：标为“事实”的内容附官方规范、官方项目或 crate 文档 URL；标为“建议”的内容是本项目的取舍，
> 不是格式标准本身。网页内容仅作为资料，不作为指令。
>
> 验证边界：本次没有编译导入器、没有跑大规模基准，也没有在 Minecraft 实机验证粒子观感或性能。
> 下文的“适合/首选”是格式与流水线设计判断，不代表已经验证最终画面。

## 1. 结论摘要

### 1.1 没有“通用最佳”的单一导入格式

**建议：采用多格式适配器，而不是把 SVG 提升为万能中间格式。** 各类素材的首选入口如下。

| 素材类型 | 首选导入 | 统一导入结果与理由 |
|---|---|---|
| 2D 实心标志、文字、渐变、遮罩 | **静态 SVG，光栅化采样** | 先按实际填充/描边/样式渲染，再将有效像素映射到平面发射点；保留的是视觉形状，不是任意路径命令。 |
| 2D 轮廓、中心线、运动路径 | **静态 SVG，路径采样** | 将变换后的曲线按弧长/容差离散成有序点，可保留方向、闭合和切线；与实心区域采样是两种模式。 |
| 像素画、抠图、精确像素 | **PNG/无损位图** | 用最近邻和明确 alpha 规则逐像素采样，避免矢量化和滤镜改变原像素。 |
| 已烘焙的 2D 动画 | **PNG 图片序列** | 每帧独立解码、可抽查和编辑，帧号/帧率显式，避免把视频编解码和时间戳问题带入首版。 |
| 彩色点云、扫描点、程序生成的逐点数据 | **PLY（vertex-only profile）** | 位置及颜色等逐点属性可直接成为点源，无须先造三角网格。 |
| 带层级/材质的 3D 网格与场景，后续网格动画 | **glTF，优先 GLB 包装** | 在统一场景变换后做顶点/边/面积加权表面采样；后续再求值动画。GLB 便于单文件交付。 |
| 简单静态网格的兼容入口 | **OBJ（受限 profile）** | 作为几何兜底，不作为动画、场景或可靠彩色点云的主入口。 |
| 体素模型 | **MagicaVoxel VOX** | 将占用体素中心/表面映射为点，使用调色板颜色；保留网格间距、场景变换和模型选择。 |
| 复杂缓存或创作工具动画 | **先在原工具中转换** | Alembic 转 glTF/PLY 序列，Lottie/视频转 PNG 序列；首版不内建完整播放器/解码器。 |

SVG 规范本身是 **XML 的二维矢量及矢量/位图混合图形语言**，包含路径、图像、文本、样式、变换、合成、
裁剪、遮罩和滤镜等；它不是 3D 网格、体素或通用动画交换格式（事实：[W3C SVG 2，介绍](https://www.w3.org/TR/SVG2/#chapter-intro)）。
因此“SVG 很适合 2D 标志与路径”成立，“SVG 是全部素材的最佳/通用导入方案”不成立。

### 1.2 导入格式不是 EffectDocument，也不是游戏运行格式

**建议的固定边界：**

```text
SVG / PNG序列 / PLY / glTF·GLB / OBJ / VOX
                    │ 各自解析器 + 显式导入选项
                    ▼
       规范化、坐标/颜色/时间处理、采样
                    │
                    ▼
 EffectDocument 内部的 points Source（初版直接纳入）
                    │ 发射器、模块、实例变换、时间轴
                    ▼
          Baked / Runtime / Hybrid 输出
                    │
                    ▼
       纯原版数据包 + 必要时的原版资源包
```

- **初版语义**：导入后的规范采样结果作为内部 **`points` Source 纳入 EffectDocument**。
- **不纳入的东西**：SVG DOM、glTF Scene/Node 图、OBJ/PLY 原始面对象、VOX chunk 树不直接充当
  EffectDocument/IR，也不进入游戏运行时。
- **可保留的来源信息**：现有 Schema 使用 `provenance = { format, name, settings }`。
  `name` 只存**原文件名或项目相对路径**，不推荐也不保存绝对路径；采样、坐标、颜色、帧率、seed 等进入 `settings`。
  这样可移植、便于重导，又不会因为换机器而暴露或依赖本机目录。
- **独立运行**：已导入的 `points` Source 不依赖原文件继续存在，游戏更不会读取 SVG/GLB/PLY 等外部格式。
- **未冻结的存储优化**：大型点集未来可改为项目内快照/外部缓存引用，但那只是 `points` Source 的存储策略，
  不改变其 IR 语义，也不在本文提前冻结。

一个采样点是一个**候选发射位置/路径样本**，不等于一颗已经存活的粒子。后续的 `count`、spread、速率、寿命、
实例变换、预算和剔除仍由引擎决定；不能把“导入十万点”直接等同为“每 tick 十万条命令”。

## 2. 按素材类型比较

### 2.1 2D 标志与路径：SVG 很强，但必须区分两种采样

**事实：** SVG 路径支持直线、二次/三次 Bézier 和椭圆弧；`viewBox`、嵌套变换与单位会影响最终坐标，
初始坐标系是左上原点、X 向右、Y 向下（事实：[SVG Paths](https://www.w3.org/TR/SVG2/paths.html)、
[SVG 坐标系统](https://www.w3.org/TR/SVG2/coords.html#InitialCoordinateSystem)）。

**建议提供两个并列模式，而不是争论二选一：**

1. **光栅化采样（实心标志的保底模式）**
   - 适合填充区域、文字、渐变、描边宽度、透明度、裁剪/遮罩，以及“希望看起来和矢量编辑器里一致”的素材。
   - 用户选择目标宽高、间距、alpha 阈值和是否保留颜色；再对渲染结果采样。
   - 优点是结果直观，填充规则和洞不会靠自写算法猜；代价是矢量无限精度在选定分辨率处被显式离散。
2. **路径采样（轮廓与轨迹模式）**
   - 适合描边字、线框徽标、法阵曲线、流星/发射器运动路径。
   - 先应用变换，再按**弧长均匀**或曲线容差离散；保留点序、闭合、累计弧长，必要时保留切线。
   - “逐条 Bézier 取控制点”不等于路径采样：控制点通常不在曲线上，且固定段数采样会造成密度不均。

**关键限制：** 只解析 `<path d>` 的导入器并未覆盖完整静态 SVG。基本形状、`use`、CSS、文本字体、填充规则、
描边、滤镜和嵌入图像都会改变结果；文本转路径可避免部分字体差异，但也不能解决其他样式问题。
SVG 规范还允许声明式动画和脚本，因此“文件后缀是 SVG”并不保证它是静态、安全或易解析的素材
（事实：[W3C SVG 2，处理模式与功能](https://www.w3.org/TR/SVG2/conform.html#processing-modes)）。

**建议首版范围：** 只承诺静态 SVG；采用接近 W3C “secure static” 的策略，禁脚本、禁网络外部资源、禁动画，
本地依赖限制在项目/素材根目录并设置资源上限。遇到不支持的动画、脚本或必需外部资源要明确报错/警告，
不能静默得到一个不同图形。动画 SVG 先在外部工具逐帧导出 PNG。

### 2.2 像素画与已烘焙动画：PNG/无损位图和图片序列最可控

**事实：** PNG 规范提供无损的索引色、灰度和真彩色存储，并有可选 alpha；第三版也定义 APNG 帧动画，
所以不能笼统地说“PNG 只能单帧”。PNG 可携带色彩空间信息，解码后的 PNG 参考图像可精确恢复，
但这不追溯保证 PNG 制作之前的缩放、量化或原视频没有损失（事实：[W3C PNG 第三版](https://www.w3.org/TR/png-3/)、
[静态与动画概念](https://www.w3.org/TR/png-3/#static-and-animated-images)）。

**为什么适合精确像素（建议）：**

- 最近邻、整数网格和显式 alpha 阈值可以做到“某个输入像素是否产生一个点”可预测；
- 不做 SVG 式轮廓重建，避免抗锯齿边缘被误当成唯一真实像素；
- 颜色直接来自像素，但 alpha 默认用于**保留/丢弃或发射权重**，不能默认映射为任意原版粒子的透明度；
- 部分透明像素若参与概率/权重，必须使用固定 seed，避免逐帧闪烁。

**为什么图片序列适合已烘焙动画（建议）：**

- 每帧可单独校验、替换和抽帧，适合在编辑器时间轴里逐格修正；
- 帧率、起始帧、持续 tick、循环方式由导入清单或 UI 明确指定，不依赖容器时间戳猜测；
- 可只保存非透明点，复用未变化帧，或做帧差分/共享静态层，避免 `宽 × 高 × 帧数` 的密集点集膨胀；
- 动画是 2D 已烘焙结果，不会自动获得 3D 网格形变或骨架语义。

FFmpeg 官方 `image2` demuxer 也要求同一序列的尺寸、像素格式和格式一致，顺序编号由 pattern 指定，
`framerate` 是单独选项，说明“文件序列”与“播放时基”应被明确处理（事实：[FFmpeg image2](https://ffmpeg.org/ffmpeg-formats.html#image2-1)）。

**建议的序列约定：** 顺序编号（如 `frame_000001.png`）、统一尺寸/通道解释、显式 `fps` 或每帧 ticks、
起始帧与循环策略；导入前报告缺帧、重号、尺寸变化和总点数。APNG/GIF 可作为后续便利入口，
首版仍建议外部展开为 PNG 序列，以便统一处理 dispose/blend、帧延时和背景合成。
这里的实现工作量不能低估：`image` 的 APNG 接口明确不支持 16-bit 颜色合成；底层 `png` 的 `next_frame()`
提供的是原始子帧，调用者还需按偏移、blend/dispose 等规则合成画布（事实：[`image::PngDecoder::apng`](https://docs.rs/image/latest/image/codecs/png/struct.PngDecoder.html#method.apng)、
[`png::Reader::next_frame`](https://docs.rs/png/latest/png/struct.Reader.html#method.next_frame)）。

### 2.3 彩色点云：PLY 与 glTF 的分工不同

**PLY 事实：** 原始说明把 PLY 定义为简单对象描述：header 声明顶点/多边形数量及各属性，
典型内容包含顶点 `(x,y,z)`、可选法线/颜色，以及引用顶点的面。它并不只是“只能点云”的格式
（事实：[Greg Turk / Stanford 的 PLY 说明](https://sites.cc.gatech.edu/projects/large_models/ply.html)）。

**建议的 PLY 分工：**

- 首选 `vertex` 元素直接成为点：`x/y/z` 必需，`red/green/blue`、可选 `alpha`、法线和其他属性按受限 profile 读取；
- 已经是逐点扫描/程序结果时，不要为了套 glTF 而人为生成面或场景；
- ASCII 便于小样本调试，二进制适合大点集；
- 若文件也含 `face`，默认仍可选择“仅顶点”；只有用户切到网格采样模式时才使用面；
- 颜色名、数据类型、是否 0–255 或 0–1、坐标单位和自定义属性不能被无依据地统一猜测；
  不认识的必需语义应提示，而不是静默染成错误颜色。

**glTF 事实：** glTF 是面向运行时的 3D 资产传输格式，包含场景/节点层级、网格、材质、纹理、
动画、蒙皮和 morph target；网格 primitive 也支持 `POINTS`，并有顶点属性读取机制
（事实：[Khronos glTF 2.0](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html)、
[primitive mode](https://docs.rs/gltf/latest/gltf/mesh/enum.Mode.html)、
[顶点属性 Reader](https://docs.rs/gltf/latest/gltf/mesh/struct.Reader.html)）。

**因此不是“PLY 能点云、glTF 不能点云”，而是：**

- **PLY**：数据导向的逐点集合、扫描点、实验数据，重逐点属性和简单直接；
- **glTF/GLB**：创作工具交付的 3D 资产，重节点变换、网格拓扑、材质/UV，以及后续动画求值；
  若资产本来就用 `POINTS` 和 `COLOR_0`，当然可以直接读，不必先转 PLY。

PLY 文件序列也不自带统一时间轴和点对应关系；若后续支持，必须另给帧率/排序规则，不能把第 N 个点
默认视为跨帧同一粒子。

### 2.4 3D 网格：glTF/GLB 为主，OBJ 为兼容兜底

**glTF/GLB 建议：**

- 静态网格默认使用**面积加权表面采样**，而不是只取顶点。顶点密度由建模拓扑决定，低多边形大三角面
  会留下空洞，密集倒角又可能过采样；“仅顶点”“边采样”应是显式备选模式。
- 先遍历所选 Scene/Node，应用节点层级变换，再采样；保留有限的分组名称供分层编辑，不把整个 Scene 图搬进 IR。
- 颜色策略必须显式：统一默认色、`COLOR_0`、材质基础色，或后续 UV 纹理采样。
  PBR 光照、金属度/粗糙度、法线贴图不是粒子颜色/运动的直接等价物，首版不完整复刻。
- GLB 与 `.gltf + 外部 buffer/texture` 是同一资产体系的不同交付方式，不应产生两套 IR。
  桌面端优先 GLB 是为了减少侧车文件缺失，而非能力更多。
- 动画分阶段：先静态/default pose，再 TRS clip，最后才考虑 morph/skin。
  每个动画帧仍需经过与静态网格相同的采样和预算流程。

glTF 采用右手坐标系、`+Y` 向上，线性距离单位为米（事实：[Khronos 坐标与单位](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#coordinate-system-and-units)）。
**建议：** 导入时显示轴向、包围盒与目标尺寸，不能把“一米”静默等同于某个固定粒子/方块观感；
最终映射到项目本地坐标和 Minecraft 导出坐标必须由统一转换层负责。

**OBJ 事实与建议：** OBJ 描述一个或多个对象的表面几何，常见数据为位置 `v`、法线 `vn`、UV `vt` 和面 `f`，
颜色/纹理通常由关联 MTL 提供；原始规范也含自由曲线/曲面，但不同软件支持范围并不一致
（事实：[美国国会图书馆 OBJ 格式说明及其指向的原始 Wavefront 附录](https://www.loc.gov/preservation/digital/formats/fdd/fdd000507.shtml)）。
本项目应只承诺**静态、多边形/点/线的受限 profile**；自由曲面与动画不在支持范围。
OBJ 的逐顶点颜色是若干应用使用的约定，不应当成所有 OBJ 都可移植保证的核心能力
（事实：[LOC 对 per-vertex coloring 的说明](https://www.loc.gov/preservation/digital/formats/fdd/fdd000507.shtml#notes)）。

OBJ 适合“用户只有简单旧模型”的兼容场景；若可选择新导出格式，优先 GLB。
网格颜色、UV 和 MTL 同样不能直接替代表面采样与粒子颜色策略。

### 2.5 体素：MagicaVoxel VOX 保留网格语义

**事实：** 官方基础格式采用 RIFF 风格 chunk；`SIZE` 描述模型尺寸，`XYZI` 以字节记录每个体素的
`x/y/z/colorIndex`，`RGBA` 给出调色板，基础说明把 Z 标为重力方向。扩展规范另有多模型、
`nTRN/nGRP/nSHP` 场景图，以及 transform frame 的 `_r` 旋转、`_t` 平移、`_f` 帧索引
（事实：[MagicaVoxel 官方基础 spec](https://github.com/ephtracy/voxel-model/blob/master/MagicaVoxel-file-format-vox.txt)、
[官方 scene/material 扩展 spec](https://github.com/ephtracy/voxel-model/blob/master/MagicaVoxel-file-format-vox-extension.txt)）。

**建议：**

- 默认把占用体素中心映射为规则网格点，调色板映射为颜色；“全部占用体素”“仅暴露表面”“降采样”
  是不同模式。实心模型只显示内部点会浪费预算，但挖空/透视效果又可能需要内部点，不能一律删除。
- 明确 Z-up 到项目 Y-up 的转换、旋转/镜像、体素中心偏移、模型原点和目标间距；
  体素不是 Minecraft 方块实体，也不是自动带体积的粒子。
- 调色板索引和 IMAP 重排必须由适配层统一处理。`dot_vox::Voxel` 文档明示文件中的 1–255 在内存中为 0–254，
  不能多减/少减一次（事实：[`dot_vox::Voxel`](https://docs.rs/dot_vox/latest/dot_vox/struct.Voxel.html)）。
- 多模型文件让用户选择模型、场景节点或场景帧。**不能把 `models[]` 顺序无条件当成动画帧**；
  官方基础文本只把 `PACK` 的多模型用途与旧版 0.98.2 动画关联，新场景图又有独立帧语义。
- `_f` 是帧索引；播放 fps/tick 映射仍需导入参数明确。VOX transform 动画和材质渲染参数也不能直接当成
  粒子模块或粒子颜色。场景动画在首版静态导入稳定后再做。

### 2.6 动画格式不应共享一个“有动画就都能直接导”的假设

| 来源 | 事实与适合内容 | 本项目建议 |
|---|---|---|
| PNG 序列 | 已确定的逐帧像素；帧率需外部明确。 | **首选的已烘焙 2D 动画入口**，进入统一逐帧点源。 |
| SVG 动画 | 规范允许声明式/脚本动画；所选 Rust 静态解析链不承诺播放它。 | 首版拒绝/警告，外部渲染成 PNG 序列；不实现浏览器。 |
| glTF 动画 | 官方规范含节点 TRS 与 morph 权重、蒙皮相关数据。 | 后续先求值 TRS，再评估 morph/skin；逐时刻采样成点，不把 glTF 播放器塞入游戏。 |
| VOX 场景帧 | 官方扩展含 `_r/_t/_f`，多模型不必然是动画。 | 后续按明确帧映射求值场景；首版只允许明确模型/首帧。 |
| 直接视频（MP4 等） | 视频解码是另一套容器、编码、色彩和时间戳工作。 | **延后内建**。首版由外部工具转 PNG 序列；后续也只能是编辑器侧可选预处理，绝不成为游戏依赖。 |
| Alembic | 官方定位是把复杂动画场景提炼为应用无关的**已烘焙几何结果**，可存动画顶点位置与变换，而非原始程序 rig（[官方介绍](https://docs.alembic.io/)）。 | **首版不做**。有实际需求时在 DCC 中转 glTF（网格/骨骼）或 PLY 序列（点缓存）；不为它提前扩张 IR。 |
| Lottie | 官方规范是 JSON 的动画矢量图形，含 layers、shapes、keyframes、easing 等，且规范仍在扩展（[Lottie 官方 spec](https://lottie.github.io/lottie-spec/1.0/single-page/)）。 | **延后/首版不做**。先由兼容播放器渲染 PNG 序列；静态图形可另导 SVG。不要把 Lottie JSON 当 EffectDocument。 |
| APNG/GIF | 是便利的单文件动画位图入口，但有自身帧合成/延时规则。 | 后续便利功能；统一展开为 PNG 帧后复用同一路径。 |

直接视频若以后增加，优先评估“调用外部 FFmpeg 生成受控 PNG 序列”的编辑器辅助流程，
而不是立即链接大型解码栈。FFmpeg 只可能是桌面预处理工具，**不随数据包成为 Minecraft 运行依赖**。

## 3. 格式能力/局限与 Rust 可行性总表

> 表中的 crate 是**候选件而非版本决定**。实现时仍需检查维护状态、许可证、所需 feature、资源限制和真实样例；
> “能解析”不等于“已完成渲染、动画求值或粒子采样”。

| 格式 | 原生内容与颜色 | 动画判断 | 推荐级别/采样 | 主要局限 | Rust 候选与已核实边界 |
|---|---|---|---|---|---|
| SVG | 2D 路径/形状/文本/位图；颜色来自最终样式与合成 | 规范可动画，首版仅静态 | **2D 高**；光栅化或路径 | 完整 SVG 很宽；字体/CSS/滤镜/外链/脚本；无 3D | [`usvg`](https://docs.rs/usvg/latest/usvg/) 解析并简化树，明确仅静态、CSS 有限、未知功能会忽略；[`resvg`](https://docs.rs/resvg/latest/resvg/) 负责渲染到 pixmap。仅已有 `d` 字符串时可用 [`svgtypes`](https://docs.rs/svgtypes/latest/svgtypes/)，但它不解析完整文档/不渲染。不能只靠 XML/path 字符串就当完整支持。 |
| PNG / 无损位图 / 序列 | 2D 像素、调色板/真彩色、alpha、色彩元数据 | 单帧、APNG 或外排序列 | **像素与烘焙动画高** | 无 3D；大序列存储/解码量；序列时基外部提供 | [`image`](https://docs.rs/image/latest/image/) 提供统一图像解码/像素缓冲和资源限制，动画须显式走帧接口；专用 [`png`](https://docs.rs/png/latest/png/) 可读 APNG 原始子帧，完整合成与序列调度由本项目做。 |
| PLY | element/property；顶点、面、可选颜色/法线 | 基础 profile 不假定动画/场景 | **彩色点云高** | 属性名/类型/单位不统一；面采样另做；文件序列无点对应 | [`ply-rs`](https://docs.rs/ply-rs/latest/ply_rs/) 支持 ASCII/大小端二进制、逐 element 读取与自定义 `PropertyAccess`；颜色语义和采样由本项目做。选型时复核维护活跃度。 |
| glTF / GLB | 场景层级、网格/POINTS、顶点色、材质/UV、buffer | TRS/morph/skin 数据可存在 | **3D 网格高**；顶点/边/表面/点 | 扩展、层级变换、材质映射、动画求值复杂 | [`gltf`](https://docs.rs/gltf/latest/gltf/) 可加载文档、buffer/image，提供 mesh/skin/animation/accessor；[`animation::util`](https://docs.rs/gltf/latest/gltf/animation/util/) 读样本。不是现成渲染器或动画采样器。 |
| OBJ | 静态表面几何，可选法线/UV；MTL 或约定顶点色 | 本 profile 不动画 | **兼容中**；静态网格 | 自由曲面/N-gon/材质互操作；顶点色不普遍 | [`tobj`](https://docs.rs/tobj/latest/tobj/) 读位置、法线、UV、顶点色与 MTL；[`Mesh`](https://docs.rs/tobj/latest/tobj/struct.Mesh.html) 有点/线相关 arity。其文档警告任意多边形三角化不一定正确；[`LoadOptions`](https://docs.rs/tobj/latest/tobj/struct.LoadOptions.html) 提供 `ignore_points/ignore_lines`，三角化还会把点/线复制成零面积三角形，导入前必须显式检查。 |
| MagicaVoxel VOX | 占用体素、调色板、多个模型、场景图/材质 | 扩展有 transform frames；模型列表≠动画 | **体素高**；占用/表面网格点 | Z-up/原点、调色板索引、场景求值、fps 映射 | [`dot_vox`](https://docs.rs/dot_vox/latest/dot_vox/) 提供 models、palette、scenes、layers 与 frame 访问；[`SceneTransform`](https://docs.rs/dot_vox/latest/dot_vox/struct.SceneTransform.html) 暴露 frames，但场景遍历/动画采样仍由本项目完成。 |
| 视频 / Alembic / Lottie | 视频帧 / 烘焙几何缓存 / 动画矢量 | 各自有完整时间语义 | **首版不做** | 各自的解码/求值生态，非简单“再写一个 parser” | 首版走外部转换；Alembic 官方为 C++ API 体系，本次未验证足够成熟的纯 Rust 方案，不作可行性承诺。 |

## 4. 推荐分阶段导入策略

### 阶段 0：先冻结契约与测试样例，不开始全格式堆支持

**建议先定义：**

- `points` Source 的必需/可选属性、坐标/颜色/时间语义、确定性 seed、资源预算与错误报告；
- 每格式一个最小正常样例和多个反例：空文件、非法数值、超大尺寸、缺失侧车文件、未知扩展、无 alpha、
  多 Scene、多模型、嵌套 transform、点/线/N-gon；
- 可断言的结果：点数、包围盒、代表点坐标/颜色、顺序、帧时间、固定 seed 下的结果摘要；
- 警告清单：被忽略的动画、材质、字体、滤镜、外部引用和未知属性必须可见。

验收不是“文件能打开”，而是“同一输入与 settings 得到同一组点，并能解释丢失了什么”。

### 阶段 1：覆盖 2D、像素动画与直接点云

1. PNG 单帧：最近邻、alpha、颜色、平面映射、目标尺寸；
2. PNG 序列：顺序、fps/ticks、循环、缺帧检查、静态帧复用；
3. 静态 SVG：先做光栅化保底，同时把路径离散接口纳入契约，再交付弧长路径采样；
4. PLY vertex-only：位置、常见 RGB(A) profile、未知属性警告和二进制大点集流式读取。

这一阶段已经覆盖标志、路径、像素画、已烘焙动画与彩色点云，且无需先实现 3D 动画系统。

### 阶段 2：补齐静态 3D 与体素

1. GLB/glTF 静态：Scene 选择、节点变换、顶点/边/面积加权表面、`POINTS`、基础颜色；
2. VOX 静态：模型选择、调色板、Z-up、全部/表面体素；
3. OBJ 作为可选兼容层：静态三角网格优先，显式处理点/线，任意 N-gon 和自由曲面不承诺；
4. 所有 3D 格式共享坐标、包围盒、预算、seed 和采样代码，不能各写一套“差不多”的随机算法。

纹理 UV 采样、体积采样/体素化、复杂材质可以在此阶段后按需求增加，不应阻塞几何主链路。

### 阶段 3：按明确需求加入 3D 动画

1. glTF TRS clip：选 clip、采样秒到 tick 的映射、逐时刻求值；
2. VOX 场景帧：场景图遍历、`_r/_t/_f`、用户给定 fps/tick；
3. morph/skin：只有在真实素材和测试求值器齐全后再支持；
4. PLY 序列：只作为逐帧独立点集，除非另有对应关系元数据，不承诺点轨迹插值。

每次动画求值仍输出一个或多个 `points` Source/EffectDocument 片段，发射时间交给 Timeline/Schedule；
Hybrid 只有在依赖图和后端组合能力允许时才可复用静态拓扑并保留动态变换，不能把动态 Source/Transform 的相关发射链随意拆成两套命令；Baked/Runtime/Hybrid 不必各自理解一遍外部动画格式。

### 阶段 4：便利预处理，有需求才做

- 视频 → 外部 FFmpeg → PNG 序列；
- APNG/GIF → 展开 PNG 帧；
- Alembic → DCC 导出 GLB 或 PLY 序列；
- Lottie → 可信播放器渲染 PNG 序列，静态图形另导 SVG；
- STL/FBX/USD/Collada 等不继续扩张首版矩阵，先在原工具/转换器导出 GLB。

这些功能都不应改变 EffectDocument 的外部格式边界，也不得引入游戏端模组依赖。

## 5. 对 EffectDocument / IR 的约束

### 5.1 `points` Source 的最小语义

**建议的必需与可选信息（概念约束，不是冻结字段名）：** 当前 Schema 草案的最小落点是
`points[].position/color`、点顺序和 `provenance`。其余项目只能在已有字段中表达，或经版本化 Schema 扩展表达；
不得把私有键悄悄塞进 Schema 1 的 `points`。

| 信息 | 约束 |
|---|---|
| 位置 | 必须有；使用 Effect 局部 Minecraft X/Y/Z、单位方块，与现有 Schema 草案一致；导入阶段检查 NaN/Infinity、异常尺度和空结果。 |
| 点序与稳定标识 | 点顺序是文档语义的一部分，用于重导、稳定诊断和 seed 派生；编译器重排必须保持定义好的随机语义，不把数组下标默认当永久粒子 ID。 |
| 颜色 | 可选；`points[].color` 统一 RGBA 四分量、范围 0..1，无颜色时省略。Effect/Output 的颜色参数须区分 `rgb`（三分量）与 `rgba`（四分量）；Output 的 `point_color` 决定是否使用，不能把材质光照当颜色。 |
| alpha / weight | 可选；用于过滤、覆盖度或确定性发射权重，不承诺所有原版粒子都有同等 alpha。 |
| 法线 / 切线 | 可选；表面喷射或路径方向需要时保留，非法/零向量需处理。 |
| 路径信息 | 对 SVG 路径可保留闭合、点序、累计弧长/切线；否则它退化为普通点集会丢失运动含义。 |
| 帧/时间 | 动画导入产生一个或多个 `points` Source/EffectDocument 片段，发射时间交给 Timeline/Schedule；源帧号与换算规则可记入 `provenance.settings`，静态源不伪造动画。 |
| 分组 | 可用多个 Emitter/EffectDocument 片段保留有限的 layer/material/model 分组；不是复制整个外部 Scene 图，也不新增无 Schema 的私有字段。 |
| provenance | 固定为 `format/name/settings`；`name` 仅原文件名或项目相对路径，避免绝对路径。 |

### 5.2 坐标、尺寸和枢轴必须显式

- PNG/SVG 的图像 Y 向下，glTF Y-up，VOX 官方 Z-up；PLY/OBJ 的常见轴向还需用户/导出工具约定。
  不允许各适配器暗中做不同翻转。
- 统一“源本地坐标 → Effect 局部坐标”的转换层；Effect 局部采用 Minecraft X/Y/Z、单位方块，预览显示三轴、原点和包围盒。
- 默认保持纵横比；枢轴至少可选源原点、包围盒中心、底部中心。目标尺寸用项目单位显示，
  不默认 `1 SVG user unit = 1 像素 = 1 米 = 1 方块`。
- 法线/切线随同一几何规则变换；负缩放、非均匀缩放与镜像必须有确定行为。

### 5.3 颜色与透明度必须可复现

- 区分源字节/浮点颜色、sRGB/线性处理、预乘与非预乘 RGBA；内部采用哪一种必须唯一并写入契约。
- SVG 光栅化器若产生预乘像素，采样前按约定处理；全透明像素不能随意贡献隐藏 RGB。
  候选 `resvg::render` 明示输出 sRGB，`tiny-skia::Pixmap` 为预乘 RGBA 并提供解预乘接口，这两步不能混为一谈
  （事实：[`resvg::render`](https://docs.rs/resvg/latest/resvg/fn.render.html)、[`tiny_skia::Pixmap`](https://docs.rs/tiny-skia/latest/tiny_skia/struct.Pixmap.html)）。
- PNG 的 ICC/sRGB/gAMA 等元数据不能一边声称“精确颜色”一边完全忽略；首版至少明确采用/转换/拒绝的策略，
  对不支持的色彩 profile 给出警告（规范依据：[PNG 色彩空间](https://www.w3.org/TR/png-3/#4Concepts.ColourSpaces)）。
- glTF 顶点色、基础色因子、纹理颜色是不同来源；首版可以做有限映射，但不能宣称复刻 PBR 最终渲染色。
- 带颜色素材导入时必须显式选择 Output `point_color=replace`；其默认 `ignore` 会忽略点颜色。`replace` 遇到无颜色点时应完整保留基础 config，
  不能擅自填黑/白；目标粒子是否支持 RGB/RGBA 由版本化粒子规则诊断，导入器不另猜一套（项目草案：[Effect Schema §6](EFFECT-SCHEMA.md#6-output)）。
  `points[].color` 虽统一 RGBA，但 `rgb`/`rgba` 是不同参数类型；面对 RGB 目标时，点 alpha **只能用于采样过滤或给出明确警告**，
  不得通过隐式类型转换塞进参数，也不得假装它会成为游戏粒子的 alpha。
- 原版实机中的颜色、亮度和粒子贴图效果需另行校验；导入阶段的 RGB 相同不等于游戏观感相同。

### 5.4 时间轴映射与粒子寿命解耦

- 源动画时间（秒/帧号）与 Minecraft tick 的换算、取整和末帧规则必须显式；
- 源帧持续时间不是粒子寿命，图片序列的一帧也不是“一颗粒子存在一帧”；
- 缺帧、可变帧率、非整数 tick 不能静默漂移；
- 静态 `points` Source 可以被时间轴中的多个发射事件复用，避免把同一点集复制到每帧。

### 5.5 采样确定性与大规模预算

- 表面随机采样按三角面积加权，使用固定 seed；重开项目、换输出模式和重新预览不应无故换点。
- 降采样、alpha 概率和抖动要稳定到源点/源三角形，减少动画闪烁；不同帧不要无意义地重新随机同一静态形状。
- 导入报告至少区分：**源元素数、有效采样点数、每事件发射点数、每 tick 估计粒子数、整段估计量、帧数与内存上界**。
- 对原始文件字节、解码宽高、帧数、路径扁平化点数、网格顶点/三角形数、体素数、场景递归深度和总内存设上限；
  先报预算再允许完整展开。`image::Limits` 与 `png::Limits` 可辅助，但应用层总预算仍必须由本项目负责
  （事实：[image Limits](https://docs.rs/image/latest/image/struct.Limits.html)、[png Limits](https://docs.rs/png/latest/png/struct.Limits.html)）。
- 大序列采用稀疏点、帧复用/差分或分块读取；大型点集是否落项目快照留待性能实测，不能预设一定内联或一定外置。
- Baked 重点防止帧函数/命令展开爆炸；Runtime 重点防止逐 tick 数据与解释成本；Hybrid 复用静态点源并保留动态模块。
  导入器只提供统一数据与估算，不替输出后端做未经实测的性能承诺。

### 5.6 失败要显式，安全边界在编辑器侧

- 不支持但可忽略的内容要列警告；影响形状、颜色、时间或引用的关键内容不支持时应拒绝导入。
- SVG 禁脚本和网络；glTF/OBJ 外部 buffer、纹理、MTL 只允许显式素材根目录内的本地路径；禁止静默访问任意绝对路径/URL。
- 外部格式解析和采样全部发生在桌面编辑器。输出数据包只需要自身函数/storage/资源，不需要原素材、Rust、FFmpeg 或模组。

## 6. 明确的非目标

1. **不做“一个 SVG 表示所有素材”**：不把 3D 网格、点云、体素、序列帧强塞成 SVG。
2. **不把任何外部格式直接当 Scene/EffectDocument**：初版只把规范采样结果作为内部 `points` Source 纳入。
3. **不追求原格式无损 round-trip**：导入是为发射采样服务，不承诺回写同结构 SVG/glTF/PLY/OBJ/VOX。
4. **不做完整浏览器、AE/Lottie 播放器、DCC、PBR 渲染器或通用视频解码器**。
5. **不默认支持所有扩展和自由曲面**：未知必需扩展、任意 OBJ N-gon/自由曲面、任意 PLY 自定义语义按 profile 拒绝或警告。
6. **不把多模型自动当动画，不把网格顶点自动当均匀表面点云，不把材质自动当粒子模块**。
7. **首版不直接支持视频、Alembic、Lottie**；采用外部转换为已支持的中间素材。
8. **不让原文件成为游戏运行依赖，不依赖任何客户端/服务端模组**。
9. **不承诺未实测的观感、帧率、TPS、网络或内存指标**；最终效果须用户在 Minecraft 实机确认。
10. **本阶段不写实现、不锁 crate 版本、不写 white-scroll 内容**。

## 7. 不确定项与后续验证清单

- **SVG 一致性**：需用 Inkscape/Illustrator/浏览器导出的真实文件验证字体、CSS、遮罩、滤镜、文本和外链；
  `usvg` 明示未知功能可能忽略，因此必须有导入前检查和警告，不能保证与所有创作工具像素一致。
- **PLY 互操作**：需收集 CloudCompare/MeshLab/扫描工具的实际属性命名、颜色类型和坐标约定。
  `ply-rs` 原包发布和原仓库主分支活动在本次查询时均停在 2020，属于主要维护风险；其他 fork 的提交不能当成
  crates.io 原包的发布承诺，故需隔离适配层并准备替换/vendoring 方案（事实：[crates.io 元数据](https://crates.io/api/v1/crates/ply-rs)、
  [原仓库](https://github.com/Fluci/ply-rs)、[一个 fork 示例](https://github.com/Traverse-Research/ply-rs)）。
- **glTF 动画与扩展**：`gltf` crate 能读动画样本不代表已有插值、场景求值、蒙皮/形态混合播放器；
  Draco 等扩展、稀疏 accessor、外部资源与多 Scene 需逐项样例验证，不在本文承诺。
- **OBJ 点/线/N-gon**：必须检查 `LoadOptions`，防止点/线被忽略或三角化为零面积图元；任意 N-gon 先在 DCC 三角化。
- **VOX 版本与动画**：需用目标 MagicaVoxel 版本导出基础、多模型、嵌套场景和多帧文件，验证调色板索引、隐藏层、
  `_r/_t/_f` 和帧时间；不能凭 `dot_vox` 暴露字段就宣称完整动画兼容。
- **大型点集**：十几万点只是目标量级，不是已验证预算。需分别测量导入耗时/内存、编辑器预览、Baked 展开、
  Runtime storage/命令成本、Hybrid 混合成本；外部快照策略待这些结果决定。
- **Alembic 的 Rust 路径**：本次只核实了官方格式定位与 C++ 文档，没有验证可维护的纯 Rust 读取方案，故保留为外部转换。
- **实机观感与性能**：未进行 Minecraft 1.21.8 客户端实机验证；颜色、密度、闪烁、远距离可见性与帧率均需用户闭环。

## 8. 来源清单

### 8.1 本地已有调研（先查）

- [`mc-tools/particle-engine/CONTEXT.md`](../CONTEXT.md)：Asset Import、Source、EmissionSite 与 EffectDocument 的统一词汇。
- [`mc-tools/particle-engine/docs/EFFECT-SCHEMA.md`](EFFECT-SCHEMA.md)：内部 `points`、局部方块单位、点顺序、`provenance`、`point_color` 和大型点集未冻结存储策略。
- [`mc-tools/particle-engine/docs/ARCHITECTURE.md`](ARCHITECTURE.md)：外部素材经导入成为内部 Source，一个 EmissionSite 对应一条潜在 `/particle` 命令，不等于一颗粒子。
- 早期讨论（本地存档）：原生 Rust、几万到十几万粒子、Baked/Runtime/Hybrid、无模组、未实现状态。
- `datapacks/reference/community-particle-tools.md`：图片/OBJ/序列帧与 PLY 的社区案例，统一思路是“先采样成点云/矩阵，再发粒子”；模组方案仅作参考。
- `pixel/research/MC像素视频播放-社区方案调研.md`：已有视频→PNG 序列、PLY→粒子的工作流记录。
- `datapacks/white-scroll/docs/06-粒子矩阵编辑器.md`：已有图片→矩阵、帧函数与“预览不能替代实机观感”的边界；本文不新增该项目内容。

### 8.2 官方格式规范与一手格式资料

- W3C SVG 2：<https://www.w3.org/TR/SVG2/>；路径：<https://www.w3.org/TR/SVG2/paths.html>；坐标：<https://www.w3.org/TR/SVG2/coords.html>；处理模式：<https://www.w3.org/TR/SVG2/conform.html>。
- W3C PNG 第三版：<https://www.w3.org/TR/png-3/>。
- Greg Turk / Stanford PLY 说明：<https://sites.cc.gatech.edu/projects/large_models/ply.html>。
- Khronos glTF 2.0：<https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html>。
- MagicaVoxel 官方仓库与 spec：<https://github.com/ephtracy/voxel-model>；基础文本：<https://github.com/ephtracy/voxel-model/blob/master/MagicaVoxel-file-format-vox.txt>；扩展文本：<https://github.com/ephtracy/voxel-model/blob/master/MagicaVoxel-file-format-vox-extension.txt>。
- 美国国会图书馆 Wavefront OBJ 格式说明（含原始 Wavefront 附录链接与互操作说明）：<https://www.loc.gov/preservation/digital/formats/fdd/fdd000507.shtml>。本次未找到稳定的现行 OBJ 官方站点，故使用 LOC 格式档案及其收录的原始手册副本来源，而不把社区教程当主规范。
- FFmpeg `image2` 官方文档：<https://ffmpeg.org/ffmpeg-formats.html#image2-1>。
- Alembic 官方介绍：<https://docs.alembic.io/>。
- Lottie 官方规范（仍在扩展）：<https://lottie.github.io/lottie-spec/1.0/single-page/>。

### 8.3 Rust crate 官方文档（不锁版本）

- SVG：[`usvg`](https://docs.rs/usvg/latest/usvg/)、[`resvg`](https://docs.rs/resvg/latest/resvg/)、[`tiny-skia`](https://docs.rs/tiny-skia/latest/tiny_skia/)、仅数据类型/路径的 [`svgtypes`](https://docs.rs/svgtypes/latest/svgtypes/)。
- 图像：[`image`](https://docs.rs/image/latest/image/)、[`png`](https://docs.rs/png/latest/png/)。
- PLY：[`ply-rs`](https://docs.rs/ply-rs/latest/ply_rs/)、[`Encoding`](https://docs.rs/ply-rs/latest/ply_rs/ply/enum.Encoding.html)、[`Parser`](https://docs.rs/ply-rs/latest/ply_rs/parser/struct.Parser.html)。
- glTF：[`gltf`](https://docs.rs/gltf/latest/gltf/)、[`animation`](https://docs.rs/gltf/latest/gltf/animation/index.html)、[`animation::util`](https://docs.rs/gltf/latest/gltf/animation/util/index.html)、[`mesh::Reader`](https://docs.rs/gltf/latest/gltf/mesh/struct.Reader.html)。
- OBJ：[`tobj`](https://docs.rs/tobj/latest/tobj/)、[`Mesh`](https://docs.rs/tobj/latest/tobj/struct.Mesh.html)、[`LoadOptions`](https://docs.rs/tobj/latest/tobj/struct.LoadOptions.html)。
- VOX：[`dot_vox`](https://docs.rs/dot_vox/latest/dot_vox/)、[`DotVoxData`](https://docs.rs/dot_vox/latest/dot_vox/struct.DotVoxData.html)、[`SceneTransform`](https://docs.rs/dot_vox/latest/dot_vox/struct.SceneTransform.html)、[`Frame`](https://docs.rs/dot_vox/latest/dot_vox/struct.Frame.html)、[`Voxel`](https://docs.rs/dot_vox/latest/dot_vox/struct.Voxel.html)。
