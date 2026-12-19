# 原生 Rust 桌面应用

状态：accepted（2026-12-10，用户确认）。

粒子引擎需要本地高密度 3D 预览、便捷文件访问和双击启动，用户明确不希望依赖 Web 服务。决定以 Rust + eframe/egui + wgpu 构建 Windows 优先的原生应用：egui 承担编辑器面板，wgpu 承担批量 3D 绘制。最终 App 的编辑、预览、编译和打包不依赖 Python；现有 Python 工具继续用于其他工作区功能、旧格式对照和开发期真服验证。

考虑过 Tauri/Electron、Qt/C++、Slint 与纯 wgpu UI。前两者分别不符合原生偏好或增加语言/构建复杂度；纯 wgpu UI 成本过高；Slint 暂不作为第一选择。该决策不排除后续增加 Linux 适配，但不要求第一版跨平台同时达标。
