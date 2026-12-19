# 共享 IR 与 Hybrid 长期目标

状态：accepted（2026-12-10，用户确认）。

编辑器预览、静态函数导出和游戏内动态播放器如果各自理解效果字段，会很快产生语义漂移。决定以 EffectDocument 为编辑真源、EffectIR 为共享语义层，预览、Baked 和 Runtime 都从它派生；长期通过静态/动态分类实现 Hybrid，而不是维护第三套格式。

第一条端到端实现仍采用 Baked，以较低复杂度建立黄金产物和真服基线；Runtime 的宏、实体与 storage 成本必须尽早探针验证。该顺序是实施策略，不允许把 `frames + cells` 或静态常量限制反向固化进统一 IR。
