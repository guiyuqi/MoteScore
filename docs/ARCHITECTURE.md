# Particle Engine · 正式架构（草案）

> 状态：核心技术路线已经用户确认；其余架构、Schema 与游戏运行时均为草案。
> 日期：2026-12-10。目标：Minecraft Java 1.21.8（数据包 81 / 资源包 64）。
> 2026-12-18 已有 0.3 桌面端、命令行、多效果共享工程、路径运动和实体绑定。本文描述长期规划，当前范围见 [项目入口](../README.md)。

## 1. 目标与边界

构建一个 Windows 优先的原生粒子效果编辑器与编译器，输出不依赖模组的 Minecraft Java 数据包及可选资源包。它同时包含：

- **App 运行时**：本地 Rust 桌面程序，无 HTTP 服务；
- **游戏内运行时**：输出数据包中的播放器，负责实例、时间推进、发射与清理；
- **共享效果核心**：同一份效果定义同时驱动 3D 预览和数据包编译。

最终观感受原版粒子、客户端设置与资源包影响；编辑器预览只是几何、颜色、时序和预算参考，不能替代用户实机判断。

### 非目标

- 不新增粒子 ID，不做 Shader、逐粒子物理或客户端回调；
- 不要求客户端或服务端安装模组；
- 不把 SVG、图片、模型或点云格式当作引擎内部效果格式；
- 不在本项目中创作 `white-scroll` 实际内容；
- 不在未经验证时承诺固定粒子规模下的客户端 FPS 或服务端 MSPT。

## 2. 已确认决策

1. 桌面端使用 **Rust + eframe/egui + wgpu**，Windows 优先，Linux 延后。（用户已确认）
2. 使用统一的 **EffectDocument → EffectIR**；长期目标为 Hybrid，第一条端到端切片使用 Baked。（用户已确认）
3. 新引擎核心与最终 App **不长期依赖 Python**；旧 Python FX 编译器用于迁移和对照测试。（用户已确认）
4. 代码、模板和设计资料位于 `mc-tools/particle-engine/`，工具示例仍属于 `mc-tools/examples/`。
5. 素材导入不预设单一格式；具体优先级属于本轮研究建议，详见 [IMPORT-FORMATS.md](IMPORT-FORMATS.md)，待用户审阅后再冻结。

对应 ADR：

- [0001 原生 Rust 桌面应用](adr/0001-native-rust-app.md)
- [0002 共享 IR 与 Hybrid 目标](adr/0002-shared-ir-hybrid-target.md)

## 3. 总体数据流

```text
手绘 / 参数生成器 / PNG / SVG / PLY / GLB / 旧版矩阵 JSON
                              │
                         导入与采样
                              ▼
                EffectDocument（版本化编辑真源）
             参数 / 发射器 / 几何来源 / 时间轴 / 输出
                              │
                    规范化、类型检查、校验
                              ▼
                       EffectIR（统一 IR）
          tick 时间、统一坐标、稳定 seed、静态/动态分类
                              │
          ┌───────────────────┼────────────────────┐
          ▼                   ▼                    ▼
   PreviewEvaluator      BakedCompiler       RuntimeCompiler
          │                   │                    │
          ▼                   ▼                    ▼
    EmissionFrame        静态帧函数          效果数据 + 通用播放器
          │                   │                    │
          ▼                   └─────────┬──────────┘
    wgpu 3D 视口                        ▼
                         DatapackArtifact + Manifest
                                       │
                         静态校验 / 真服测试 / 打包部署
```

**IR 是必须保留的架构接缝。** UI 不得直接拼 `.mcfunction`，预览不得另写一套与编译器无关的效果语义。

## 4. 核心模型

### 4.1 EffectDocument

适合人读、版本控制和编辑器撤销/重做的保存格式。它只描述可复用效果，不保存某次游戏播放的实例状态。

核心内容：

- `format`、`schema_version`、`minecraft_version`；
- 稳定效果 ID、名称、默认随机种子；
- 带类型和默认值的运行时参数声明；
- 以整数 tick 表示的时间轴；
- 一个或多个 Emitter；
- 每个 Emitter 的 Source、Schedule、Transform、Modifier 列表和 Output。

字段草案见 [EFFECT-SCHEMA.md](EFFECT-SCHEMA.md)，机器可检查结构见 `schema/effect-v1.schema.json`。

### 4.2 Source 与 EmissionSite

Source 是发射位置的来源，可以是显式点集、参数生成器或导入采样结果。**一个 EmissionSite 对应一条潜在 `/particle` 命令，不等于一颗粒子。** Output 中的 `count` 决定一次命令请求发射的数量。

初版导入默认将外部素材采样为内部点集，保留来源信息用于诊断；外部文件不是游戏运行依赖。非破坏性的“链接原素材并重新采样”可以作为后续功能，不影响第一版语义。

### 4.3 Value<T>

可动画或可绑定的字段统一使用三种形式：

- `const`：固定值；
- `keyframes`：按 tick 求值的动画值；
- `param`：引用 EffectDocument 中声明的运行时参数。

初版不包含任意表达式语言。这样可先保证类型安全、可序列化和编译分类，再按真实需求增加表达式。

### 4.4 EffectIR

IR 是规范化后的效果程序，至少保证：

- 时间统一为整数 tick，秒仅用于 UI 显示；
- 坐标统一为 Minecraft 方块单位与 X/Y/Z 约定；
- Transform 的应用顺序唯一；
- 所有参数引用都有类型，所有粒子 ID 和配置经过目标版本清单校验；
- 随机源由效果 seed、后端允许时的实例 seed、稳定 Emitter ID 和 EmissionSite 身份派生；Baked 若已展开随机结果则固定其编译 seed；
- 通过依赖图和发射点级能力分析标记 `bakeable`、`runtime_required` 或 `unsupported`，并记录原因；不是每个 Value 都能独立拆分；
- 诊断包含文档路径，不能只返回“编译失败”。

IR 不承诺等于 storage 布局。当前预算语义固定为**一个 EmissionSite 对应一条实际 `/particle` 命令**，编译器不得自行合并或拆分 Site；未来若引入 EmissionGroup 优化，必须先分别定义实际命令数与 Site 请求粒子数的计费和原子丢弃规则。编译器可以拒绝超预算输出，但不能静默改变发射语义。

## 5. 模块与代码组织

建议采用一个 Cargo workspace，初期保持少量深模块：

```text
mc-tools/particle-engine/
├── crates/
│   ├── fx-core/        文档、IR、求值、坐标、校验、预算统计
│   ├── fx-import/      图片、矢量、点云、模型与旧格式导入
│   ├── fx-compiler/    Baked/Runtime/Hybrid 与产物清单
│   ├── fx-cli/         无界面构建、检查和测试
│   └── fx-app/         egui 面板、wgpu 视口、编辑状态
├── runtime/            游戏内播放器模板
├── schema/             版本化 JSON Schema
└── tests/              测试文档、黄金产物与真服夹具
```

目录表示逻辑职责，不要求第一天就创建全部 crate。只有出现真实复用或依赖隔离需求时才继续拆分。

### 关键接口语义

- `fx-core`：文档/IR、规范化、求值、校验和统计；不知道 egui，也不直接操作游戏目录。
- `fx-import`：外部格式 → 内部 Source 或 EffectDocument 片段；返回采样报告和诊断。
- `fx-compiler`：IR + 编译选项 → 完整 Artifact；App 与 CLI 必须调用同一实现。
- `fx-cli`：自动化入口；不复制编译规则。
- `fx-app`：编辑命令、撤销/重做、面板、视口和任务调度；不拥有粒子语法规则。

## 6. App 架构

### 6.1 UI 与视口

- egui 负责项目、图层、Inspector、时间轴、诊断和预算面板；
- wgpu 负责 3D 视口，采用批量/实例化绘制，不用 egui 逐点画十万个图元；
- App 重绘频率与游戏固定 20 TPS 解耦；
- 预览使用程序化粒子外观，原版贴图和最终观感由实机确认。

### 6.2 编辑状态

UI 操作转换为 EditCommand，再修改 EffectDocument。撤销/重做基于这些编辑命令或文档快照，不能直接修改生成产物。

文档维护递增 revision。预览缓存至少由文档 revision、tick、预览参数和 seed 共同决定，避免修改后显示旧结果。

### 6.3 长任务

导入、编译、部署和大规模重新采样不得阻塞 UI 线程。第一版可先用同步实现建立正确性，但接口必须能返回进度、取消和诊断；达到性能阈值后移入工作线程，而不是让按钮直接执行不可中断的大任务。

## 7. 编译目标

### Baked

将固定值和时间关键帧展开为帧函数，由轻量播放器推进。它是最简单、最可调试的基线，也是 Runtime 不可用时的保底输出。

含运行时绑定的效果默认不能静默按默认值烘焙；只有用户显式选择“冻结参数”并确认冻结值时才允许生成专用变体。冻结后的参数和 seed 由 manifest 记录，不再对该变体暴露运行时修改能力。

### Runtime

将效果定义为数据，由通用播放器处理实例参数、跟随、调度和预算。具体宏、storage 与实体布局必须经 1.21.8 探针后冻结，见 [GAME-RUNTIME.md](GAME-RUNTIME.md)。

### Hybrid

在同一份 IR 上做依赖图和发射点级能力分析，不是另一套编辑格式，也不是要求用户预先选择项目类型。动态 Source 的数量/半径、动态 Transform 等会影响位置与 EmissionSite 身份，其相关发射链必须整体保留为动态或拒绝编译；静态 Output 不能脱离这些位置另行发射。只有依赖关系和后端组合能力都允许时，才可独立烘焙某个字段或片段。

## 8. 与现有 Python 工具链的关系

- `items`、`poses`、知识库、部署与通用真服工具继续使用现有 Python；
- 旧 `build_fx.py` 保留为 Legacy Matrix 对照实现，不能作为最终 App 的永久子进程依赖；
- 新旧编译器可对同一导入示例比较规范化发射结果和黄金产物；
- 开发期可调用 `mc.py server test/probe` 做验证，最终 Windows App 的基本编辑、预览、编译和打包不得要求安装 Python；
- 生成文件必须带生成标识和 manifest，不手改产物。

## 9. 性能与预算

预算分别跟踪：每 tick 命令数、请求粒子数、活跃实例数、force 发射数、函数/帧文件规模、服务端 MSPT 和用户客户端 FPS。请求粒子数按每个 EmissionSite 的 `count > 0 ? count : 1` 计算，避免把 `count=0` 的特殊单粒子模式误算成零。

旧编译器的 8192 格上限只是历史保护线，不是新引擎的性能证明。新预算先以可配置警告和测量报告出现，经过基准测试后再设置默认硬限制。

App 侧优先采用点批量缓存、实例化绘制和按需重算；游戏侧优先减少发射点、合理使用 `count`、距离剔除和预算统计，不假设 Runtime 解释一定比 Baked 快。

## 10. 验证与工作流

每个功能按以下顺序推进：

```text
规格/测试用例
  → fx-core 单元与属性测试
  → CLI 构建和黄金产物
  → 产物一致性 --check
  → 1.21.8 真服加载与行为探针
  → 现有 mc.py verify（涉及工作区项目时）
  → 用户实机确认观感
  → 更新 PROGRESS、相关规格和经验库
```

阶段划分：

1. **规格冻结**：架构、Schema、运行时语义、导入策略、验收用例；
2. **纵向切片**：一个环形效果完成 JSON → IR → Baked → 真服播放/暂停/清理，同时做 wgpu 与宏解释性能探针；
3. **原生编辑闭环**：文件、视口、时间轴、Inspector、撤销/重做和旧格式导入；
4. **Runtime/Hybrid**：实例、动态参数、跟随、预算和统计；
5. **素材与模块扩展**：按导入研究优先级增加格式和 Modifier；
6. **发布**：Windows Release、安装包，便携版与 Linux 延后。

每个阶段都有验收门，不以“代码已写”代替“真服行为已验证”。

## 11. 尚未冻结的事项

- 各参数生成器和 Modifier 的逐类型设置 Schema；
- 多效果 Project/效果库，以及 Compile/Deploy Configuration（预算、按 Effect 剔除等）的保存 Schema；第一片只需单 EffectDocument + 显式 namespace/输出目录编译选项；
- 大型点集的内联 JSON 与外部快照存储阈值；
- 游戏内函数路径、scoreboard、tag 和 storage 的物理布局；
- 跟随旋转、区块卸载、预算竞争的最终行为；
- 默认性能预算；
- 安装包技术。

这些事项不得被写成“已支持”，直到对应规格与探针完成。
