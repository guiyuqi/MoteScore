# 万象 · 星裁

Studio 0.17.0 · Minecraft Java 1.21.8 · 3 个 Pattern · 23 个 Clip · 7 个阶段

## 从三种演示开始

在首页点「万象 · 星裁」，进入「排时间 → 阶段」。三条演示使用同一份 `verdict.scene.json`。右侧按钮会立即从头试播，保持工程里的默认入口不变。按 F6 看程序材质和余辉，Esc 返回。工具包 `previews/` 中有对应的三段静音录屏。

| 演示 | 进入分支的实播时间 | 结束时间 | 观察重点 |
|---|---|---|---|
| 正常释放 `normal` | 100 t 释放 | 240 t，12 秒 | 四星合拢，裁决之矛落地，168 t 触发 impact |
| 长时间蓄力 `long` | 400 t 释放 | 540 t，27 秒 | 6 轮蓄力，逐步出现四颗星核、月轮和日冕，468 t 触发 impact |
| 中途打断 `break` | 78 t 打断 | 142 t，7.1 秒 | 红蓝碎晶向外散落，取消落地事件 |

试一次手动施法。点「手动启动」，等到蓄力，拖动「蓄力等级」从 1 到 3，打开「日冕」。点「释放」或「打断」，留意下方回调记录。试播滑块只改变当前实例。阶段名字按钮允许直接跳到任意段落。点击标尺回到编辑定位，使用参数默认值。

**主轨时刻**用来确定发射内容，**实播时刻**记录该实例已经走过的 tick。比如长蓄力的实播 310 t 落在主轨 70 t。暂停会同时冻结两个时钟。已经发出的粒子继续自然消散。

## 在游戏中试玩

在 `samples/` 里选择 `verdict-normal-1.21.8.zip`、`verdict-long-1.21.8.zip`、`verdict-break-1.21.8.zip` 或 `verdict-manual-1.21.8.zip` 中的一份，放到世界的 `datapacks`，执行 `/reload`。四个包都包含所有分支，共用 `fxverdict` 命名空间，每个世界只启用其中一份。建议在空旷处启动，后退约 16 格，镜头对准上方约 4.5 格。

```mcfunction
/function fxverdict:spawn
```

各包的 `spawn` 默认入口不同。也可以在同一个包里逐次播放以下演示。

```mcfunction
/function fxverdict:demo/normal
/function fxverdict:demo/long
/function fxverdict:demo/break
```

用 `/function fxverdict:manual` 新建一个等待指令的实例。记下返回编号，在下面的命令中替换 `1`。逐条试用，释放与打断分开测试。

| 操作 | 命令 |
|---|---|
| 调整蓄力 | `/function fxverdict:set_param {id:1,param:"power",value:3}` |
| 开启日冕 | `/function fxverdict:param/solar {id:1,value:1}` |
| 暂停、恢复 | `/function fxverdict:pause {id:1}` 和 `/function fxverdict:resume {id:1}` |
| 释放或打断 | `/function fxverdict:release {id:1}` 或 `/function fxverdict:interrupt {id:1}` |
| 指定阶段 | `/function fxverdict:play_section {id:1,section:"charge"}` |
| 查询下一个主轨时刻 | `/function fxverdict:get/pos {id:1}` |
| 查询已播放 tick | `/function fxverdict:get/t {id:1}` |
| 查询参数值 | `/function fxverdict:get/param/power {id:1}` |
| 查询回调次数 | `/function fxverdict:get/hits {id:1}` |
| 立即清理 | `/function fxverdict:kill {id:1}` |

外部释放、打断和指定阶段会接管演示，取消剩余演示指令。释放与打断在进入释放段之前有效，重复下达不会重复开启该段。显式指定阶段允许回放，经过回调点会再次触发。暂停时下达跳转，恢复后才发射。查询无效编号返回 `-2147483648`。`attach` 仍跟随执行实体的位置，使用手动时钟，`detach` 解除绑定。只控制加载中的实例，切换包之前清理所有仍在蓄力的实例。

共享工程可单独发布 `verdict`。将以上入口的 `fxverdict:` 换成 `constellation:mcfx/scenes/verdict/`。完整工程的启动命令为 `/function constellation:mcfx/scenes/verdict/spawn`。

## 搭建同类场景

1. 放入八方星盘 `dial`、流光瓣 `plume` 和星核 `facet`。主轨长度 304 t。前 40 t 用半径展开地阵，40–100 t 让花冠、星核和外圈在循环两端回到相同尺寸。
2. 从「排时间 → 阶段 → 编辑阶段与回调」建立分界。已有阶段可拖动左边缘。分界改变播放路线，片段和事件仍留在原来的主轨时刻。第一次制作可以「套用蓄力模板」。
3. 设置实例整数参数 `power` 为 1 至 3，默认 2。四颗星核的发射条件是 2 至 3，月轮是 3 至 3。日冕的条件是 `solar` 为 1。只隐藏对应片段的后续发射，其他片段的时钟照常走。
4. 在「事件回调」添加 `impact`，将它关联到编排事件 `strike`。可以单独指定固定时刻。留空函数时仍会记账。想交给工程逻辑处理时，填写自己已有的函数 ID，例如 `boss:skill/impact`。此处只接受资源位置，由作者另行提供外部函数。发布精简包时须同时安装提供该函数的数据包。
5. 「演示指令」里填写实播时刻和跳转目标。长蓄力在 0、100、220 t 分别设置等级 1、2、3，在 280 t 打开日冕，400 t 跳到 `release`。选择「游戏接入」里的默认入口，保存后重建。
6. 「看负载」中的主轨分析覆盖全部创作内容与条件片段，包含互斥的结尾。检查各演示的实际时长、命令量与回调次数时，用命令行输出里的 `runtime.demos`。通过「看负载 → 实机」采集时选用有限时长的默认演示。

| 主轨范围，左闭右开 | 阶段 ID | 到达出口时 |
|---|---|---|
| 0–40 | awaken | 自动进入蓄力 |
| 40–100 | charge | 循环等待指令 |
| 100–148 | release | 聚星后进入降临 |
| 148–168 | fall | 落地 |
| 168–212 | impact | 进入余辉 |
| 212–240 | fade | 结束并清理 |
| 240–304 | interrupt | 独立的打断结尾，结束并清理 |

## 接入细节

每个游戏 tick 依次处理演示指令、锁定当前主轨位置、计算下一位置、发射、调用回调和清理。回调按列表顺序同步调用，执行者是实例 marker 或被绑定实体，执行位置为该实例原点。手动跳转在接下来的发射生效。请避免回调递归调用分发器。距离剔除、参数隐藏或没有粒子都不阻止回调。Studio 只显示记录，不执行游戏函数。

独立包的 `fxverdict.at` 记录本次主轨位置，`fxverdict.pos` 是下一位置，`fxverdict.id` 是实例编号，`fxverdict.last` 是最后一次回调的列表序号（从 1 开始）。实体上的实例分数在结束时清理。`/scoreboard players get #impact fxverdict.calls` 可检查该场景历次播放累计的冲击次数。示例只发出信号，不直接施加伤害。

当前支持最多 32 阶段、64 回调、8 个整数参数、8 条演示，每条最多 64 次参数设置和一次定时跳转。超范围值不写入。0.16 的曲线仍在编译时采样，任意逐粒子数值表达式尚未开放。阶段模式和全场循环互斥。

## 编译和实机复核

在工具包目录执行。省略 `--demo` 使用工程保存的入口，改为 `long`、`break` 或 `manual` 可以更换入口。

```powershell
.\mcfx.exe scene .\examples\verdict.scene.json --demo normal --namespace fxverdict --out .\verdict.zip
```

下表为 1.21.8 Observer 逐刻采样，计入 100 tick 余辉。每轮结束时剩余和队列淘汰均为 0。广角收到的实际包数与预编译命令数分别列出，不能把差值当作客户端队列淘汰。

| 演示 | 粒子命令 | 近景命令峰值/t | 广角收到 | 广角存活峰值 | 俯视存活峰值 |
|---|---:|---:|---:|---:|---:|
| 正常释放 | 150,316 | 1,277 | 150,299 | 12,567 | 12,438 |
| 长时间蓄力 | 378,271 | 1,526 | 378,254 | 14,201 | 本轮未测 |
| 中途打断 | 73,014 | 1,219 | 73,014 | 9,499 | 9,452 |

此处测量的是粒子发射与存活。服务器上的另一组测试用两枚实例和测试回调函数验证暂停、参数隔离、循环、释放、打断与清理。
