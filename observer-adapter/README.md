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

## 0.66.1 客户端对照

[客户端 JVM 对照](../docs/CLIENT-JVM.md)记录了专用端的启动方法和离线复算步骤。除本目录的服务端计时适配外，还需同步以下文件。客户端对照沿用完整工作区的 `review`、`stalls`、`frames` 和 Observer 采集模组。

工作区入口对 `client-study` 使用 `os.execv`，让采集程序处理 Ctrl+C 并完成 JVM 归档。若外部工作区的旧入口仍用 `subprocess.run` 启动，长测请直接运行 `python3 ../servers/observer/main.py client-study`。另一个终端可加 `--status 批次编号` 查询进度。

```sh
for f in client.py client.ps1 client_jvm.py client_study.py client_report.py client-study.html safepoint.py probe/ClientFlight.java test_client_jvm.py test_client_study.py main.py sampling.py
do
    cmp "observer-adapter/$f" "../servers/observer/$f" || exit 1
done
python3 -m unittest discover -s ../servers/observer -p 'test_client*.py'
```

### 服务端分配与后台长测

使用 [jobs](../docs/JOBS.md) 管理跨进程暂停和续测，通过 [allocation-report](../docs/ALLOCATION.md) 复盘已封存的服务端分配。客户端与隔离服务端可分别设置 JVM 对照组。沿用历史计划时，未指定服务端的批次采用 default。

### 0.68.1 内存页与标记成本

[内存页诊断与五组对照](../docs/PAGES.md)使用新的 `allocation_pages.py` 和 `probe/AllocationSites.java` 解析旧封存。独立的 `marker_study.py` 需要同一版控制包和计时探针。同步时包含新增文件，并保留工作区自己的入口说明。

```bash
for f in $(git ls-files observer-adapter | grep -v README.md)
do
    cmp "$f" "../servers/observer/${f#observer-adapter/}" || exit 1
done
python3 -m unittest discover -s ../servers/observer -p 'test_allocation*.py'
python3 -m unittest discover -s ../servers/observer -p 'test_marker_study.py'
```

若工作区入口尚未转交中断信号，可直接运行 `python3 ../servers/observer/main.py marker-study --help` 查看独立入口。

### 0.69.1 系统 I/O 与窗口呈现

[采样、复算和字段](../docs/IO.md)涵盖 Linux 服务端进程读写、系统压力以及 Windows 专用客户端的窗口状态与传输计数。可对同一组已封存的 client-study 调用 `io-report`。从引擎目录核对采样和报告源码。

```sh
for f in memory_lab.py client_study.py presentation.py allocation_report.py main.py io_report.py io-report.html test_io_report.py
do
    cmp "observer-adapter/$f" "../servers/observer/$f" || exit 1
done
python3 -B -m unittest discover -s ../servers/observer -p test_io_report.py
```
