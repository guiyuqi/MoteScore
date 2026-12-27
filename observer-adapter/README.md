# Observer 服务端计时适配文件

这里保存星尘谱 0.62.1 至 0.64.1 配套的实验服探针和解析器改动。工作区中运行的源文件位于 `mc-tools/servers/observer`，该目录在引擎 Git 仓库之外。这里按原目录结构归档对应文件，方便检出指定版本后复核。使用时需配套完整的 Observer 工具链、1.21.8 专用实验服和观察客户端。普通作品和发行的数据包不加载探针。

实验服状态检查会区分会话不存在与无权访问。遇到权限或未知错误时停止启动流程，避免改写运行中的探针和配置。

在引擎目录用下面的命令比较副本以及验证工作区的计时逻辑。诊断步骤见[播放时钟](../docs/CLOCK.md)。

```sh
for f in probe/Trace.java probe/LabAgent.java main.py lab.py test_lab.py clocktrace.py sampling.py server_probe.py test_server_probe.py telemetry.html timing_report.py
do
    cmp "observer-adapter/$f" "../servers/observer/$f" || exit 1
done
python3 -m unittest discover -s ../servers/observer -p 'test_server_probe.py'
python3 -m unittest discover -s ../servers/observer -p 'test_lab.py'
```

## 0.63.1 增补

同步部署、常驻包、续测凭证、主线程探针、JFR 分析与对应测试。使用工作区的完整工具链，先在实验服执行 `start --timing --jfr`，采集完成后趁专用服仍在运行时运行 `python3 mc-tools/servers/observer/jfr_report.py --snapshot sample`。传入 JFR 路径与对应采集 ZIP 或目录即可离线分析。保留时间轴同步误差和缺测，避免将同期事件直接视为根因。JFR 和实测原始数据留在本机。

## 0.64.1 服务端内存与隔离预览

[内存实验指南](MEMORY.md) 说明预览副本、JVM 配置、多组长测与恢复。工作文件在 `mc-tools/servers/observer`。此目录保存对应源码和测试。没有图形客户端时可以运行离线测试。

```sh
for f in lab.py clocktrace.py main.py memory.html memory_lab.py memory_report.py MEMORY.md test_memory.py probe/JfrMemory.java
do
    cmp "observer-adapter/$f" "../servers/observer/$f" || exit 1
done
python3 -m unittest discover -s ../servers/observer -p 'test_memory.py'
```
