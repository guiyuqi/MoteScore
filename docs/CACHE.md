# 开发磁盘与缓存管理

从 Minecraft 工作区根运行。首次检查宜先看路径、各卷可用空间和可回收对象估算。

```bash
python3 mc-tools/mc.py engine cache status
python3 mc-tools/mc.py engine cache trim
python3 mc-tools/mc.py engine cache clean
```

| 操作 | 效果 |
|---|---|
| `status` | 只读查看，不创建目标目录。可回收量扣除与保留程序共享的硬链接块 |
| `trim` | 达到预算时优先回收最近变动最早的一组编译对象，直至估计剩余低于阈值 |
| `clean` | 回收当前目标下全部符合规则的编译中间文件，保留命令行和 Studio 程序 |

成功执行测试后的自动回收按 `trim` 规则处理，Windows 发行构建成功后按 `clean` 规则处理。可通过 `MCFX_KEEP_CACHE=1` 暂停自动回收。手动命令独立生效。

## 改用另一块磁盘

默认根目录为 `mc-tools/.research`。若要把后续 Cargo 产物放在其他磁盘，可在当前终端指定一个绝对路径，例如在已挂载 D 盘的 WSL 中执行以下命令。

```bash
export MCFX_BUILD_CACHE=/mnt/d/Development
export MCFX_CACHE_BUDGET_MIB=3072
python3 mc-tools/mc.py engine cache status
```

目标为该路径下的私有子目录 `motescore-targets`，首次构建时创建并写入归属标记。已有同名目录缺少标记时，换一个父目录，工具不会接管原有文件。目标文件系统需支持 Cargo 构建、执行和文件锁。Rust 工具链、依赖下载、样例缓存、临时文件、实机记录和发行包保持原位。改路径只影响后续构建及回收，旧缓存不会自动迁移或删除。如要查看旧位置，先撤销设置。

```bash
unset MCFX_BUILD_CACHE
python3 mc-tools/mc.py engine cache status
```

`MCFX_CACHE_BUDGET_MIB` 默认为 2,048 MiB，使用非负整数。设为 0 表示每次成功后回收全部允许对象。预算用于构建结束后的回收，构建期间可能临时超过该值。

## 磁盘预检与保护

构建前检查工作目录、迁移后的目标卷以及 WSL 已挂载的 Windows C 盘。可用空间少于 2,048 MiB 时提示，低于基础构建要求的 512 MiB 时提前停止。有更大空间要求的命令另行检查。C 盘未挂载时会提示无法测量。WSL 内部删除对象后，虚拟磁盘中可用空间会增加，Windows 宿主的剩余容量可能不变。

只处理带有 Cargo 签名的 `particle-target` 与 `studio-test` 里已知配置的构建对象。清理先检查原工作区锁、迁移目标锁和已有的 Cargo 锁，再核对整个回收清单。遇到使用中的锁、链接、嵌套挂载、签名不符或混入工程与采集标识时停止。自动回收失败会保留提示，不影响已经完成的构建。请将自己的文件放在 Cargo 私有目录之外。其他发行归档独立由 `python3 mc-tools/mc.py engine archives status` 查询。
