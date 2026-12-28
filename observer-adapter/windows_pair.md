# 0.73.1　同一台机器上的 Windows 与 WSL 收包对照

这组工具用于复测专用 Observer 的长收包间隔。它按顺序启动两份临时 Java 1.21.8 服务端，使用同一台 Windows 客户端、同一处场地和同一个独立粒子包。两份服务器只绑定 `127.0.0.1:25567`。Observer 的采样模组检查该地址。端口被占用时请先核对实验室状态。

## 运行一次

在完整工作区根执行以下命令。需要 Windows 和 WSL 的 PATH 分别可找到 Java 21，WSL 需要 javac 和 jar。原服和专用预览服都应已停机。预览目录需要有已接受的 EULA、studio 灯光场地，以及在此场地加入过游戏的普通 MCFXObserver 玩家记录。

若已打开带网络诊断的普通 Observer 并停留在主菜单，可跳过客户端启动命令。请保持已启动的客户端，脚本结束后仍可继续使用。不要打开光影，避免将客户端渲染的变化也带入对照。

```sh
export MCFX_PREVIEW=1 MCFX_TIMING=1 MCFX_TRANSPORT=1
unset MCFX_JFR MCFX_PROBE_BASIC MCFX_MARKER_CONTROL MCFX_SHADER
python3 mc-tools/mc.py server lab client --client-jvm default
out=mc-tools/.research/pair-731-$(date +%Y%m%d-%H%M%S)
python3 -B mc-tools/servers/observer/windows_pair.py --output "$out" \
    --pack mc-tools/particle-engine/dist/thin73-1.21.8.zip --runs 3
```

默认从 WSL 开始，每端 3 轮。使用相同的侧面镜头、3.15 格对焦高度和结束后 80 刻的尾段。《疏而不断》每轮应收到 948 个粒子包，记录 320 刻。使用 `--first windows` 和另一个新目录复测，可以观察启动顺序和客户端预热的影响。可选 `--view`、`--aim`、`--runs`。运行器自己持有实验室锁和构建锁，外面不用再套锁。

## 读取结果

- `plan.json` 保存两端 Java 版本、服务端参数、原始预览世界和两端共用初始副本的摘要。两端用 G1、512 MiB 初始堆、3 GiB 上限、4 个 JVM 可见处理器和 Java NIO 传输。镜像中的游戏目录、计时插件和命令参数来自同一份模板。
- `wsl/` 和 `windows/` 各有 `live-N/raw.json`、`live-N/camera.json` 及该端的 `mcfx-clock.tsv` 和 `mcfx-gc.log`。如启用内存日志，也保存 `mcfx-memory.log`。两端各自独立计算时钟间隔，不直接相减绝对时间。自动存档照常运行。双端都关闭基于 Linux 单调时间的自动存档预测，并记录每刻实际存档耗时。
- 单端服正常退出、玩家退出世界后才写该端的 `verified.json`。只有两个阶段的客户端进程、镜头、显示参数与逐刻收包序列一致，且观察者没有驱逐或尾段残留、时钟完整、原预览世界未变化时才有 `pair.json`。一次异常间隔会留在报告中，不会使一轮真实采集变成缺失样本。
- 一端复现、另一端未复现能提示下一步的方向。运行时发行版、系统调度、WSL 转发和客户端冷热状态仍可能影响结果。短时间都未复现时继续保留原告警。对照数据本身无法证明网络链路或某个系统组件导致了延迟。

## 隔离与中断

两端不启用 RCON 和查询接口。只允许预览服中登记的专用观察玩家进入，临时世界排除玩家存档、统计、成就和旧数据包。取样和退出只通过本进程创建的 Java 控制台发送指令。脚本不会改防火墙、关闭其他 Java 进程、向既有实验服发命令或重写其配置。

WSL 临时目录在结果目录下，Windows 临时目录在当前用户的本地 %TEMP% 下。只在所启动的进程已退出后清除本次镜像。取消时可对运行器发送一次 SIGTERM，给服务器留出存档时间。若进程退出状态无法确认，则保留该目录并取消后续切换。已完成轮次仍可检查，未完成的目录不要复用为新试验。

离线验证可在 `mc-tools/servers/observer` 下执行 `python3 -B -m unittest test_windows_pair`。

两端均给临时测试进程传入 `-Djdk.net.unixdomain.tmpdir=.`，只影响本轮独立工作目录。部分 Windows Java 21 环境默认临时目录下的 NIO 选择器无法创建内部管道，报 `Unable to establish loopback connection`。不修改系统临时目录、代理或防火墙。
