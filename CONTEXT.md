# Particle Engine 领域词汇

本文只定义项目中的稳定概念，不记录实现方案。效果作者、编辑器、编译器和游戏内容作者应使用同一套词。

## 效果与素材

**Effect**:
可从 EffectDocument 编译、并可在游戏中创建一个或多个 Instance 的可复用粒子效果定义。
_Avoid_: 粒子文件、矩阵文件

**EffectDocument**:
Effect 的版本化编辑真源，包含参数、Emitter 和时间轴，不包含某次播放的运行状态。
_Avoid_: 场景文件、存档、运行时 storage

### 场景编排

**Pattern** 是编排视图里可反复引用的 Effect。一个 Pattern 可以同时出现在多个场景或同一场景的不同位置。

**Scene** 是由多个片段共用时间轴的场景。「主轨」指场景中按时间组织这些片段的编排视图。所有启用的片段在重叠时一起播放。

**Scene Clip** 是 Pattern 在场景中的一次引用，包含出场、源区间、重复、变换和优先级。「片段」在单效果动画编辑器中另指一段可复用的关键帧。

**视觉优先级** 约束自动分配时的画质取舍。是否允许移动出场时间单独由错峰窗口决定。

**观察位置** 是相对场景原点的模拟站位，用来估计各片段的距离分档。移动预览镜头只改变构图。

### 飞行与反馈

**Flight（飞行作品）** 保存一组可以共同排练的弹道、训练靶与反馈规则。每一路可以单独用于实战。

**Shot（飞行物）** 在一次发射中沿轨迹移动，拥有独立的发射者、追踪目标、命中记录和结束条件。弹体与拖尾是它产生的视觉效果。

**世界空间拖尾** 沿飞行物已经走过的路径按距离发射。**局部尾迹** 从当前弹体沿运动方向反向布点。

**接触事件** 记录本次命中实体或撞击方块时的位置。命中可穿透。事件的视觉反馈和玩法回调各自独立。

### 发射来源

**Source**:
Emitter 的几何或采样来源，例如显式点集、参数形状或导入结果；Source 本身不是粒子。
_Avoid_: 模型即效果、SVG 即效果

**EmissionSite**:
Effect 求值后的一次发射位置及其输出参数；一条游戏命令可从一个 EmissionSite 发射多颗粒子。
_Avoid_: 粒子、格子（除描述 Legacy Matrix 时）

**Asset Import**:
把外部素材转换为 Source 或 EffectDocument 片段的过程；导入格式不是 Effect 的保存格式。
_Avoid_: 直接打开即运行、格式即场景

## 时间与播放

**Tick**:
Minecraft 逻辑时间单位，目标为每秒 20 次；效果时序以整数 Tick 为准。
_Avoid_: 帧秒混用、渲染帧

**EmissionFrame**:
某个 Tick 对 Effect 求值得到的 EmissionSite 集合；它不是 App 的一次屏幕重绘。
_Avoid_: 画面帧、GUI 帧

**Instance**:
Effect 在游戏中一次播放所拥有的独立身份、时间、参数、变换和生命周期。
_Avoid_: 效果本身、全局标签组

**InstanceHandle**:
指向一个 Instance 的不可复用逻辑句柄；底层槽位复用时必须包含不同 generation，旧句柄不得指向新实例。
_Avoid_: 最近 marker、可复用旧 ID

**Burst Artifact**:
只对 tick 0 求值并立即发射一次的独立编译产物，不创建 Instance，也不是完整非循环效果。
_Avoid_: 单帧动画、完整 Effect 播放实例

**Attachment**:
Instance 与一个实体或固定世界参考之间的跟随关系。
_Avoid_: 烘焙坐标、父子模型

## 编译与执行

**EffectIR**:
EffectDocument 规范化后的统一效果语义，供预览和编译共同使用，不暴露具体游戏存储布局。
_Avoid_: mcfunction 字符串集合、预览点缓存

**Baked**:
把可由编辑时信息确定的发射结果预先展开为游戏函数的执行方式。
_Avoid_: 整个项目的永久格式、无播放器导出

**Runtime**:
保留需要在游戏播放时求值的数据，并由通用播放器解释的执行方式。
_Avoid_: App 运行时、模组运行时

**Hybrid**:
同一 EffectIR 中可烘焙部分使用 Baked、动态部分使用 Runtime 的组合执行方式。
_Avoid_: 第三套效果格式

**Legacy Matrix**:
现有 `content/fx/*.json` 的 `frames + cells` 格式及其 marker 播放约定，是新格式的导入来源之一。
_Avoid_: EffectDocument Schema 1

**RuntimeParameter**:
由 Effect 显式声明类型和默认值、可由游戏内 Instance 设置的命名输入。
_Avoid_: 任意 SNBT 注入、未声明变量
