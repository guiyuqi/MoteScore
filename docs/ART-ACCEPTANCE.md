# 艺术创作版本验收

从 0.38 起，交付一套能由创作者重做、比较、修改和导出的完整作品。下面用 0.38 的路径和命令示范，后续版本替换为本轮作品、测试名和档案目录。

## 1　从空白创作

- 在首页新建空白画布，完成命名、造型、编辑、动画、预览、保存和原版数据包导出。演示用到的操作都要能在图形界面找到。在文档里写清顺序、时间点和操作位置。
- 用 Studio 的鼠标与键盘事件重做代表作。允许自动化指定临时输出目录和计算落笔位置。作品数据由界面产生，重新保存的 `.mcfx.json` 应与留档一致。再次打开后切换工具、拖动时间轴，确认不会无意修改工程。
- 试完整一次撤销与恢复。覆盖正在拖动时取消、跨图层或跨曲面的操作和错误输入。新功能进入现有工作流，超预算与不可应用的条件应出现在对应工具旁。

### 从 0.85 起另做一件自由作品

八件作品按教学步骤从空白重做。另开一张空白画布，使用普通创作工具完成第九件自定义作品。全程不用作品专用按钮、示例工程、导入的模板、MCP、源码注入或手写命令。通过 GUI 创建、命名、编辑、回放、保存、独立导出和重开，检查核心操作可以脱离样例使用。报告分开列出教程复现、自由创作、Windows 操作核查和实机拍摄各自的覆盖范围。

## 2　保留对照和预算

- 同时交付完整版、简约版和上一版相关作品的可编辑真源。先尝试复用已有点数，列出峰值、全程发射量、压缩包大小和差异。简约版说明保留了哪些动作与轮廓。
- 验证单项改进时制作单变量对照。回环与流光的创作参数只相差沿线环行方式，测试还会逐刻确认发射位置和其他色层相同。微光用来观察密度差异。
- 旧档案绑定当时的原始包和校验值。换编译器时保留旧包，另行比对重编后的函数。保留未优化真源。开启质量预算后单独说明预估口径和抽稀效果。

## 3　实机与分析

在相同的 Java 版本、场地、灯光、粒子设置和相机位置，用专用 Observer 采集正面、侧面、近景及俯视。逐刻模式用于选定动作的画面对照，实时模式用于观察存活峰值、帧耗时、收包间隔和播放异常。采集包含结束后的尾段。保存原始记录、机位和包哈希，提供离线对照和实机短片。短片按实际录制方式标示帧率与合成方式。

逐刻核对编译器发射预测、游戏收包和请求量，检查粒子驱逐、结束残留与警告。异常时保留首测，在相同机位复测，报告各轮数值。把编辑器推算、客户端计数和画面观察分开说明。结束后恢复实验环境。

## 4　回归和交付

在引擎目录使用下列检查。跨版本实测目录通过环境变量显式指定。缺少环境变量时档案测试会跳过，不能计为已复核。

```bash
cargo test --manifest-path desktop/Cargo.toml --locked gui_only_from_blank
cargo test --locked --test weave
MCFX_FAN_STUDY="$PWD/dist/studies/fan" \
MCFX_GLOW_STUDY="$PWD/dist/studies/glow" \
MCFX_WINGS_STUDY="$PWD/dist/studies/wings" \
MCFX_PETAL_STUDY="$PWD/dist/studies/petal" \
cargo test --locked --no-fail-fast
cargo run --locked --example continuity > dist/studies/fan/continuity.json
python3 examples/glow_report.py --fan
```

本轮的 [创作脚本](../desktop/src/studio/creation.rs)、[制作手册](../examples/FAN.md)、[跨面回归](../tests/weave.rs) 与 [实机档案回归](../tests/wings.rs) 一起维护。

交付前检查完整的引擎、桌面和 Observer 测试、格式、静态分析、Schema、工作区验证与原版服务器加载。核对 Windows 包、桌面窗口、示例工程和实机对照资源。按版本保存交付物，核验档案后清除可再生缓存和本轮重复文件。将已知限制、复测结论和验证方法写入交接文档与经验库。


## 5　0.39 复现记录

[从空白制作飞金、疏金和鳞光](../examples/GILT.md) · [飞金离线对照](../dist/studies/gilt/index.html) · [曲面发射回归](../tests/release.rs)

在引擎目录运行。下列回归需要五个版本的完整实机档案。GUI 重做测试以正常模式执行，清除临时采集用的环境变量，确保保存结果与留档字节比对。

```bash
unset MCFX_GUI_CAPTURE MCFX_NEW_ONLY
export MCFX_PETAL_STUDY="$PWD/dist/studies/petal"
export MCFX_WINGS_STUDY="$PWD/dist/studies/wings"
export MCFX_GLOW_STUDY="$PWD/dist/studies/glow"
export MCFX_FAN_STUDY="$PWD/dist/studies/fan"
export MCFX_GILT_STUDY="$PWD/dist/studies/gilt"
cargo test --locked --no-fail-fast
python3 ../mc.py test engine --desktop
cargo run --locked --example continuity > "$MCFX_GILT_STUDY/continuity.json"
python3 examples/glow_report.py --gilt
```

复核旧作时使用各组 `legacy` 内的原始 ZIP 和 `plan.json` 的 SHA-256，另行对照当前编译器生成的所有函数。复测记录在各组 `recheck.zip` 和 `recheck.json`。展页重建会检查首测与复测的逐刻指令、请求量、存活峰值、最大收包间隔、驱逐及结束残留。归档齐全时无需启动游戏。

如要重新拍摄，请在独立工作副本建立空的 `dist/studies/gilt`，避免覆盖旧档案。先放入已核验的旧包与新包，依次运行以下三组。下面假定旧包已放在相应组的 `legacy` 目录。把三条命令输出的采集目录按顺序交给 `examples/glow_report.py --gilt`。使用之前的 `continuity` 命令先生成覆盖表。

```bash
shots=0,14,24,34,42,53,60,65,72,76,78,79,80,81,82,84,95,105,114,116,127,139,151,161,172,183,212
for pair in "full fan gilt" "lite silk fleck" "wings halo scales"; do
  read -r group base next <<< "$pair"
  python3 ../mc.py server lab profile "dist/studies/gilt/$group/legacy/$base-1.21.8.zip" \
    "dist/$next-1.21.8.zip" --views front,side,detail,top --lighting studio \
    --aim 3.15 --ticks "$shots" --tail 40 --runs 1
done
python3 examples/wings_film.py gilt
# 完成三组采集的导入后，补测指定机位
python3 examples/gilt_recheck.py wings front
python3 examples/gilt_recheck.py lite top
python3 examples/gilt_recheck.py full detail
python3 examples/glow_report.py --gilt --bundle dist/MCFX-Observer-0.39.0-gilt.zip
```

以默认配置验证星图工坊，另在临时副本中按「飞金 → 疏金 → 全部 → 飞金」切换范围。每次用 `mcfx project --project DIR --check` 核对，切换前后对全部 `content` 文件逐一校验。完整构建的函数规模与默认工程分别统计。报告中的服务器启动耗时只对应本次实际加载的配置。

## 6　0.40 复现记录

[手册](../examples/FIREFLY.md) · [三组离线实测](../dist/studies/firefly/index.html) · [工作区交付](../WORKSPACE.md)

三件作品都从「空白造型」制作，按鼠标和键盘事件完成发射设置、联合预留、保存、导出。回归时不设置 `MCFX_GUI_CAPTURE` 或 `MCFX_NEW_ONLY`。保留 0.39 的五种旧包，共六份副本，分别位于 `gilt` 三组的 `legacy` 和 `firefly` 两种底稿对应的 `legacy` 目录，朝露用于两组。旧包先校验采集时的哈希，再逐文件比对当前编译器的产物，仅允许清单的编译器版本变化。

```bash
cargo test --manifest-path desktop/Cargo.toml --locked gui_only_from_blank
cargo test --manifest-path desktop/Cargo.toml --locked stream_
cargo test --locked --test release
export MCFX_PETAL_STUDY="$PWD/dist/studies/petal"
export MCFX_WINGS_STUDY="$PWD/dist/studies/wings"
export MCFX_GLOW_STUDY="$PWD/dist/studies/glow"
export MCFX_FAN_STUDY="$PWD/dist/studies/fan"
export MCFX_GILT_STUDY="$PWD/dist/studies/gilt"
export MCFX_FIREFLY_STUDY="$PWD/dist/studies/firefly"
cargo test --locked --no-fail-fast
python3 examples/glow_report.py --firefly
```

重新采集请用独立副本，保留 0.39 原包。沿用上节 27 个采样刻和四机位。单轮包含 184 刻作品和 40 刻尾段。三组顺序为 `full pollen firefly`、`lite pollen ember`、`wings scales stars`。把上节循环中的 `studies/gilt` 改成 `studies/firefly`。下列命令在新采集目录上执行，按实际输出替换三个路径。

```bash
python3 examples/glow_report.py --firefly "$FULL" "$LITE" "$WINGS"
python3 examples/wings_film.py firefly
python3 examples/gilt_recheck.py --firefly full top
python3 examples/gilt_recheck.py --firefly wings top detail
python3 examples/glow_report.py --firefly --bundle dist/MCFX-Observer-0.40.0-firefly.zip
```

首次异常和补测均需留档。0.40 首测中朝露俯视、鳞光俯视、星屑近景出现超过 100 毫秒的收包间隔。每个机位的两件作品各补测两轮，鳞光近景第二次补测又出现 193.63 毫秒间隔。逐刻发射量、客户端存活峰值和实时帧率分开报告。

## 7　0.41 复现记录

[引星、疏星、直升和归萤的制作手册](../examples/RIVER.md) · [三组四机位对照](../dist/studies/river/index.html) · [轨迹回归](../tests/river.rs) · [工程引用回归](../tests/publish.rs)

在上节六个实机档案变量的基础上追加第七组。清除临时录制用变量后，桌面测试会以鼠标、键盘事件从空白命名、制作、保存、导出，再逐字节核对真源。灯河三份在 `gui_only_from_blank_river`，归萤与流萤在 `gui_only_from_blank_ink`。另测比例末端、控制点、局部重播、撤销、资产面板、主轨往返和外部版本冲突。

```bash
unset MCFX_GUI_CAPTURE MCFX_NEW_ONLY
export MCFX_RIVER_STUDY="$PWD/dist/studies/river"
cargo test --manifest-path desktop/Cargo.toml --locked gui_only_from_blank
cargo test --manifest-path desktop/Cargo.toml --locked motion41
cargo test --locked --no-fail-fast
python3 examples/glow_report.py --river
```

单变量对照逐刻核对发射位置以外的输出、主体位置和脱离起点。「疏星」与「直升」相差一条引导行为。「归萤」相对 0.40「流萤」也只添加一条引导行为。0.40 旧包保存在 `studies/river/flower/legacy` 和上一代档案的对应 `legacy` 目录。旧包以采集摘要校验，与新版重编结果逐文件比对，只有清单内的编译器版本允许不同。

新采集使用独立的输出副本。用 0.39 节的灯光、机位、27 个采样刻和 40 刻尾段，依次采集 `full reed river`、`lite drift reed` 和 `flower firefly home`。前两组使用当前包，第三组 A 使用 0.40 原包。每个机位分别完成一轮逐刻和一轮实时。中断时只接纳机位、数据包、采集计划一致的完整轮次。视口预览使用的轨迹与原版烘焙共享缓存，游戏画面另由客户端采集。

```bash
python3 examples/glow_report.py --river "$FULL" "$LITE" "$FLOWER"
python3 examples/wings_film.py river
python3 examples/gilt_recheck.py --river flower side
python3 examples/gilt_recheck.py --river flower side --quiet-check
python3 examples/glow_report.py --river --bundle dist/MCFX-Observer-0.41.0-river.zip
```

上面两轮追加测量用于本次侧面长间隔案例。先保留首轮与常规复测，再停止并行构建后运行带 `--quiet-check` 的命令。该选项为第二组数据另取文件名，未主动控制外部进程。原始记录为各组的 `profile.zip`，追加测量为 `flower/recheck.zip` 和 `flower/quiet.zip`。实测网页会核对这两组逐刻记录及首测摘要，便携 ZIP 只带实际使用的 648 张图、统计、计划、网页和影片。重新生成便携包时选新文件名，保留已交付的包。

## 8　0.42 · 运动节奏与同步

[合星、一线与萤点同步制作手册](../examples/TEMPO.md)记录了从空白操作的顺序，四个新增作品均由鼠标和键盘事件重做。执行桌面完整测试会逐字节比较保存结果，并验证实际导出、空白起点、重开不改动、曲线与视口编辑、取消、跨层接力、撤销和重做。使用 `tempo42` 过滤可单测节奏相关操作，`gui_only_from_blank_tempo` 覆盖灯河三件，`gui_only_from_blank_ink` 包含同步归萤。

`tests/tempo.rs` 逐刻比较引星与等距、引星与合星、疏星与一线、归萤与同步版。原始四份灯河和花信真源保持不动。多段曲线另用高密度三维积分核对反查距离，零长度、定速尾步、单拍、跨拍、停驻和截断各有断言。共享动作在同类行重排后检查局部时钟、宽度、目标和删除冲突。

沿用 0.39 的灯光、机位、27 个采样刻和 40 刻尾段。四组按 `full even tempo`、`meter river even`、`lite reed line`、`flower home chime` 排列。后三组 A 使用各自 `legacy` 下带原始摘要的 0.41 包。逐包对照本版重编的全部文件，允许清单内编译器版本不同。使用新目录采集与打包，保留已交付的档案。

```bash
python3 examples/glow_report.py --tempo "$FULL" "$METER" "$LITE" "$FLOWER"
python3 examples/wings_film.py tempo
python3 examples/gilt_recheck.py --tempo full front
python3 examples/gilt_recheck.py --tempo lite front
python3 examples/gilt_recheck.py --tempo flower front detail top
python3 examples/glow_report.py --tempo --bundle dist/MCFX-Observer-0.42.0-tempo.zip
MCFX_TEMPO_STUDY="$PWD/dist/studies/tempo" cargo test --locked --test wings tempo_pairings
```

复查已有记录只需执行 `python3 examples/glow_report.py --tempo` 和档案测试。全量回归还需同时设置前七代的环境变量。离线网页覆盖 16 个组别与机位组合，交付包只带所用 864 张图、计划、统计、复测数据和影片。原始轮次留在工作区的 `profile.zip` 与 `recheck.zip`。恢复原部署发生超时的轮次保留日志，确认原包、播放入口与场地后重新录制完整一组。

## 9　0.43 编队与到达造型

[星冕、月弧和凝露制作手册](../examples/CROWN.md) · [视口工作流](images/crown.png) · [引擎测试](../tests/formation.rs) · [三组实机对照](../dist/studies/crown/index.html)

- 在没有采集环境变量的情况下复演空白创作。灯河两件作品在 `gui_only_from_blank_crown43`，凝露在 `gui_only_from_blank_ink`。用 `formation43` 检查跨层一次撤销和恢复、手柄拖动与取消、间距建议、到达柱跳转及自制作品重开。检查 960 × 640 和 1280 × 800 两种窗口。
- 分别对照合星、一线和归萤同步版。去掉 ID、名称和编队，三份新作与各自旧作相同。逐刻核对命令数、序号、颜色与尺寸，核对同一时钟的落点时刻。另查重放和早退后编号稳定、过密图层、移动曲面与 512 点分析上限。
- 采集前保存 0.42 当时的三个原包到各组 `legacy` 子目录，0.42 展页的四组旧包同时按当时的哈希保存。初测每件作品四个机位，每机位逐刻与实时各一次。取样 0、14、24、34、42、53、60、65、72、76、78、79、80、81、82、84、95、105、114、116、127、139、151、161、172、183、212。摄影棚灯光、3.15 格对焦、40 刻尾段与前版相同。首测未触发超过 100 毫秒的收包间隔复测条件。
- 观察几何与原版余辉的差别。星冕第 80 刻 80 点会合，第 84 刻余下 68 点，不能把旧粒子在画面中的残留当成仍重合。凝露第 183 刻六颗新到、一颗较早抵达，场景末拍以 6 记入柱图。

从引擎目录复核已有档案。以下命令不会启动 Observer。首次归档可在 `--crown` 后传入三份原始采集目录，依次为 full、lite、flower。实机录片用 `python3 examples/wings_film.py crown`，离线包仅在目标尚不存在时用 `--bundle dist/MCFX-Observer-0.43.0-crown.zip` 生成。

```bash
unset MCFX_GUI_CAPTURE MCFX_NEW_ONLY
for key in PETAL WINGS GLOW FAN GILT FIREFLY RIVER TEMPO CROWN
do
  export "MCFX_${key}_STUDY=$PWD/dist/studies/${key,,}"
done
cargo test --locked --no-fail-fast
python3 ../mc.py test engine --desktop
python3 examples/glow_report.py --crown
```

交付离线页包含 648 张实机截图和 192 帧近景，四机位浏览共 12 种组合。完整的逐刻和实时采集档案保留在 `dist/studies/crown/{full,lite,flower}/profile.zip`。用归档记录逐刻比对后，再清理采集服务产生的同内容副本。

## 10　0.44 连续编队与造型关键帧

[星绽、月弦和露华制作手册](../examples/ASTER.md) · [视口与寿命提示](images/aster.png) · [造型回归](../tests/sequence.rs) · [Observer 对照](../dist/studies/aster/index.html) · [近景影片](../dist/studies/aster/aster.mp4)

1. 从空白命名、造型、预览、保存和导出。Studio 通过鼠标和键盘复演 `gui_only_from_blank_aster44` 和 `gui_only_from_blank_ink`，无采集变量时校验存档与留样完全相同。用 `sequence44` 检查旧编队加轨与配对、从侧栏复制和删除、时间轴切帧及拖动、视口拖动、取消和撤销。1280 × 800 与 960 × 640 各检查三件作品和首页。
2. 从星冕、月弧和凝露分别制作星绽、月弦和露华。剥离名称、ID 与 `formation.track` 后比较文档。按刻倒序核对原作与新作的图层、序号、颜色、尺寸、发射量、非编队位置及引导批次。检查五种位置对应与七种过渡的组合、非法配置、短寿命空缺和停留段。
3. 使用同一摄影棚和 3.15 格对焦高度，正面、侧面、近景、俯视逐刻与实时各播放一轮。两个版本每轮 184 刻加 40 刻，逐刻收包、请求量、编译器结果必须一致，检查结束残留与驱逐。原始档案在 `dist/studies/aster/{full,lite,flower}/profile.zip`，原版数据包在各组 `legacy` 下。0.43 的实测影片同时绑定自身留档的星冕原包。
4. 0.44 的 27 个取景刻为 `0,14,42,53,60,65,72,76,78,79,80,82,84,86,88,90,92,95,98,105,114,127,150,177,180,183,212`。首测凝露俯视最大收包间隔 152.45 毫秒，按同机位双版本复测两轮。四轮复测最大间隔均低于 59 毫秒，保留首测和 `flower/recheck.{zip,json}`。没有据此推断间隔异常的原因。
5. 复核星图工坊的共享行为和局部覆盖。单件切换、全量构建、回到星绽后对 156 份素材复核哈希。最终 Windows 包逐件编译并校验 24 个示例，与留档独立包逐文件比对。实测页需在桌面宽度与 390 像素宽度可浏览，检查所有 12 个机位组合、切刻与图像尺寸。

从引擎目录复核已有留档，不启动游戏。第一条命令也会跑旧作图形界面复演。离线页更新可用最后一条命令，新增 `--bundle 目标.zip` 可输出到新文件。

```bash
cargo test --manifest-path desktop/Cargo.toml --locked gui_only_from_blank
cargo test --manifest-path desktop/Cargo.toml --locked sequence44
cargo test --locked --test sequence
for name in PETAL WINGS GLOW FAN GILT FIREFLY RIVER TEMPO CROWN ASTER
do
    export "MCFX_${name}_STUDY=$PWD/dist/studies/${name,,}"
done
cargo test --locked --no-fail-fast
python3 examples/glow_report.py --aster
```

首次采集时，在 `--aster` 后按 full、lite、flower 的次序提供三个采集目录。用 `python3 examples/wings_film.py aster` 采集六轮近景，必要时用 `python3 examples/gilt_recheck.py --aster flower top` 复测，已有档案请留存。离线包包含 648 张截图和 192 帧影片，完整收包日志留在工作区。

## 11　0.45 造型驻留与粒子接力

[长明、六芒与凝光](../examples/EVER.md) · [界面](images/ever.png) · [逐刻回归](../tests/stay.rs) · [实机对照](../dist/studies/ever/index.html)

1. 从空白命名，鼠标和键盘复演灯岸、月色、星芒、曲面花和编队练习。核对保存、导出副本及示例文件逐字节一致。另测手动加删驻留、拖动条尾和视口手柄、框选、笔刷、Esc 取消和单次撤销。首页可直接打开长明的第 97 刻，旧快捷入口继续可点。
2. 保留星绽、月弦、露华的真源与 0.44 独立包，按 184 刻倒序对比三组逐刻发射，逐层检查输出与负载。长明第 90–99 刻的 18 个位置始终对应同一批金点。第 97 刻共享星芒 11 点，星芒保留 53 点。测试严格保留量、额外发射、缺口、手绘优先级、抽稀、跨帧冲突与时间线截断。凝光末拍 7 个位置到达且活至第 183 刻。
3. 1.21.8 摄影棚对焦高度 3.15，正面、侧面、近景、俯视各跑逐刻和实时两种播放。每轮 224 刻，含 40 刻尾段。逐刻取景 `0,14,42,53,60,65,72,76,78,79,80,84,88,90,92,94,95,96,97,98,99,105,150,177,180,183,212`。48 轮首测、648 张截图，六轮近景各 32 帧合成 192 帧短片。首测露华俯视最长收包间隔 429.22 毫秒，按同一机位复测露华和凝光各两轮，四轮最长 70.03 毫秒。保留异常记录与 `flower/recheck.zip`，不替换首测。原始证据在 `dist/studies/ever/{full,lite,flower}/profile.zip`，各组旧数据包在各自的 `legacy`。
4. 星图工坊轮换九件作品，切到全部后再切回长明，每步核对 159 份素材。检查 52 份独立源、72 份工程源及 4 份行为资产。Windows 桌面目录需可直接启动，27 个示例在 Windows 编译和复核后与随附包逐文件对比。离线页按 12 种作品与机位组合检查图像与步进，另查 390 像素宽度。

以下命令只复核已有证据。第一次收集时，给最后一条命令按 full、lite、flower 顺序提供三份采集目录。实机近景用 `python3 examples/wings_film.py ever`。对超过阈值的俯视机位用 `python3 examples/gilt_recheck.py --ever flower top` 单独保留结果。交付时给报告命令增加 `--bundle 新文件.zip`。

```bash
cargo test --manifest-path desktop/Cargo.toml --locked gui_only_from_blank
cargo test --manifest-path desktop/Cargo.toml --locked stay45
cargo test --locked --test stay
for name in PETAL WINGS GLOW FAN GILT FIREFLY RIVER TEMPO CROWN ASTER EVER
do
    export "MCFX_${name}_STUDY=$PWD/dist/studies/${name,,}"
done
cargo test --locked --no-fail-fast
python3 examples/glow_report.py --ever
```

## 12　0.46 跨关键帧接力与离场编排

[星落、余芒与风种](../examples/METEOR.md) · [操作界面](images/meteor.png) · [离场回归](../tests/departure.rs) · [实机对照](../dist/studies/meteor/index.html) · [近景](../dist/studies/meteor/meteor.mp4)

1. 在 Studio 从空白开始，用鼠标和键盘完成三件作品的命名、创作、保存和数据包导出，核对真源字节。再分别从长明、六芒、凝光使用编队练习，除名称和 ID 外与留档完全相同。检查首页、离场的添加与移除、三维手柄、框选、延迟笔刷、自由段紫点、Esc 取消、单次撤销与恢复。
2. 在 184 刻内逐刻对照旧作与新作的发射数，逐层核对负载，核对关键帧之间的对应关系、位置、外观、交界刻唯一性和装饰层余量。单独修改一处延迟与偏移，确认其他位置保持原样。把所有运动预设接到同一目标，验证落点和预算。保留原版真源与 0.45 原包。第 80 刻会合的星落灯岸第 100–106 刻需调配 78 点，末端 6 点。预算耗尽时保留首个缺口。已指定时刻的造型帧不能被自动前移。
3. Java 1.21.8 摄影棚，灯光 `studio`，对焦 3.15。各版正面、侧面、近景、俯视，逐刻和实时各一轮。每轮 224 刻含尾段 40 刻，取景 `0,14,42,53,60,65,72,76,78,79,80,84,90,94,97,98,99,100,101,103,105,106,110,174,180,183,212`。48 轮共 648 张截图。另六轮各取 32 帧制作 192 帧近景。六芒正面、余芒侧面和凝光俯视首测收包间隔超过 100 毫秒，保留首测，原机位交替复测新旧两版各两轮。12 轮复测最大间隔 71.11 毫秒。逐刻比对服务器发射、游戏收包、请求量和编译输出，检查驱逐与残留。
4. 星图工坊轮换星绽、月弦、露华、长明、六芒、凝光、星落、余芒、风种，全量构建后切回星落。每次核对 162 份素材哈希。校验 55 份独立作品、75 份工程作品与 4 份行为资产。Windows 实启后分别对 30 件作品检查第 105 刻和重建包的内容，复核共享工程与场景依赖。离线页检查 12 种组合、步进与 390 像素宽度。

在引擎目录复核已有记录。首次采集时，将 full、lite、flower 的三个原始采集目录依次传给报告脚本。使用 `python3 examples/wings_film.py meteor` 另录近景。复测脚本为 `python3 examples/gilt_recheck.py --meteor lite front side` 和 `python3 examples/gilt_recheck.py --meteor flower top`。勿覆盖首测。离线打包在最后一条命令后加 `--bundle 新文件.zip`。

```bash
cargo test --manifest-path desktop/Cargo.toml --locked gui_only_from_blank
cargo test --manifest-path desktop/Cargo.toml --locked departure46
cargo test --locked --test departure
for name in PETAL WINGS GLOW FAN GILT FIREFLY RIVER TEMPO CROWN ASTER EVER METEOR
do
    export "MCFX_${name}_STUDY=$PWD/dist/studies/${name,,}"
done
cargo test --locked --no-fail-fast
python3 examples/glow_report.py --meteor
```

## 13　0.47 粒子事件与二次发射

[星雨、点星与留香](../examples/RAIN.md) · [事件页](images/rain.png) · [引擎回归](../tests/secondary.rs) · [四机位对照](../dist/studies/rain/index.html) · [星雨近景](../dist/studies/rain/rain.mp4)

1. 用 Studio 的真实界面控件从空白命名、编辑、预览、保存副本和导出原版数据包。按文件字节核对三个真源。再从星落、余芒和风种经编队练习重做，核对除事件配置、名称、标识以外的内容保持不变。打开无事件的旧作并切换事件页不应修改文件。检查主页、选点、单点筛选、添加与删除规则、接续子粒子、方向与速度、张角、重力、闪光大小、球心、半径和延迟拖动，覆盖取消、单次撤销和恢复。
2. 逐刻核对 184 刻的总量、原轨迹、各层负载和装饰余量。三件作品各用原有额度 486、30、367 点。复核跨帧交界、重叠批次、区间求交、逆序拖动、外观继承、零延迟连锁、父分支减量、深度和总量上限。拒绝循环、无效位置和无效预算。新增独立作品与原实战练习的命名空间冲突检查。
3. 采用 0.46 的原始包与 0.47 新包，Java 1.21.8 专用摄影棚，灯光 `studio`，对焦 3.15。每组两版各取正面、侧面、近景、俯视，每机位逐刻与实时各一轮。每轮 224 刻含 40 刻余辉。取景 `0,14,42,60,74,80,86,87,90,91,99,103,105,106,107,108,109,110,111,112,116,146,151,158,159,183,212`。首测 48 轮、648 张图。另做六轮连续分段近景，每轮 32 帧。实测以最终包为准，旧版火花仍用 `fxspark`，点星用 `fxtwinkle`。
4. 最大相邻收包间隔超过 100 ms 时保留原始值，按机位成对再测两轮。检查各轮的发射数、请求数、驱逐、余辉和报警。余芒与点星复测正面及近景，风种与留香复测正面及侧面。点星在正面复测出现长间隔，该机位停用并行构建后再复核。数据见制作手册。
5. 星图工坊轮换长明、六芒、凝光、星落、余芒、风种、星雨、点星、留香，再构建全部并切回星雨。每次核对 165 份素材。Windows 版本实启并干净退出，逐文件核对 Studio 包与实测包，重建 33 件作品，验证第 105 刻、发布场景及依赖、离线实测页 12 种机位组合和 390 像素宽度。

在引擎目录复核。初次导入原始采集时，在 `--rain` 后依次传入三份采集目录，保留各组 `legacy/` 中的 0.46 原包。近景用 `python3 examples/wings_film.py rain` 录制。补测用 `python3 examples/gilt_recheck.py --rain lite front detail` 和 `python3 examples/gilt_recheck.py --rain flower front side`。同一目录禁止覆盖首测和补测。

```bash
cargo test --manifest-path desktop/Cargo.toml --locked gui_only_from_blank
cargo test --manifest-path desktop/Cargo.toml --locked event47
cargo test --locked --test secondary
for name in PETAL WINGS GLOW FAN GILT FIREFLY RIVER TEMPO CROWN ASTER EVER METEOR RAIN
do
    export "MCFX_${name}_STUDY=$PWD/dist/studies/${name,,}"
done
cargo test --locked --no-fail-fast
python3 examples/glow_report.py --rain
```

## 14　0.48 子图案与事件实例化

[星漪、微澜与香痕](../examples/RIPPLE.md) · [事件页](images/ripple.png) · [引擎回归](../tests/instances.rs) · [四机位对照](../dist/studies/ripple/index.html)

1. 从空白画布通过 Studio 的鼠标和键盘输入分别完成三件作品，点击保存副本和导出。重新保存的源与 `starlet`、`eddy`、`aroma` 逐字节一致。覆盖从素材库拖到金圈、选中实例、移动缩放和旋转、取消与撤销、拖动时长、双击进源后返回、共享写回与外部冲突。另检查 1280 × 800 和 960 × 640 下的首页和三件作品。
2. 对照 0.47 的星雨、点星、留香。除作品标识、标题及引导层的事件外，输入保持相同。每组逐刻比对 184 刻发射数、子采样数及其他图层的输出。验证分组边界、非等量帧和空帧、轮廓保护、颜色与速度继承、实例末端接续、失效引用、禁止嵌套及写回保护。在星图工坊中轮换 12 件作品，构建全部并切回星漪，核对 171 份素材。
3. 三组 A 侧均绑定对应的 0.47 原包。B 侧使用最终导出的 0.48 包。星漪的游戏命名空间为 `fxstarlet`，历史连锁作品「涟漪」保留 `fxripple`。更名前的采集留作试录，不混入本轮统计。拍摄条件为 Java 1.21.8、灯光 `studio`、对焦 3.15、正面/侧面/近景/俯视、逐刻与实时各一轮。每轮 224 刻，含 40 刻尾段。取景刻为 `0,14,42,60,74,80,86,87,90,91,99,103,105,106,107,108,109,110,111,112,116,146,151,158,159,183,212`，共 648 张。星漪近景由六轮各取 32 帧合成，20 FPS，无声。
4. 留香俯视逐刻采集遇窗口最小化，丢弃中断数据并从第 0 刻重来。首测 48 轮，星漪组正面与近景、香痕组正面与俯视分别按 A/B/B/A 补测。停止并行构建后星漪组正面、香痕组正面与俯视再补测。合计 28 轮实时复测。逐刻核对收包、请求、驱逐和结束存活数，保留所有首测及复测的最长间隔，异常位置和观感见[制作手册](../examples/RIPPLE.md)。恢复测试前的数据包、选择、灯光与启停状态。

复核现有档案时，从引擎目录执行以下命令。首次导入另在 `--ripple` 后按完整、简约、花信顺序指定三份采集目录，并保留各组 `legacy/` 的旧包。录制使用 `python3 examples/wings_film.py ripple`。实时补测使用 `python3 examples/gilt_recheck.py --ripple full front detail` 等命令，停下并行构建的复测另加 `--quiet-check`。复测和新录制会写入档案，请在单独副本中进行。

```bash
cargo test --manifest-path desktop/Cargo.toml --locked gui_only_from_blank
cargo test --manifest-path desktop/Cargo.toml --locked pattern48
cargo test --locked --test instances
for name in PETAL WINGS GLOW FAN GILT FIREFLY RIVER TEMPO CROWN ASTER EVER METEOR RAIN RIPPLE
do
    export "MCFX_${name}_STUDY=$PWD/dist/studies/${name,,}"
done
cargo test --locked --no-fail-fast
python3 examples/glow_report.py --ripple
```

## 15　0.49 动态附着与实例编排

[游鳞、一尾与逐香](../examples/SHOAL.md) · [实例面板](images/shoal.png) · [引擎回归](../tests/attachment.rs) · [四机位对照](../dist/studies/shoal/index.html) · [逐轮间隔](../dist/studies/shoal/gaps.json)

1. Studio 从空白造型命名、编辑、保存、导出三件作品。核对界面生成的源与示例字节一致，检查两种窗口尺寸。覆盖选择实例、群体调节相位、取消、撤销、双击定位到真实源刻及返回。打开没有单独覆盖的作品须保持其原始数据。
2. 用 0.48 原包星漪、微澜、香痕做基线。仅允许更改标识、标题、事件与灯河驻留的预留值。逐刻核对 184 刻总量及子图案分配，检查每个副本起点、姿态、脱离、接力、错峰、稳定编号、局部覆盖和真正的结束触发。星图工坊轮换 15 件作品，构建全部再切回游鳞，核对 176 份素材字节一致。
3. 原版 Java 1.21.8，灯光 studio，对焦 3.15，正面、侧面、近景及俯视，每部作品每机位逐刻和实时各一轮。每轮 224 刻含 40 刻余辉。取景 `0,14,42,60,79,82,85,88,90,92,99,100,101,102,103,104,105,106,107,108,109,110,111,112,149,183,212`，共 648 张。另拍游鳞 6 轮各 32 帧合成短片。
4. 首测香痕正面、近景与俯视超过 100 ms，三个机位配对复测。逐香近景和俯视补测出现停顿，两个机位停用并行构建再测。合计 24 轮逐刻、44 轮实时。全程包数与请求逐刻一致，驱逐和结尾存活数均为 0。普通回归通过，严格模式按预期报告五段超限。核对 0.48 的香痕俯视 191→192 刻 915.26 ms 归入尾段。
5. 后续等量艺术对照继续验证精确回放、实时收包和余留阶段，超限先按同机位 A/B/B/A 成对复测，再在无并行构建时复核。比较时保留所有实测值。不要根据单轮长间隔推断瓶颈或移除异常轮次。

从引擎目录复核留档。导入新结果时在 `--shoal` 后按完整、简约、花信顺序提供原始采集目录。复测命令为 `python3 examples/gilt_recheck.py --shoal flower front detail top`，安静复测加 `--quiet-check`，机位以当次超限情况为准。正式留档保留原数据，避免重复采集覆盖。影片命令为 `python3 examples/wings_film.py shoal`。

```bash
cargo test --manifest-path desktop/Cargo.toml --locked gui_only_from_blank
cargo test --manifest-path desktop/Cargo.toml --locked instances49
cargo test --locked --test attachment
for name in PETAL WINGS GLOW FAN GILT FIREFLY RIVER TEMPO CROWN ASTER EVER METEOR RAIN RIPPLE SHOAL
do
    export "MCFX_${name}_STUDY=$PWD/dist/studies/${name,,}"
done
cargo test --locked --no-fail-fast
python3 ../servers/observer/stalls.py dist/studies/shoal
python3 -m unittest discover -s ../servers/observer
python3 examples/glow_report.py --shoal
```

## 16　0.50 外观分层与动态轮廓

[制作与游戏指令](../examples/FIN.md) · [外观工具](images/fin.png) · [跟拍与余辉](images/fin-focus.png) · [引擎测试](../tests/finish.rs) · [三版本对照](../dist/studies/fin/index.html) · [收包记录](../dist/studies/fin/gaps.json)

1. 用 Studio 从空白画布制作锦游、白描和蝶醒，各自保留仅外观和智能采样两份。保存、导出、再次保存时检查文件字节。分别对游鳞、一尾、逐香套用练习，核对除标识和标题以外的全部字段，再撤销回原作。轮廓笔另测拖动中取消、整笔提交与撤销。
2. 保留 0.49 的三份实测包。逐刻比较 A 原作、B 仅外观和 C 智能版。A、B 发射量相同，B、C 仅切换 `smart`，C 每刻不超过 A。检查源图案快照、实例中心、朝向、源时间、保留点和批次成本。缓存测试要求同一来源的两个色层设置独立。
3. F6 核对当刻点与余辉分组、跟拍时段、姿态变化中的取景范围及退出后的编辑状态。三栏实测档案在两个截图时刻各绘制两次，检查纹理复用。离线页面支持正面、侧面、近景、俯视，三栏按相同位置同步放大。
4. 在同一 1.21.8 独立服以 1280 × 720、全部粒子、统一灯光录制。每个版本每个机位首测一轮逐刻与一轮实时，均为 224 刻。四机位共 972 张图。影片由 6 轮近景取各自 32 帧合成，按影片发射序列逐刻核对。
5. 同一机位任一版本实时收包间隔超过 100 毫秒时，追加 A、B、C 后接 C、B、A 两轮。同一版本同阶段两轮以上发生超限计为重复，尾段另列。复测再超限的机位在并行构建结束后单独复核。所有异常均留档。不能用平均 FPS 代替实时收包检查。

在引擎目录核查完整留档时使用下列命令。原始 `profile.zip`、`recheck.zip` 及有需要时的 `quiet.zip` 保存在各组目录。

```bash
for name in PETAL WINGS GLOW FAN GILT FIREFLY RIVER TEMPO CROWN ASTER EVER METEOR RAIN RIPPLE SHOAL FIN; do
    export "MCFX_${name}_STUDY=$PWD/dist/studies/${name,,}"
done
cargo test --locked --no-fail-fast
python3 ../mc.py test engine --desktop
python3 -m unittest discover -s tests
python3 -m unittest discover -s ../servers/observer
python3 examples/glow_report.py --fin
```

### 2026-12-22 验收记录

三组共 36 轮逐刻、96 轮实时。全部 224 刻记录都与各自编译器输出匹配，粒子驱逐和尾段结束残留均为 0。近景影片另有 6 轮逐刻采样，导出 1280 × 720、20 fps、192 帧。

| 阶段 | 实时轮次 | 含超限的轮次 | 超过 100 毫秒的间隔 |
|---|---:|---:|---:|
| 四机位首测 | 36 | 9 | 9 |
| 对异常机位交替复测 | 36 | 8 | 9 |
| 停用并行构建后复测 | 24 | 1 | 1 |

收包回归仍有告警。锦游正面与原作游鳞都曾在正片内重复超限。锦游的两轮分别出现 530.83 和 314.59 毫秒的最长间隔。全场最长 844.23 毫秒出现在蝶醒仅外观版的第 218 刻，当刻发射为零。停用并行构建后，8 轮原作的最大间隔为 126.00 毫秒，来自游鳞侧面第 129 刻。8 轮仅外观最大 70.82 毫秒，8 轮智能最大 61.63 毫秒。原始异常保留在 `gaps.json`，`blocked` 为真。当前数据不足以认定卡顿由粒子发射量或任一具体进程造成。

## 0.51　骨架、动作和实机播放

[四条空白画布制作路径与预算](../examples/RIG.md) · [四机位同步放大](../dist/studies/rig/gallery/index.html) · [服务端与客户端计时](CLOCK.md)

1. 通过 `gui_only_from_blank_rig51` 重做游龙、一笔、灵鲤骨架、灵鲤保护四份真源，核对保存副本和数据包。另测视口连点、拖动、刷绑定、Esc 放弃和撤销。检查窄窗和常规尺寸。
2. 锦游必须来自 0.50 留档。用哈希核对原包，再对照新编译器的每个游戏函数。灵鲤两版只改变局部投影保护和标识。保持父效果、余烬、实例规则与三版单刻峰值。
3. 每包正面、侧面、近景、俯视各 27 张图，20 轮逐刻、20 轮实时，另录 192 帧游龙近景。不混用实时和逐刻时间。超限机位三包按 ABC、CBA 复核，保留每次慢刻及阶段。
4. 先使用编译锁和双端计时，随后加自动保存计时、采样窗口检查和客户端 GC 增量。独立探针对照保留同包、同机位，以及跨过存档和存档后的两轮。专用实验服启动前和采集完均核对部署选择、数据包原始字节、灯光、连接玩家与运行状态。

在引擎目录执行以下命令。完整历史档案需要上一节所列环境变量。复核命令仅在初次采集时运行，避免用新结果覆盖实测档案。

```bash
export MCFX_RIG_STUDY="$PWD/dist/studies/rig"
cargo test --locked --test skeleton
cargo test --locked --test wings rig51
cargo test --locked --manifest-path desktop/Cargo.toml rig51
python3 examples/wings_film.py rig
python3 examples/rig_report.py
```

游龙与一笔按 A、B 顺序采集，锦游、灵鲤骨架、灵鲤保护按 A、B、C 顺序采集。采样刻和源包摘要见各目录 plan.json。首次构建图库时用 `python3 examples/rig_report.py 游龙采集目录 灵鲤采集目录`，原始 profile.zip 保留完整逐刻记录和机位。追加复核用 `python3 examples/rig_recheck.py koi top`，加 `--quiet` 或 `--client` 分别保留保护窗口和客户端计数的两轮对照。

2026-12-22 的五份作品共 540 张截图、20 轮逐刻、38 轮实时。逐刻命令、收包和请求一致，无驱逐和末刻残留。20 轮首测、6 轮复测、6 轮保护复核、6 轮客户端复核中分别有 1、1、1、0 轮超限。灵鲤 C 两轮正片超限，按规则保留警告。两轮独立存档实验另列。详见 [收包间隔与实机计时](CLOCK.md)。

## 0.51.1　客户端长帧

按 [Observer 说明](../../servers/observer/README.md) 区分空场、每刻 100、350、1,000、3,000 点，另用同一包核对只收包、录制、本地重放的逐刻请求数。帧超过 50 ms 或相邻主线程标记超过 100 ms 时，保留前后两秒的服务端标记、网络回调、主线程、帧阶段、双心跳与安全点记录。数据缺失时不推断原因。

两次启动共 101 轮。每刻 100 点的一次 104.275 ms 帧与 92.960 ms 的 G1 安全点重叠。81 轮灵鲤长测共 107,058 帧，最长 21.888 ms。保留 0.51 灵鲤俯视的未归因警告。见 [诊断说明](FRAMES.md) 和 [离线对照](../dist/studies/frames/index.html)。

## 0.52　路径、约束和动作轨

1. 按 [制作步骤](../examples/CHOREO.md) 从空白画布重建盘龙、行墨、洄游整移和逐节跟随。检查保存副本、导出、视口拖动、目标、剪裁、取消和撤销。灵鲤使用 0.51 保留的原始包。核对另外两版归一化后只相差跟随方式。
2. 云海依次为盘龙、行墨。灯河依次为灵鲤、洄游整移、洄游逐节跟随。分别采集正面、侧面、近景、俯视。逐刻对比命令、收包、创建请求、驱逐与尾段残留。实时播放独立记录超过阈值的刻和帧。
3. 首次用 `python3 examples/choreo_report.py 云海采集目录 灯河采集目录` 导入。异常机位执行一次 `python3 examples/choreo_recheck.py dragons front`，保留首轮并交替播放复测。核对包摘要和逐刻基准，禁止覆盖已归档测量。结束后核对原有实验服数据包、灯光、部署选择与运行状态。

在引擎目录运行下列检查。完整历史回归沿用各版的档案路径。

```bash
export MCFX_CHOREO_STUDY="$PWD/dist/studies/choreo"
cargo test --locked --test choreo
cargo test --locked --manifest-path desktop/Cargo.toml choreo52
python3 examples/choreo_report.py --archive
cargo test --locked --test wings choreo52
```

2026-12-22 共 540 张截图、20 轮逐刻、24 轮实时、9 次逐刻短片采集。首测行墨正面第 12 刻在服务端入队前发生延迟，交换顺序复测的四轮未再超限。24 轮最长客户端帧 16.593 ms。详见 [四机位画面对照](../dist/studies/choreo/gallery/index.html)。

## 0.53　骨架姿态、约束与动作库

按[云汀与云海制作手册](../examples/POSE.md)从空白开始。自动化使用 Studio 鼠标、键盘完成 4 份作品并比对源文件和可导出的数据包。另测旋转环和目标的拖动与取消、时间轴拖动、全身记录、动作库拖入、解除关联、撤销恢复、烘焙和旧骨架只读检查。工程模板保存两个动作，分别为起飞和回眸。切换单作品和全部构建后比对工程素材。

```bash
export MCFX_POSE_STUDY="$PWD/dist/studies/pose"
cargo test --locked --test pose
cargo test --locked --manifest-path desktop/Cargo.toml pose53
cargo test --locked --test wings pose53
python3 examples/choreo_report.py --pose --archive
```

归档检查按实际机位核对每刻命令与请求粒子数，并核对每个数据包的摘要。云汀两版必须使用同一套关节、姿态和约束。移除动态目标后 C 应与 B 相同，移除 B 的姿态动画后应完全还原 A。逐刻烘焙对照所有关节位置与轮廓点，误差要求小于 0.0000001 格。前一版使用单独留档的原始包，不改写历史观测结果。

2026-12-22 的[四机位实测](../dist/studies/pose/gallery/index.html)含 540 张逐刻图、20 轮逐刻记录、32 轮实时记录以及 8 次短片采集。20 轮首测发现 3 次标记间隔超过 100 毫秒，涉及 A 正面与 C 侧面，12 轮交换顺序复测未复现。32 轮最长帧 20.248 毫秒。逐刻记录无驱逐且尾段无残留。四个新包在 1.21.8 原版服务端各通过 8 项检查，示例工程通过 61 项，工作区通过 20 项。采集后比对原始数据包、灯光和选包记录，恢复实验服启动前的关闭状态。

## 0.54　骨架动作重定向与智能绑定

按[青鸾与幼龙制作步骤](../examples/RETARGET.md)用 Studio 从空白创建五份作品。对比每份 GUI 保存、导出副本与内置示例的源字节。覆盖跨视口配对、取消、画笔单笔撤销、旧动作补参考骨架、保存工程模板、恢复映射、换装、关节删改、重新打开及三种适配模式切换。对照同骨架的零损失路径、长链缩短时的转角总量、额外整圈转动、无效目标拒绝和满权重着地偏差。

```bash
export MCFX_RETARGET_STUDY="$PWD/dist/studies/retarget"
cargo test --locked --test retarget
cargo test --locked --manifest-path desktop/Cargo.toml retarget54
cargo test --locked --test wings retarget54
python3 examples/choreo_report.py --retarget --archive
```

2026-12-22 的[四机位对照](../dist/studies/retarget/gallery/index.html)含 540 张采样图、20 轮逐刻测试、20 轮实时播放和 8 段短片采集。每刻分别为 91、26、97、97、97 点，每个机位分别比对发送数与编译结果。最长收包标记间隔 59.401 ms，最长客户端帧 17.913 ms。未达到复测阈值。保留 0.53 原始包及源文件，以旧版编译器版本号单独比较历史清单，其余文件按字节核对。

## 0.55　骨架驱动发射与随动特效

[制作手册](../examples/PLUME.md)列出五条从空白造型开始的操作路径。[离线画廊](../dist/studies/plume/gallery/index.html)按组同步播放。通过「云汀 · 流羽」和「一痕」比较每刻 91 点与 26 点的设计。「云海 · 衔光」A 复用「幼龙」C，B 添加光珠、龙须和背部流光，C 只改动智能调配开关。三版峰值均为 97 点。保存 0.54 原始数据包，按原版本核对清单，重新编译后逐文件比较函数。

~~~bash
export MCFX_PLUME_STUDY="$PWD/dist/studies/plume"
export MCFX_RETARGET_STUDY="$PWD/dist/studies/retarget"
cargo test --locked --test plume
cargo test --locked --manifest-path desktop/Cargo.toml plume55
cargo test --locked --test wings plume55
cargo test --locked --test wings retarget54
python3 examples/choreo_report.py --plume --archive
~~~

要重新采集，先另行保存首测目录与旧包。保持 Java 1.21.8、Observer、摄影棚照明、瞄准高度 3.15、正面 / 侧面 / 近景 / 俯视、实时 1 轮与尾段 40 刻。按两份 plan.json 里的 shots 取样。两组顺序为 liuyu 与 yihen，以及 orb_a、orb_b 与 orb。用 `choreo_report.py --plume 云汀目录 云海目录` 导入两份记录，再用 `wings_film.py plume` 录制短片。出现间隔告警时，保持两包和机位不动，用 `MCFX_TIMING=1 MCFX_AVOID_SAVE=1 python3 examples/choreo_recheck.py --plume birds front` 留下交替复测档案。已有记录可直接用上面的命令离线核验。

2026-12-22 共 20 轮逐刻、20 轮实时、4 轮正面实时复测，四机位 540 张画面，短片 8 段。逐刻核对编译发射点、收包数与请求数，包括尾段。首次正面「流羽」第 7、15 刻标记间隔达 192.237、185.877 ms，复测最长 53.318 ms。档案回归要求首测保留两条告警，核对机位、时刻、阶段和原始基准。对四轮复测逐刻核对包数、驱逐和尾段，同时检查标记间隔与客户端长帧。首测异常仍需留意。

## 0.56　随动特效资产与运动联动

[制作手册](../examples/FEATHER.md)提供五条从空白造型开始的操作路径。[四机位对照](../dist/studies/feather/gallery/index.html)保留首测和交替复测。0.55 实测包留在 plume 的各组 legacy 目录。历史包逐文件对比，只替换清单的编译器版本。

~~~bash
export MCFX_FEATHER_STUDY="$PWD/dist/studies/feather"
export MCFX_PLUME_STUDY="$PWD/dist/studies/plume"
cargo test --locked --test plume
cargo test --locked --test wings feather56
cargo test --locked --test wings plume55
cargo test --locked --manifest-path desktop/Cargo.toml feather56
python3 examples/choreo_report.py --feather --archive
~~~

重新采集时另存旧档。使用 Java 1.21.8、摄影棚照明、瞄准高度 3.15，正面、侧面、近景和俯视各一轮逐刻、一轮实时，尾段 40 刻。按两份 plan.json 的 shots 各取 27 帧。两组顺序为 luoyu、yiling 以及 tuzhu_a、tuzhu_b、tuzhu。用 `python3 examples/choreo_report.py --feather 云汀目录 云海目录` 导入，`python3 examples/wings_film.py feather` 独立录制短片。如需核查近景，保留首测后用 `MCFX_TIMING=1 MCFX_AVOID_SAVE=1 python3 examples/choreo_recheck.py --feather birds detail` 做交替复测。最后生成归档。

2026-12-25 共 20 轮逐刻和 20 轮实时，540 张采样图，8 段短片采集，另做近景 4 轮实时复测。首测「落羽」近景第 237 刻间隔 126.992 ms，发射与调度阶段已出现延迟。复测最长 58.358 ms。保留这条首测告警并核验原始时钟，逐刻核对收包和请求数。对照回归还覆盖离开时位置和动画进度、延迟触发、飞行寿命、跨骨架引用、外部改写、视口取消拖动、撤销、返回原机位以及时间轴保留驱动条件。

## 0.57　连续发射与多实例

[八份工程的制作步骤与预算](../examples/FALL.md) · [实机对照](../dist/studies/fall/gallery/index.html) · [实例调度回归](../tests/plume.rs)

~~~bash
cargo test --locked --test plume fall57
cargo test --locked --manifest-path desktop/Cargo.toml fall57
MCFX_FEATHER_STUDY="$PWD/dist/studies/feather" MCFX_FALL_STUDY="$PWD/dist/studies/fall" cargo test --locked --test wings
python3 examples/choreo_report.py --fall --archive
~~~

使用独立 1.21.8 场地、摄影棚照明、瞄准高度 3.15 和全部粒子。依次采集 yuyu / shuyu、beads_a / beads_b / beads、pop57 / ember57 / edge57。三组各按 plan.json 的 27 个时刻取样，正、侧、近、顶四机位各一轮逐刻和一轮实时。播放长度依次为 240、260、184 刻，另留 40 刻观察余辉。每次重测都另存档案，绑定首轮原始包哈希，不覆盖原始数据。

在无存档的新输出目录，按鸟、龙、练习顺序将三组 profile 目录交给下列脚本。异常机位使用同组包做两轮实时回放，复用首轮逐刻记录。首轮与复测一起归档。短片由八轮各 32 帧的逐刻采集按每秒 20 帧合成。

~~~bash
python3 examples/choreo_report.py --fall "$BIRDS" "$DRAGONS" "$PRACTICE"
python3 examples/wings_film.py fall
python3 examples/choreo_recheck.py --fall birds side
python3 examples/choreo_report.py --fall --archive
~~~

2026-12-25 的实测记录包含 32 轮逐刻、32 轮实时、864 张采样图及 4 轮交替复测。首轮仅羽雨侧面第 16 刻的间隔 104.581 ms 超出 100 ms，网络回调间隔 98.739 ms，未观测到同时发生的自动存档或客户端 GC。复测羽雨最长 66.795 ms、疏羽最长 92.059 ms。保留首测，不能据此断言网络停顿已消除。连珠三版和三个基础练习的首测均无告警。

回归会检查同一发射批次的独立时钟和随机覆盖、单刻旋转 90 度时等距出生点、并发上限与整段预算、从空白复做、单片拖动与取消、标记平移与撤销重做，以及 0.56 留档包和同一真源重编后的逐文件等价性。

## 0.58　统一动力学与动态力场

[回风、轻风、环珠和三个基础练习](../examples/WIND.md) 保存八份可编辑真源。回风与轻风对比羽雨与疏羽的点数。环珠 A 继承连珠，B 加入受力，C 在 B 上调整散开距离、起始方位和低速采样。在有分散的同一轨迹上单独开关省采，逐刻检查所有实例的身份、中心和速度。所有 0.57 留档均使用当时的原始包核验。

~~~bash
cargo test --locked --lib --test dynamics --test attachment --test plume wind58
cargo test --manifest-path desktop/Cargo.toml --locked wind58
MCFX_FALL_STUDY="$PWD/dist/studies/fall" MCFX_WIND_STUDY="$PWD/dist/studies/wind" cargo test --locked --test wings
~~~

按制作手册从「空白造型」复做，保留参数化步骤和独立副本。切换三个检查页不应写入数据。对中心、半径、方向和强度进行鼠标拖动，核对当前刻自动插帧、Esc 取消、单次撤销与场引用修正。引擎还应检查延迟出生、原生模式拦截、退化引导线、共享引用、场空间、实例寿命和降级独立性。

Observer 在正面、侧面、近景和俯视各跑一次逐刻与实时。瞄准高度 3.15 格，统一摄影棚灯光，保留 40 刻尾段，启用双端时钟、自动存档避让和构建互斥。每组的 27 个采样刻保存在其 plan.json。先录完三组，再在同一环境采集短片。短片单独瞄准 4.86 格以容纳上扬的羽尖。

~~~bash
python3 examples/wings_film.py wind
python3 examples/choreo_report.py --wind "$BIRDS" "$DRAGONS" "$PRACTICE"
python3 examples/choreo_report.py --wind --archive
~~~

若出现长帧或停顿，保留首测。用 python3 examples/choreo_recheck.py --wind birds side 这类命令指定组和机位，复测两轮后再归档。2026-12-26 首次采集进程中断，未完成的记录单独保留在 dist/studies/wind/interrupted.zip。整组重采后，正式档案共 32 轮逐刻、32 轮实时及 864 张采样图。四机位最大帧 16.214 ms，最大收包标记间隔 67.035 ms，无需异常复测。逐刻片段额外采集 8 轮，共 256 帧。

## 0.59　视觉焦点与动态留白

[制作与实测](../examples/MIRROR.md) · [编辑器操作](FOCUS.md) · [八件作品的四机位画廊](../dist/studies/mirror/gallery/index.html)

在引擎目录执行下列检查。留档测试需要完整的本地实测数据、单件数据包和 `MCFX_MIRROR_STUDY` 路径，缺少任一条件时不能把跳过的测试记为实测通过。

~~~bash
cargo test --manifest-path desktop/Cargo.toml --locked mirror59
cargo test --manifest-path desktop/Cargo.toml --locked focus59
cargo test --locked --test focus
MCFX_MIRROR_STUDY="$PWD/dist/studies/mirror" cargo test --locked --test wings mirror59
cargo run --release --locked --example visual -- examples/mingzhu.mcfx.json 137 141 145
python3 examples/choreo_report.py --mirror
~~~

- 用鼠标及键盘事件从空白执行八次创作，检验导出的真源、命令和重新打开后的时间轴。检查 Shift 点选、切换机位、拖动取消、撤销恢复以及删除轨道或图层后的焦点引用。
- 明珠 A 使用环珠 C 的原始几何和动力学，B 仅加手工外观，C 仅在 B 上开启智能调配。逐刻比对三版的出生刻、种子、槽位、中心轨迹，以及 B 与 C 中光珠轨道的输出点。每刻峰值不超过 97，全程不超过 18,606。检查低预算保护、循环接缝、出生序号及逐层负载的一致性。
- 在同一 1.21.8 摄影棚用 1280 × 720、垂直视角 70°、瞄准高度 3.15 格和全部粒子录制。正面、侧面、近景、俯视各取一轮逐刻与实时，每件每机位留 27 张逐刻画面。水镜和明珠组检查 40 刻尾段，练习组在 40 刻首测后延长至 80 刻。超过 100 ms 的收包标记间隔或超过 50 ms 的帧保留首测，并对同组同机位各复测两轮。
- 对明珠三版侧面再各拍两轮。第 137、141、145 刻按第三颗光珠在原版命令中的中心定位，半径 0.35 格以内为内圈，0.35 至 0.8 格为外圈。RGB 最大通道至少为 128 的像素视为亮点，三轮取中位数。主体本身的随机余辉也会进入外圈，不能将其解读成龙首遮挡率。
- 0.59 起将实测档案保留在 `dist/studies`，默认不再另存同内容的 Observer 汇总 ZIP。只在 Windows 安装包内附上本期完整画廊和往期短片。发行 ZIP 更新后保留一个有效版本，单件原版包、真源和实测原始记录独立保留。Git 不跟踪这些本地实测。

发行前请从引擎目录执行不带作品名的 `python3 ../mc.py engine examples`。只指定图案时，历史场景和战斗演示的清单会留在旧编译器版本。Windows 构建会检查所有内置数据包的编译器和游戏版本，检查本期作品与采集清单一致，并核对 864 张画面的路径。再从解压后的工具包运行 Windows 验收脚本，覆盖原版数据包重编、历史场景、工程发布及窗口启动与关闭。

本轮真服检查含两项延迟起笔断言。「衔月」第 5 刻、「月白」第 8 刻首次发射，此前时钟前进而已发射帧数保持为零。两件水镜作品各 9 项，其余六件各 8 项，共 66 项通过。

## 0.59.1　工程安全和采集续测

- 用临时状态目录启动独立进程，在成功写入一份草稿后直接以 81 退出。重启后检查异常提示、命令预算 567、第 39 刻、独立副本和另存内容。再检查另一个窗口仍持锁时不误报、损坏记录拒绝载入、嵌套源图案、磁盘预警和历史轮换。此项只模拟进程异常退出，无法保证整机掉电时文件系统已经落盘。
- 以实机练习组验证 [Observer 断点续测](../../servers/observer/README.md)。给第一批命令追加 `--stop-after 1`。核对 `profile-status` 报告通过 1 轮、剩余 23 轮，部署已还原。执行 `profile --resume <目录>` 后，核对完成 24 轮、复用 1 轮、待测列表为空。保留 `pass-one.json`、`pause.json`、最终检查点和 `profile.zip`，校验每份原始记录和图片的 SHA-256。
- 发行前检查本期共享工程的初始预览、实测 ZIP、编译输入摘要及示例真源一致。Windows 在隔离的本机状态目录下通过 F8 打开历史，第一次关闭回到编辑器，第二次才退出。

## 0.60　空间接触与环境交互

[八件作品与数值](../examples/CONTACT.md) · [视口操作](CONTACT.md) · [四机位实拍](../dist/studies/contact/gallery/index.html)

1. 在空白 Studio 中用键鼠事件制作点波、一滴、衔月三版、火星落地、雨落池塘、穿越光幕。保存、重开、拖动时间轴并导出。附加回归用已有作品验证拾取、金蓝手柄、取消与撤销、时间轴定位和场地快照导入。
2. 让同一翼尖在稀疏显示下经过同一水面。把检测源视觉密度改为 0.3、间隔改为 7，要求接触点、刻内比例、速度和事件列表不变。把飞行整段抬高两格，自动接触版不再发射水纹。检查高速穿透、移动表面、同刻多面、台阶接缝、拖尾及模板朝向。
3. 对照组 A 与 0.59 衔月仅名称和 ID 不同。B 保持飞行动画和峰值 91、总量 14,450，改用接触模板。C 使用相同飞行动画，开启速度联动、水花和回落，峰值 90、总量 14,100。「点波」另有低空掠水动作，峰值 90、总量 14,080。「一滴」峰值 23、总量 3,289。
4. Java 1.21.8 摄影棚，灯光 studio、瞄准高度 3.15、1280 × 720、帧率上限 120。三组分别为 `water` 的 dianbo / yidi、`swallow` 的 xy_a / xy_b / xy_c 及 `practice` 的 spark60 / rain60 / veil60。每件正面、侧面、近景、俯视各一轮逐刻和一轮实时。原始播放 240 或 184 刻，另加 80 刻尾段。共 64 轮，每个逐刻机位取 27 张图，共 864 张。按每一刻核对发包、请求、尾段和粒子驱逐。另为点波取 8 组 32 帧，按每秒 20 帧合成 12.8 秒无声短片。
5. 首轮原样保留。任一实时轮的相邻收包标记超过 100 ms，或单帧超过 50 ms，就对同一机位全组正、逆序各复测一轮，分开记录服务端推进和客户端帧耗时。画廊同时展示原始记录与复测。

在粒子引擎目录执行下列检查。最后两行依赖已采集的实机档案，环境变量缺失时的跳过不能记作通过。

~~~bash
cargo test --locked --manifest-path desktop/Cargo.toml recovery::tests
cargo test --locked --manifest-path desktop/Cargo.toml contact60
cargo test --locked --test contact --test water
cargo run --release --locked --example visual -- examples/dianbo.mcfx.json 128 132 147
python3 examples/choreo_report.py --contact
MCFX_CONTACT_STUDY="$PWD/dist/studies/contact" cargo test --locked --test wings contact60
~~~

**2026-12-26 实测记录**　32 轮实时首测共收到 298,672 个粒子包，逐刻发射与编译结果一致，无粒子驱逐和尾段残留。点波和一滴的实时存活峰值分别为 827、252。第一轮仅火星落地侧视有超限，第 149、152、153 刻分别落在服务端写包、服务端推进、服务端写包，最长标记间隔 185.404 ms。对应窗口无客户端 GC 和自动存档。保留首轮 `practice/profile.zip`，另存 `practice/recheck.zip`。同侧视机位三件练习正序、逆序各一次，共 6 轮 28,598 包，最长间隔 58.665 ms、最长帧约 17.56 ms，未复现。上述记录只能定位发生超限的阶段，不能单独证明具体原因。

## 0.61　独立粒子碰撞与环境响应

[八件作品与预算表](../examples/EAVES.md) · [物理调试器](INDEPENDENT.md) · [四机位对照](../dist/studies/eaves/gallery/index.html) · [逐刻实拍短片](../dist/studies/eaves/gallery/eaves.mp4)

1. 关闭采集开关，从空白画布以鼠标和键盘事件依次完成檐雨、余滴、三版雨落池塘、火星撞墙、水珠滑落和落叶归根。重新打开，切换工具并拖动时间轴，再比较封存源码。检查三种发射手柄、有限平面边沿、Shift 拾取、撤销、取消和仅预览的独奏跟随。点击「定位峰值」后工程保持干净。
2. 复用原版雨落池塘的源码，只改 A 版的标识和标题。B 和 C 的 18 滴初始雨逐滴比较种子、出生刻、坐标和速度。降低绘制密度后再次比较碰撞位置、时刻、父子关系与速度。三版峰值不高于 37 点。上一版的原始压缩包仍在 `dist/studies/contact` 的三组 `legacy` 中。
3. 先用已知解析解验证同刻三次反弹、薄物体、平移表面、曲面法线、台阶子盒、接管发射和失效引用。检测数不足时拒绝编译。检查实例、代数、子步、视觉点数互不混淆。单件数据包用 Java 1.21.8 真实服务端验证关键帧及停止、重播。
4. Observer 分 roof、pond、practice 三组。每件四个机位，每机位逐刻和实时首测各一轮。每机位 27 张截图，每轮增加 80 刻尾段。池塘组完成第一轮后暂停并恢复，复用前验证每个文件。檐雨正面另用八次连续的 32 刻采集，拼成 256 帧的无声实拍。
5. 每轮逐刻核对编译预测与实收粒子包数、请求量，检查驱逐和尾段残留。标记间隔超过 100 ms 或单帧超过 50 ms 的机位保留首轮记录，按相同包和机位在全组正、逆序各复测一轮。复测若仍有超限，另存追加轮次。标记间隔、客户端帧长和发射数量分别报告。

在引擎目录执行。最后两项使用本地实测档案，缺少档案时不能用普通单测结果代替。

~~~bash
unset MCFX_GUI_CAPTURE MCFX_NEW_ONLY
cargo test --locked --manifest-path desktop/Cargo.toml -- independent61 eaves61 --include-ignored
cargo test --locked --test independent --test eaves
cargo run --release --locked --example visual -- examples/yanyu.mcfx.json 13 39 44 66 87
python3 examples/choreo_report.py --eaves
MCFX_EAVES_STUDY="$PWD/dist/studies/eaves" cargo test --locked --test wings eaves61
~~~

### 2026-12-26　首轮记录

下表为各作品四机位实时首轮中的最大值。每轮含 80 刻尾段。刻标记间隔取客户端主线程收到相邻标记的间隔。客户端帧耗时独立测量。两列都以毫秒计。

| 作品 | 实时存活峰值 | 最长刻间隔 | 最长客户端帧 |
|---|---:|---:|---:|
| 檐雨 | 821 | 60.627 | 12.703 |
| 余滴 | 295 | 59.199 | 10.938 |
| 池塘 A | 290 | 110.540 | 112.913 |
| 池塘 B | 286 | 245.835 | 49.936 |
| 池塘 C | 336 | 932.910 | 62.016 |
| 火星撞墙 | 232 | 219.403 | 22.038 |
| 水珠滑落 | 293 | 117.040 | 21.244 |
| 落叶归根 | 280 | 280.650 | 16.093 |

32 轮实时首测共收到 152,180 个粒子包。两件主作品四个机位均未超限。池塘出现 5 次刻间隔超限，另有 2 个长帧。练习出现 4 次刻间隔超限。池塘 C 侧视第 27 刻的间隔最长，主要时间落在服务端写包阶段。同一版的长帧在俯视第 47 刻。池塘 A 近景第 240 刻已经进入尾段，标记超限和长帧在这一刻同时出现。单次测量不足以断定由粒子数或碰撞计算导致。

池塘组复测近景、侧面、俯视，18 轮共 70,014 包。最长标记间隔 59.134 ms，最长帧 18.080 ms。C 侧视第 27 刻两轮分别为 50.355 和 50.604 ms。练习组复测正面、侧面、俯视，18 轮共 54,780 包。最长标记间隔 93.468 ms，最长帧 13.749 ms。两组复测均无超限。首测与复测逐刻包数和请求量符合编译预测，无粒子驱逐和尾段残留。首测异常没有稳定重现，原因未定。归档测试固定了每一处首测异常的位置和记录阶段，并要求全部相关机位的正逆序复测通过。

## 0.62　交互面造型与动态绑定

[交互造型](SURFACE.md) · [制作过程与逐作品预算](../examples/BAMBOO.md) · [实机画廊](../dist/studies/bamboo/gallery/index.html) · [实机短片](../dist/studies/bamboo/gallery/bamboo.mp4)

1. 从空白画布操作 Studio，以鼠标与键盘完成听竹、一倾、三版水珠滑落以及斜面描边、旋盾弹火、两段引流。重开导出工程，拖动时间轴、切换工具后比较源文件。单独检查四种动画手柄、K 记帧、拖动改时、删除、复制、换绑、解除、转点集、撤销和取消。
2. 对照三个层次。原版与 0.61 的水珠滑落统一标识后比较源码和函数。原版与绑定版的三滴水逐样本、逐事件相同，逐刻比较粒子指令的多重集合。动态版只增加倾转关键帧，确认首次触面仍在第 16 刻，后三个事件由 51、57、73 刻变为 53、59、75 刻。把一倾的运动继承改为 0，检查离开时刻保持第 120 刻，入水时刻从第 138 刻提前到第 133 刻。
3. 用解析解检查 90° 旋转面在半刻扫中静止粒子、有限边界外不触发、半径 0.25 的粒子碰到膨胀球体后保持世界半径。旧造型点探针与独立粒子共用运动姿态。对六种规则面逐点逆变换，检查轮廓到判定面的距离。减少绘制预算、关闭自适应时，碰撞记录必须保持一致。检测超限应停止编译并提示。
4. 每件在 Java 1.21.8 测试服验证关键刻、停止及重播。Observer 的 reed、ramp、practice 三组在正面、侧面、近景、俯视各执行逐刻和实时两种采集。每机位留 27 张原始截图，播放后再观察 80 刻。ramp 首轮后暂停，校验已完成轮次再续测。听竹正面另采 8 段连续 32 刻的画面，合成 256 帧的无声短片。
5. 对照每刻包数、粒子请求数和命令数，核对驱逐、尾段残留及封存包指纹。时间记录里单帧超过 50 ms 或相邻刻标记超过 100 ms 时，保留首测，以相同机位、照明和数据包对全组做正逆序实时复测。若再次超限，另存追加数据。计数正确与播放流畅分别报告。

在引擎目录重跑专项检查。最后两项需要本地实机档案，单元测试无法替代它们。

~~~bash
unset MCFX_GUI_CAPTURE MCFX_NEW_ONLY
cargo test --locked --manifest-path desktop/Cargo.toml -- surface62 bamboo62 --include-ignored
cargo test --locked --test surface --test bamboo
cargo run --release --locked --example visual -- examples/tingzhu.mcfx.json 39 55 111 114 124 138
python3 examples/choreo_report.py --bamboo --slip61 dist/studies/eaves/practice/profile.zip
MCFX_BAMBOO_STUDY="$PWD/dist/studies/bamboo" cargo test --locked --test wings bamboo62
~~~

### 首测结果

四机位共 64 轮、17,792 刻，实收 272,032 个粒子包。每刻与预测相符，未观察到驱逐或尾段残留。总计 864 张截图。下面列出各作品跨机位的最高存活数、最长标记间隔和最长帧。存活峰包含余辉，与命令预算分开统计。最后两列是四机位实时首轮的累计超限次数。

| 作品 | 逐刻存活峰 | 实时存活峰 | 标记间隔 ms | 帧长 ms | 间隔超限 | 长帧 |
|---|---:|---:|---:|---:|---:|---:|
| 听竹 | 855 | 853 | 85.102 | 11.168 | 0 | 0 |
| 一倾 | 372 | 388 | 59.953 | 14.09 | 0 | 0 |
| 水珠 A · 原版 | 296 | 305 | 236.441 | 40.984 | 1 | 0 |
| 水珠 B · 绑定 | 296 | 371 | 760.451 | 119.769 | 8 | 2 |
| 水珠 C · 倾转 | 300 | 305 | 127.792 | 38.184 | 1 | 0 |
| 斜面描边 | 228 | 230 | 336.588 | 23.296 | 1 | 0 |
| 旋盾弹火 | 265 | 255 | 247.835 | 34.439 | 4 | 0 |
| 两段引流 | 256 | 262 | 432.301 | 109.041 | 3 | 1 |

听竹的固定进水槽、石块各重绘 60 次，活动竹槽重绘 84 次。普通轮廓省略 77 点，1,056 个保护点均保留。全部八件都没有遗漏轮廓保护点，也没有触及物理检测、实例数或代数上限。水珠 A 与 0.61 水珠滑落的四机位逐刻和实时记录对齐后，每刻包数、请求量与命令数一致。水珠 B 与 A 的指令多重集合相同，客户端的粒子寿命及实际绘制节奏仍会影响存活峰值。

ramp 在 1/24 轮主动暂停并校验续测。practice 在 21/24 轮后实际中断，恢复时识别未完成的一轮，回滚到已校验的边界，重跑后三轮。两组都保留了原有完整轮次的文件指纹。另有 8 个数据包通过独立服务端的 73 项断言。共享工程与工作区校验分别通过 61 和 20 项。

### 复测与验收结论

**播放稳定性回归未通过。** 按同一版本同一阶段至少两轮超限的标准，`gaps.json` 保留四项累计告警。水珠 B 的播放期出现 3 轮，斜面描边和旋盾弹火的播放期各 2 轮，两段引流的尾段出现 2 轮。首测期间有编译和独立校验并行运行，复测时已结束。样本还不足以把异常归因于某一种粒子造型或后台任务。

| 机位与轮次 | 包数 | 最长间隔 ms | 最长帧 ms | 间隔超限 | 长帧 |
|---|---:|---:|---:|---:|---:|
| 水珠三版，近景、侧面、俯视正逆序 18 轮 | 51,732 | 83.461 | 11.145 | 0 | 0 |
| 三个练习，近景、侧面、俯视正逆序 18 轮 | 49,974 | 177.547 | 12.650 | 1 | 0 |
| 三个练习，俯视追加正逆序 6 轮 | 16,658 | 59.008 | 12.996 | 0 | 0 |

练习组复测异常发生在斜面描边逆序俯视第 102 刻。当刻发 9 条命令，实收 9 包。服务端标记间隔 50.010 ms，排队间隔 49.995 ms，写出间隔 181.750 ms，客户端网络回调间隔 181.584 ms。客户端 GC 与自动保存增量均为 0。追加六轮没有超限，仍保留原复测。档案测试逐刻核对数据、异常所在的刻及累计告警状态。通过档案核对只能证明记录一致。

总计 106 轮，28,880 刻，实收 390,396 包，发射匹配，无驱逐或尾段残留。另有八段各 32 帧的逐刻录制，仅用于合成 1280 × 720、20 fps、12.8 秒的短片。复测资料在各组的 `recheck.zip`，追加数据在 `practice/quiet.zip`。多机位画廊可从顶部告警跳转到对应的实测记录。

## 0.62.1　服务端诊断

原封的 0.62 作品及其首测、复测、四项重复告警保持原样。新增独占构建对照和单后台分析进程对照，使用「斜面描边」、水珠 B、空场和每刻 36 点四个样本。两组共 4,224 个标记、47,560 个粒子包，逐刻一致。单独的人工 GC 对照检出了与 204.344 ms 间隔重叠的 195.891 ms 服务端安全点。各组峰值、信号含义和限制见[时钟诊断](CLOCK.md)。

## 0.63　独立粒子外观与事件图案

[八件作品与完整预算表](../examples/LOTUS.md) · [视口及图案控制](EVENT-PATTERN.md) · [四机位画廊](../dist/studies/lotus/gallery/index.html) · [生莲短片](../dist/studies/lotus/gallery/lotus.mp4)

- 从空白画布开始，用 Studio 的鼠标和键盘事件依次创建、保存和导出八件作品。按操作步骤生成，核对保存的作品与留档逐字节一致。独立测试覆盖点编辑、三个手柄、变换取消、撤销、工程图案返回、独奏和区间循环。
- 「一倾」的 A 版保留五滴水。B 版只换本体和拖尾外观，逐点坐标和命令数不变。C 版改成贴面金印、银丝与自绘入水图案。三版的运动、到边、脱离、碰撞与结束记录一致。
- 「生莲」保留「听竹」的 27 条轨迹和每刻 90 点的上限。让竹影错开刷新后，24 组图案完整出场，总发射量从 13,998 降到 13,785。回归测试撤销错峰会复现第 112 刻的预算冲突。「一瓣」只留第一滴水和一片花瓣，峰值 25 点，全程 1,667 点。
- 八件作品分别通过原版 Java 1.21.8 服务端的导入、播放和收尾检查，共 69 项断言。观察客户端在每件作品停止发射后继续记录，240 刻作品按 320 刻采样，184 刻练习按 264 刻采样。事件图案实例统计与客户端存活峰值分开。

### 首测和画面

正面、侧面、近景、俯视各做一轮逐刻校验和一轮实时播放。64 轮共 19,136 刻，收包 247,776 个。逐刻计数一致，尾段无残留、无驱逐，服务端探针没有漏记。每个机位取 27 个时刻，共 864 张实拍。近景第 145 和 153 刻可以看到「生莲」的粉色花瓣多次重叠，青白水滴还在落下。「一瓣」去掉周围的竹影和石阶，只留单瓣，向上弯曲的轮廓更容易看清。看小范围练习时，可在画廊中将鼠标移到落点附近，两边一同放大。

下表统计 32 轮实时首测。标记间隔超过 100 ms 的记录有 4 处，单帧超过 50 ms 的记录有 0 处。各列最大值可能来自不同机位。

| 作品 | 最长标记间隔 ms | 最长帧 ms | 超限位置 |
|---|---:|---:|---|
| 生莲 | 59.256 | 29.578 | 无 |
| 一瓣 | 537.853 | 11.930 | 侧面 61 刻 |
| 一倾 A | 102.891 | 26.571 | 正面 227 刻 |
| 一倾 B | 145.179 | 10.879 | 侧面 47 刻 |
| 一倾 C | 58.497 | 10.807 | 无 |
| 落水生纹 | 66.386 | 31.072 | 无 |
| 旋盾留印 | 109.120 | 26.539 | 正面 57 刻 |
| 光丝断落 | 77.381 | 20.458 | 无 |

其中三处与服务端安全点重叠。「一瓣」第 61 刻的写入完成间隔为 533.385 ms，安全点重叠 483.202 ms，当刻 7 条粒子命令合计 0.083 ms。「旋盾留印」第 57 刻有 35 条粒子命令，合计 0.254 ms，未发现安全点重叠。保留未归因状态。另一次允许后台分析的六轮压力实验有 4 处长间隔和 1 个长帧，见[时钟诊断](CLOCK.md)。压力实验与正式统计分开。

### 复测

固定相同的 ZIP、灯光和机位，按正反两种顺序播放组内全部作品。首轮复测 22 轮，共收 79,326 包。

| 组别和机位 | 轮数 | 最长标记间隔 ms | 最长帧 ms |
|---|---:|---:|---:|
| 生莲与一瓣 · 侧面 | 4 | 59.011 | 15.789 |
| 一倾三版 · 正面和侧面 | 12 | 73.993 | 74.040 |
| 三个练习 · 正面 | 6 | 104.256 | 41.473 |

「一倾」B 版正面正序第 296 刻已进入尾段。当刻实收 0 包，客户端帧长 74.040 ms，粒子更新 0.010 ms，渲染 0.502 ms，未能确定其余等待来源。「光丝断落」正面逆序第 136 刻标记间隔为 104.256 ms，服务端写入完成间隔 64.947 ms，客户端网络回调间隔 78.774 ms，排队时间从 0.984 ms 增至 26.466 ms。两次记录均保留在相应的 `recheck.zip` 中。

对出现异常的两组正面各追加六轮，保存在各自的 `quiet.zip`。「一倾」最长标记间隔 58.909 ms、最长帧 24.759 ms。练习组分别为 59.050 ms、15.384 ms。追加 12 轮共收 31,040 包，均未超限。

**正式合计**　32 轮逐刻校验、66 轮实时播放，29,344 刻，实收 358,142 包，逐刻与编译结果一致，零驱逐、零尾段残留。实时播放共 5 处标记间隔超过 100 ms，1 帧超过 50 ms。按同一作品、同一阶段至少两轮标记间隔超限的标准，0.63 没有触发重复告警。不能据此断言主机停顿已消失。0.62 的四项累计告警保留在原版本档案。

短片采用「生莲」近景机位。八次实机逐刻采集各取连续 32 帧，按每秒 20 帧合成 1280 × 720 的无声短片，共 12.8 秒。这八次采集独立于上述 98 轮。随机余辉在片段交界处可能发生变化。档案复核命令如下。

```sh
MCFX_LOTUS_STUDY="$PWD/dist/studies/lotus" \
MCFX_BAMBOO_STUDY="$PWD/dist/studies/bamboo" \
cargo test --locked --test wings -- lotus63 bamboo62
```

[服务端时钟和恢复核对](../dist/studies/lotus/server-clock/README.md)按任务标识保留原始数据。采集「一倾」时一次进程中断，服务端已经写完 320 个标记，客户端未能写出完整文件。该次单边记录单独归档，恢复时复核已完成的 14 轮，并从中断轮次开头重新采集。上述统计只使用双端记录完整的正式轮次。

## 0.63.1　播放停顿与运行环境

[计时口径、环境对照和异常定位](CLOCK.md) · [部署验证方式](../observer-adapter/DEPLOYMENT.md)

复用 0.63「一倾」已归档数据包，四种堆配置各测两轮，四种部署对照各测四轮。先按相同作品和相同机位逐刻比对收包，再核对主线程、写入完成和 JFR 时间锚点。24 轮全部匹配，73,320 包，零驱逐、零尾段残留。保留 6 次间隔超限和 7 个长帧。最长间隔 857.9 ms，JFR 显示约 805.9 ms 与服务端 GC 暂停重合。同包复用期间也能发生这类停顿。不开启全局强制 GC，不把小样本的堆配置结论应用到玩家机器。

Studio 使用「一瓣」旧报告验证第 61 刻的保持和随后追赶，原始时间戳和旧版告警不变。0.62 的四条重复告警、0.63 的五次间隔超限与一个长帧按原档案保留。新增诊断对照与艺术验收分别计数。

## 0.64　事件图案动画与分层编排

[八件作品和预算表](../examples/BLOSSOM.md) · [编辑指南](CLIP-EDIT.md) · [四机位对照](../dist/studies/blossom/gallery/index.html) · [花时短片](../dist/studies/blossom/gallery/blossom.mp4)

### 创作与导出

- Studio 自动操作从空白画布依次创建、保存并导出「花时」「初绽」、三版「生莲」和三个练习。八份工程真源逐字节一致。重开、切页和拖动时间指针不改写原稿。测试还覆盖插值落键、拖动、取消、撤销、局部循环、独奏和返回主轨。
- 「花时」沿用「生莲」的 27 条物理轨迹和每刻 90 点的峰值。八次入池分别独立启动，包含第 199 刻的两次。青环、外瓣、内瓣与飞蕊每朵合计 99 点，原有拖尾恢复 19 点，全程净增 11 点。「初绽」只保留一滴水和单层造型，峰值 22 点，总量 1,615 点。
- 「生莲」A 保留旧版 13,785 条粒子指令，B 与 C 仅切换智能采样。C 在内瓣的 +8、+12、+16 落点，八朵花合计多用 48 点，同时释放 7 个拖尾点的空间。三个版本对照逐刻轨迹、物理事件和可见点位。第 143 和 211 刻适合比较内瓣的转折。
- 八个数据包在独立 Minecraft Java 1.21.8 原版服务端通过 95 个断言，包含「初绽」第 207 刻无新画面时的计时。共享工程和全工作区的验证分别通过 61 项、20 项。Studio 与编译器使用同一条分层采样路径，复核控制点与样点的逻辑顺序。
- Observer 采用默认 G1 堆配置、主线程探针和已加载控制包复用，关闭 JFR。每件作品采集正面、侧面、近景、俯视各 27 个指定时刻。240 刻作品记录 320 刻，184 刻练习记录 264 刻。逐刻采集含画面冻结和回读，仅用实时轮次评价停顿。

### 机位与对照

32 轮逐刻校验均已完成，保留 864 张游戏原图。「花时」近景第 151 刻可见粉色外瓣和浅色花蕊，多个入水点在画面右下方靠得很近。俯视适合看整体排布，检查局部时在画廊点「聚焦花瓣」锁定比较区。原版粒子会短暂存留，画面上同时可见的点数与该刻新发射量有区别。

「生莲」B 与 C 在第 143 刻的正面实收从 77 到 89 包，第 211 刻从 24 到 36 包。两处的差别都对应两个实例各绘制 6 个内瓣点。三版对照共 24 轮，第 16 轮采集进程中断。保留原有 15 轮凭证，恢复控制包和灯光后重新采集剩余 9 轮。中断的半轮未计入结论。

### 首测

首测包含 32 轮逐刻和 32 轮实时播放，共 19,136 刻、490,416 包。首测的 3 次标记间隔超限和 4 个长帧都出现在「花时」近景或俯视机位。其他七件作品的 28 轮实时首测均未出现超限。下表按作品列出实时轮次最大值，不同列的峰值可能来自不同机位。

| 作品 | 最长标记间隔 ms | 最长帧 ms | 超限位置 |
|---|---:|---:|---|
| 花时 | 185.276 | 94.185 | 近景 37 刻间隔、近景 220 刻间隔、近景 36 刻长帧、俯视 119 刻间隔、俯视 25 刻长帧、俯视 120 刻长帧、俯视 186 刻长帧 |
| 初绽 | 59.653 | 11.413 | 无 |
| 生莲 A | 67.674 | 27.110 | 无 |
| 生莲 B | 61.860 | 22.836 | 无 |
| 生莲 C | 59.885 | 20.115 | 无 |
| 涟漪渐远 | 59.893 | 23.976 | 无 |
| 星芒绽放 | 58.954 | 31.754 | 无 |
| 花瓣舒展 | 59.365 | 20.801 | 无 |

「花时」近景第 220 刻，服务端安全点与写入完成间隔重叠 141.579 ms，该刻主线程 CPU 用时 1.930 ms，粒子命令执行合计约 0.070 ms。近景第 37 刻的间隔在写入至网络回调阶段放大，前一帧与客户端 G1 Remark 重合。俯视第 119 刻主要等待发生在客户端队列，第 120 刻有 94.185 ms 的渲染长帧。三个样本的时序不同，无法用同一个原因解释。

### 复测与结论

在原近景和俯视机位用同一批 ZIP 分别按 AB、BA 复放「花时」「初绽」。8 轮复测均未再超限。「花时」复测最长标记间隔为 60.207 ms，最长帧为 12.686 ms。「初绽」复测最长间隔 86.503 ms，最长帧 42.862 ms。

**运行结果**　32 轮逐刻和 40 轮实时共 21,696 刻、552,060 个粒子包，逐刻均与编译结果一致。没有粒子驱逐、尾段残留或探针丢记录。实时首测和复测合计 306,852 包。保留 3 次标记间隔超限和 4 个长帧。**播放稳定性仍有告警**，因为同一作品「花时」在两个机位的播放阶段都发生过停顿。复测未重现，不清除首测告警。

「花时」短片由 8 次独立近景采集各取连续 32 帧，按 20 fps 合成为 1280 × 720、12.8 秒的无声演示。各段发射量逐刻相同，原版余辉可能在接缝处不同。短片用于观察造型与运动，不用于证明实时播放流畅。这 8 次采集不计入 72 轮正式统计。

复核时在引擎目录执行以下命令。验证内容包括原始标记与数据包、JFR 进程配对、恢复前后的文件摘要、画册和影片的逐刻计数。

```bash
MCFX_STEADY_STUDY="$PWD/dist/studies/steady" \
MCFX_LOTUS_STUDY="$PWD/dist/studies/lotus" \
MCFX_BLOSSOM_STUDY="$PWD/dist/studies/blossom" \
cargo test --locked --test wings -- steady631 lotus63 blossom64
```

## 0.64.1　服务端内存与播放稳定性

[实验方法](../observer-adapter/MEMORY.md) · [逐轮数据](../dist/studies/memory/index.html) · [保留的告警快照](playback-0641.json)

- 1.21.8 原版专用服，Windows 观察客户端，统一近景。分别启动 5 个 JVM，短测每组 21 轮，长测 57 轮。使用同一组空场、0.63「一倾」、0.64「花时」原包。共计 141 轮、45,120 刻、791,997 包。独立读取 141 份原始计数逐刻比对编译结果、原包哈希和服务端主线程，不存在换包、漏包、驱逐、探针丢录或尾段未清。
- 实验前后的原世界包、作品选择和灯光一致。原始记录 507 个文件校验通过。便携摘要和 141 轮浏览器交互复核通过。首四组分别保留 5、1、1、2 次间隔超限。最后的长测仍有两次与服务端 Remark 重合的间隔超限。5 个客户端长帧独立记录。分代 ZGC 空场 740.592 ms 异常尚未查清。详见[播放时钟](CLOCK.md)。
- 轻量《花时》独立校验。普通帧和距离档展开后逐行一致，原版服务器 9 项断言通过。该包未用作上述五组的输入。

## 0.65　事件实例编排与群体构图

[从零制作](../examples/TWINS65.md) · [按场景选择操作](GROUP-EDIT.md) · [四机位对照](../dist/studies/twins65/gallery/index.html)

- 「并蒂」「双生」、三版「花时」和三个练习均以 Studio 的键鼠事件从空白画布创建、保存、导出并核对源文件。在 940 × 640 小窗和长列表下核对编组。覆盖视口框选、单次和整簇操控、拖放错拍、撤销、取消、切页、局部循环与隐藏层重排。单独重开与拨动时间轴不会弄脏工程。
- 8 件作品共用 27 条物理轨迹、43 次碰撞和 8 次入池事件，逐个采样点比对位置、速度、力和休眠状态。全程 240 刻，峰值均为 90 条。编排版与联合预算版只有身份、名称与联合分配开关不同。「群花让位」特意保留 13 个转折的漏采记录。8 个独立包各通过 14 条原版服播放检查。
- Studio 全量 273 项通过。对并行编译更换测试文件的情形，另以独立副本验证子进程退出后仍可恢复。共享工程 61 项、工作区 20 项通过，按需切换 67 次，309 份素材内容保持不变。

重新核对实机档案时在引擎目录运行以下命令。没有设置相应环境变量的常规测试不计作档案核验。

```sh
MCFX_MEMORY_STUDY="$PWD/dist/studies/memory" \
MCFX_BINDI_STUDY="$PWD/dist/studies/twins65" \
MCFX_BLOSSOM_STUDY="$PWD/dist/studies/blossom" \
cargo test --locked --test wings -- memory641 bindi65 blossom64
```

### 0.65 首次采集

8 件作品，同一场地、机位和灯光。正面、侧面、近景、俯视各采 27 帧，合计 864 张。每件作品每个机位做一次逐刻和一次实时记录，均含 240 刻播放和 80 刻尾段。下表的峰值与最大耗时取首次四个机位各自的最大值。存活量包含原版粒子余辉，不能由单刻发射量直接换算。

| 作品 | 每轮包数 | 逐刻存活峰值 | 实时存活峰值 | 最大间隔 ms | 最长帧 ms |
|---|---:|---:|---:|---:|---:|
| 并蒂 | 13,771 | 775 | 847 | 59.811 | 12.581 |
| 双生 | 8,219 | 528 | 553 | 59.616 | 12.257 |
| 花时 · 原版 | 13,796 | 768 | 836 | 59.966 | 12.915 |
| 花时 · 编排 | 13,687 | 775 | 829 | 60.718 | 19.622 |
| 花时 · 联合预算 | 13,636 | 757 | 820 | 110.389 | 26.750 |
| 单朵晚开 | 13,769 | 773 | 838 | 67.057 | 16.608 |
| 双滴共环 | 13,780 | 783 | 829 | 94.686 | 56.026 |
| 群花让位 | 13,561 | 783 | 800 | 59.578 | 15.839 |

首次逐刻与实时各 32 轮、10,240 刻、416,876 包。「并蒂」正面逐刻完成后，侧面采集中断。保留前一 JVM 的首轮记录和未完成侧面的证据。重启同配置的预览服，核对现场、数据包和源码，复用已确认的正面轮次，侧面整轮重新采集。跨进程不直接相减时钟。对照组和练习组分别在完成 1 轮和 12 轮后暂停恢复，逐项比较续测前后的记录。

1. 「花时 · 联合预算」俯视首轮第 29 刻标记间隔 110.389 ms，同期服务端暂停 56.099 ms。该刻粒子命令耗时 0.040 ms。既有部署与纯净 G1 的长测已说明类似异常也可能出现在没有双花的时刻。
2. 「双滴共环」正面首轮第 123 刻出现 56.026 ms 客户端长帧，其中约 39.9 ms 与客户端 G1 Remark 重合。该帧建粒耗时 0.139 ms、更新 2.707 ms。整轮最长标记间隔 94.686 ms。

### 构图对照

「花时」A 与 0.64 的原始记录同机位、同采样刻，逐刻命令和接收量一致。第 199 至 219 刻，同款、同刻、位置距离小于 0.01 格的粒子对数分别为 99、10、1，计算依据为导出的粒子坐标。第 211 刻的实拍，在近景下粉色像素中间 90% 的水平跨度依次为 157、294、290 像素，侧面为 53、44、43 像素。两朵花在正面和近景分开，沿展开方向的侧视仍有遮挡。原始数据在 `dist/studies/twins65/hua64.json`。「并蒂」近景短片由 8 次逐刻实拍顺序合成，256 帧、20 fps，12.8 秒。实时帧耗时以实测报告为准。

### 复测与结论

三版「花时」俯视按正逆序复测 6 轮，间隔最长 85.095 ms、单帧最长 45.560 ms。三个练习正面同法复测 6 轮，间隔最长 70.322 ms、单帧最长 36.730 ms。两组均未重现超限。首测两条异常留在画廊和告警记录中。0.64「花时」的累计告警保持原样。

总计 32 轮逐刻、44 轮实时，合计 24,320 刻、998,210 个粒子包，逐刻数量一致，零驱逐、零尾段残留。实时部分 14,080 刻、581,334 包。短片及未完成的采集中断片段未计入。采集结束后还原原场地和作品选择，实验服与观察客户端均退出。

[0.65 逐轮实时记录](playback-0650.json)保留首测、复测、原始报告摘要和两个超限窗口。逐刻截图与短片不参与实时耗时统计。

## 0.65.1　JVM 长测

- 保留 [0.65 告警](playback-0650.json)。[七组长期与短时对照](playback-0651.json)由六个新启动的实验环境和历史 15 分钟基线组成。六个新组共 174 轮，55,680 刻，1,468,098 包。模板、时钟、JFR、源包、逐刻收包及 GC 日志在原实验目录独立保存。
- 延后类卸载组中断过一次。[前 87 轮](playback-0651-interrupted.json)仅供诊断。新进程重新跑满 114 轮的 30 分钟档，开播前完整回收 3 次。播放中 5 次收包间隔超过 100 ms，2 次与服务端回收重合。4 次客户端长帧中 3 次与客户端 Remark 重合。未改变用户启动参数。
- 五组单包试验每组实收 165,552 包。两组重载各有 12 次部署，普通包共耗时 6.384 秒，轻量包共 3.520 秒。轻量包常驻时仍有一次间隔超限。详见[指标与实验边界](STABILITY.md)。
- 原有报告、完整实验与中断前缀均在 Chromium 验证过轮次选择、告警跳转与窄屏布局。Studio 读取完整实验，拒绝把中断诊断当成完整实验。

## 0.66　空间构图与多视角动态编排

- 按[创作步骤](../examples/LANTERN66.md)从空白画布通过 Studio 键鼠输入重做「流灯」「双灯」、三版「并蒂」和三个基础练习。保存、导出、重新打开与内置源逐字核对。另测路径点增删、手柄拖动、取消、时间轴改刻、撤销和建议预览。旧工程写键再删光后原有省略字段不变。
- 三版「并蒂」峰值均为每刻 90 个，全程均为 13,771 个。A 与 0.65 原包的 27 个采样时刻、四机位、逐刻与实时收包及发射命令一致。B 修改空间键，C 再应用四机位建议和连续轮廓保护。B 与 C 有两处变量。第 211 刻三版侧面粉色像素主体横向跨度为 43、62、82 像素，俯视分别为 91、86、82 像素。
- 8 件作品逐刻比对 27 条水滴轨迹、43 次碰撞。独立 1.21.8 验证服每件通过 14 项断言。完整工程校验 61/61，工作区 20/20。75 次工程切换覆盖单件、全量及恢复「流灯」。317 份创作素材内容未改变。8 份 ZIP 强制重建后逐字节一致。
- 502 项引擎测试与 278 项 Studio 测试通过，单独运行离屏截图用例。29 项工程工具测试与 108 项 Observer 测试通过。两套 Clippy 和格式检查通过。复核真实档案时在引擎目录运行以下命令。

```sh
MCFX_LANTERN_STUDY="$PWD/dist/studies/lantern66" \
MCFX_BINDI_STUDY="$PWD/dist/studies/twins65" \
cargo test --locked --test wings -- lantern66 bindi65

MCFX_STABILITY_STUDY="$PWD/dist/studies/stability" \
cargo test --locked --manifest-path desktop/Cargo.toml -- lantern66 spatial66 memory_report
```

### 实机画面与播放

同一原版 1.21.8 专用预览服，影棚灯光、默认 G1，正面、侧面、近景与俯视。每件每机位 27 张，共 864 张 1280 × 720 原图。近景短片由八段逐刻采集合成，256 帧，20 fps，12.8 秒。原图与短片只用于视觉复核。实时数据见[逐轮告警记录](playback-0660.json)。

| 项目 | 轮数 | 实收包 | 最长间隔 ms | 最长客户端帧 ms |
|---|---:|---:|---:|---:|
| 实时首测 | 32 | 371,148 | 68.675 | 55.312 |
| 练习俯视正逆序复测 | 6 | 62,246 | 76.677 | 69.717 |
| 同机位追加复测 | 6 | 62,246 | 60.013 | 11.908 |

44 轮均无超过 100 ms 的间隔。首测「前后错落」俯视第 60 刻，55.312 ms 长帧与客户端 Remark 重合 46.5 ms。复测「聚散成环」俯视第 249 刻，69.717 ms 长帧与客户端 Remark 重合 67.8 ms。第 249 刻处于停止发射后的尾段。追加复测没有超限，前两次告警保留。

逐刻、实时与短片共 84 段，26,368 刻都已匹配服务端时钟。原实验服 424 份文件摘要保持一致。离线画廊通过 Chromium 及 Windows Edge 交互、四种宽度与短片播放检查。隔离目录重新生成画廊与报告逐字节一致，独立归档预检覆盖 904 个条目。

桌面独立目录解压 2,684 份文件，逐文件哈希一致。Windows 上验证 90 份粒子预算、80 个数据包全部文件、24 份物理真源和共享工程。实际启动窗口在 168 DPI 的工作区内完整可见，按 F8 打开历史，可返回并正常退出。交付 ZIP 为 762,584,527 字节，SHA-256 为 `54e7528d44726d7583c21c8d09ec43a4a21beaa2b23e910c30f6c4fbdf189d0b`。

## 0.67　群体运动引导与智能避让

从引擎目录执行。GUI 验收在临时目录从空白作品重做八件，保存并导出，逐字节比较源文件。另测重开与可撤销编辑。曲线最小距离取同刻的三维连续运动，画廊从留档数据读取，不能用颜色阈值代替几何验证。

```sh
cargo test --locked --test guidance --test stream --test lanterns --test spatial
cargo test --locked --manifest-path desktop/Cargo.toml -- guidance67
cargo test --locked --manifest-path desktop/Cargo.toml -- gui_only_from_blank_stream67
cargo test --locked --manifest-path desktop/Cargo.toml -- streams_reopen
cargo run --locked --example visual -- --guide 0 2 0 examples/{flow67,pass67,deng_a,deng_b,deng_c,line67,queue67,meet67}.mcfx.json > /tmp/stream67.motion.json
cmp /tmp/stream67.motion.json examples/stream67.motion.json
MCFX_LANTERN_STUDY="$PWD/dist/studies/lantern66" MCFX_STREAM_STUDY="$PWD/dist/studies/stream67" cargo test --locked --test wings -- all_cameras
python3 examples/choreo_report.py --stream67
```

四机位每件各取 27 张，共 864 张，当场重做的流灯 A 另外与 0.66 的 108 张历史截图配对。实时首测、复测和独立长测分别记账。实验方法见[客户端 JVM 对照](CLIENT-JVM.md)。实机短片须有连续 256 刻，使用 8 段独立逐刻采集并按 20 FPS 合成。该短片只用于核对动作。

## 0.68 · 墨境与逐流

[八件作品的制作步骤与命令量](../examples/INK68.md) · [渲染与规则](VISION.md) · [逐轮告警](playback-0680.json) · [四机位实拍](../dist/studies/ink68/gallery/index.html)

在引擎目录执行。旧「逐流」及「借道」的 0.67.0 包位于 stream67/flow/legacy，保留原始指纹。新作的视觉寿命统计对应保存的真源和实际发射序列。第一条命令还会重开八件作品并检查撤销和重做。

```sh
unset MCFX_GUI_CAPTURE
cargo test --locked --manifest-path desktop/Cargo.toml -- ink68 vision68
cargo test --locked --test vision68 --test ink68
cargo run --locked --release --example visual -- --vision examples/{koi68,solo68,flow_a,flow_b,flow_c,ember68,trace68,cross68}.mcfx.json > dist/ink68.vision.json
cmp dist/ink68.vision.json examples/ink68.vision.json
MCFX_INK_STUDY="$PWD/dist/studies/ink68" MCFX_STREAM_STUDY="$PWD/dist/studies/stream67" cargo test --locked --test wings
python3 examples/choreo_report.py --ink68
```

同一套原版 1.21.8 客户端，每组 4 个机位各取 27 张，另有 108 张旧逐流基准。实时采集每轮包含 80 刻尾段，游鱼和一尾各 380 刻，其余 320 刻。近景实拍短片由 10 段逐刻采集合成，含 20 刻片尾。短片不能用来证明实时播放无停顿。

本轮在独立预览服完成 32 轮逐刻、32 轮实时和 10 段短片，共 24,640 刻。两类对照各收到 204,220 包，逐刻无驱逐、无片尾残留。32 轮实时首测均未达到复测阈值。逐流 A 与 0.67 的 11,359 条粒子指令和四机位逐刻、实时收包一致，108 对新旧画面可在画廊切换。三个实验组的图表与四机位经 Chromium 复核，Windows Edge 校验了四个窗口宽度和 H.264 播放。回放结束后核实独立客户端退出、预览服停止、控制包归位和主实验室文件未变。

[后台任务](JOBS.md)与[服务端分配诊断](ALLOCATION.md)独立记账。早期的 5 次告警与本轮分配实验的 4 次间隔告警、1 次长帧仍保留。八件作品通过短时回放检查，长期稳定性仍需观察。

## 0.69 · 局部绘制和月环保护

从「空白造型」按[制作手册](../examples/BRUSH69.md)完成九份新工程。共享工程保留旧版游鱼和逐流。现场对照额外重编逐流原版和多角度避让版。请保留 0.68 的 fish、wake、practice 目录和原编译包，尤其是 fish/profile.zip 的 108 张对应画面。

```bash
cargo test --locked --test brush --test art69 --test ink68 --test vision68 -- --nocapture
cargo test --locked --manifest-path desktop/Cargo.toml -- brush69 vision68 gui_only_from_blank_ink68 shift_picks_source_geometry_for_a_new_point_emitter
cargo run --quiet --locked --example visual -- --vision examples/{dian69,bai69,koi_a,koi_b,koi_c,red69,tri69,mist69,flow_a,flow_c,moon69}.mcfx.json | cmp - examples/brush69.vision.json
python3 examples/choreo_report.py --brush69
MCFX_BRUSH_STUDY="$PWD/dist/studies/brush69" python3 -m unittest discover -s tests -p test_moon_pixels.py
MCFX_BRUSH_STUDY="$PWD/dist/studies/brush69" MCFX_INK_STUDY="$PWD/dist/studies/ink68" cargo test --locked --test wings
```

核对游鱼原始轨迹和双眼在全程的对应关系。逐流护月只增加一层属性，灯光避让路径不变。逐个检查 60 次月环发射的 8 个点，再看正面图像左上角为 (712,207)、右下角不含 (846,340) 的区域。以同包同机位第 1 刻为底图，在第 199、211、216、221 刻统计任一 RGB 通道差值大于 32 的像素。实际画面仍受粒子随机寿命影响。仅在完成实测后核对[首测与追加记录](playback-0690.json)。

### 0.69 首测

Java 1.21.8，默认 G1 服务端与客户端。每件作品从正面、侧面、近景和俯视各录一次逐刻及一次实时。两个鱼组各轮 380 刻，练习与月环各轮 320 刻，均含 80 刻尾段。表中存活量取四个机位的最大值。间隔和帧长取实时首测的最大值，含尾段。

| 作品 | 逐刻存活峰值 | 实时存活峰值 | 最长收包间隔 ms | 最长客户端帧 ms |
|---|---:|---:|---:|---:|
| 点睛 | 283 | 300 | 144.415 | 11.424 |
| 留白 | 169 | 177 | 66.883 | 11.243 |
| 游鱼 · 原版 | 406 | 434 | 67.152 | 35.211 |
| 游鱼 · 局部收笔 | 405 | 434 | 93.273 | 20.975 |
| 游鱼 · 轮廓保真 | 405 | 430 | 67.840 | 13.653 |
| 一点朱砂 | 68 | 66 | 59.300 | 22.191 |
| 一笔三色 | 124 | 122 | 84.485 | 54.128 |
| 墨散成烟 | 85 | 85 | 58.799 | 12.547 |
| 逐流 · 原版 | 673 | 677 | 58.330 | 19.657 |
| 逐流 · 多角度避让 | 468 | 477 | 58.419 | 12.091 |
| 逐流 · 护月 | 475 | 465 | 58.580 | 10.969 |

44 轮逐刻和 44 轮实时共 30,560 刻，各收 283,520 包。逐刻样本没有粒子驱逐或尾段残留。原始截帧与画廊相互核对，四个检查时刻的月环区域与原版变化像素数的绝对差合计从 672 降至 124。像素检验保留随机寿命差异，命令检验要求 480 次月环发射与原版逐条相同。

「点睛」正面第 67 刻出现 144.415 ms 的收包间隔，服务端 G1 Remark 安全点重合 137.967 ms。「一笔三色」侧面第 269 刻在尾段出现 52.868 ms 的长帧，近景第 228 刻在播放中出现 54.128 ms 的长帧。两次客户端长帧都没有记录到客户端 GC 重合，原因未定。

### 0.69 复测与收尾

同一批数据包按正序、逆序各跑一遍。点睛和留白正面共 4 轮，15,952 包，最长间隔 59.502 ms，最长帧 12.704 ms。三件练习在侧面及近景共 12 轮，18,120 包，最长间隔 67.462 ms，最长帧 14.066 ms。复测未再超限，保留首测三次告警，播放稳定性仍需跟踪。

正式逐刻与实时共 104 轮、35,920 刻、601,112 包。视频另取 10 段近景逐刻实拍拼成 320 帧，不用视频推算实时流畅度。两个服务端进程分别核对时钟。排除两次机位终检超时和一次人工暂停的片段，原始记录仍保存在 server-clock。专用客户端与预览服已退出，控制包、灯光、选中项与原实验室 424 个文件均通过复核。独立重建的画廊与原画廊逐字节一致。Chromium 和 Windows Edge 验证了机位切换、导航、警告定位与视频播放。

## 0.70　笔迹与书写时钟

- 从空白造型通过 egui 事件生成「幽兰」「一叶」「点睛」A/B/C 和三个练习。保存和独立导出后，逐字节核对八份源文件。另测自由手绘、四个平面与曲面、修线、撤销、画笔库和时间轴。重开样例须落在有效画面，切页不得擅改源文件。
- 点睛 A 要与原版仅差 ID 和名称。B/C 只改书写参数，对照起笔、笔尖、成形后的位置和颜色。叠加笔迹占用共享预算时，分开核对物理轨迹、事件、碰撞与视觉实例。
- 每组在四机位采 27 刻，各做精确和实时两种播放。每轮包含 80 刻尾段。按原版点睛的同刻同机位保留 108 帧参照。精确模式逐刻核对收包，实时模式保留所有告警和复测。短片逐刻复核 320 帧，不将拼接速度作为客户端帧率。
- 复用旧包时在相应组的 legacy 目录按摘要归档，持续核对旧版数据。先运行 Studio 和引擎的创作回归，再在已导入实机档案的工作区校验账本。

```bash
cargo test --locked --manifest-path desktop/Cargo.toml -- pen70 writing70
cargo test --locked --test stroke70 --test art70 --test brush
MCFX_PEN_STUDY="$PWD/dist/studies/pen70" MCFX_BRUSH_STUDY="$PWD/dist/studies/brush69" \
  cargo test --locked --test wings -- pen70 brush69
MCFX_IO_STUDY="$PWD/dist/studies/io691/summary.json" \
  cargo test --locked --manifest-path desktop/Cargo.toml -- io_report_checks
```

## 0.71　时域采样与视觉连续性

- 从 Studio 空白造型建立、命名、保存和独立导出 [行云与十件新作](../examples/CLOUD71.md)，另载入原始「点睛 · 动态书写」。`gui_only_from_blank_cloud71` 对照十份真源。回归含手画留白、取消、跨闭合缝标记、撤销与重开、预算不足提示、F6 固定对照不改写作品、镜头变化与跳刻重置波动窗口。
- 11 个独立数据包经 1.21.8 真服 322 项断言，以及独立重编逐字节对照。整包发布再切回单件后 363 份素材摘要未变。「幽兰」三版峰值 57、合计 10,924 条，「点睛」三版 42、4,546 条。保留 0.70 原始档案。以旧版原包、真源摘要和原始轮次核对幽兰及点睛基线。两组三版只修改笔触时域设置、标识和展示名称，逐刻发射数相同。
- 隔离场、Studio 光照、正面、侧面、近景和俯视共 44 轮逐刻、44 轮首次实时、20 轮复测。含 80 刻尾段，逐刻与实时共 633,682 个粒子包。10 次交错录制另计。全部 118 轮对应 43,400 个完整的服务端时钟采样刻。无未配对轮次。关闭本轮客户端和服务端后复核选择、数据包和灯光，主实验场 424 个文件摘要一致。
- 每件每机位 27 张逐刻截图。11 件共 1,188 张，另保留 108 张旧版幽兰原图。分离目录重复导入，核对图像、计数、原始告警和画廊，归档预检 1,350 项。Chromium 和 Edge 检查四组导航、机位和窄屏操作。Edge 解码 1280×720 的 320 帧 H.264 近景，按 20 帧每秒播放 16 秒。该短片用来观察造型，另有独立实时测量。
- 「幽兰」五个时刻合并四个机位的缺口率，原版、交错、智能依次为 18.61%、3.69%、3.60%。高密率由 19.61% 增至 22.04%。「点睛」从 13 个候选时刻按弧长点跨两刻的位移 P90 选出第 273、161、258、189 刻。智能版快速四刻的合并缺口率 23.55%，原版 23.74%。近景改善 2.40 个百分点，正面增大约 2.58 个百分点，合并线外像素占比从 22.52% 升到 23.09%。不以发射坐标误差代替画面结论。侧面、俯视和正面分别保留在 `lan70.json` 的 `continuity` 记录中。
- [实时首测与复测](playback-0710.json)保留 7 次收包停顿，均落在客户端排队阶段。「动中留锋」俯视 6 次，「点睛 · 交错」正面 1 次，最长间隔 322.337 ms。首次实时共 11 个超过 50 ms 的客户端帧。复测仅「行云」近景尾段再现 1 帧 69.355 ms，最后避开存档的同机位组 4 轮最长 14.514 ms。20 轮复测没有重现收包停顿，根因未定。

复核时在引擎目录将 `MCFX_CLOUD_STUDY` 设为 `$PWD/dist/studies/cloud71`。运行 `cargo test --locked --test wings cloud71`、`cargo test --locked --test temporal71 --test art71` 与 `python3 -m unittest discover -s tests -p test_temporal_pixels.py`。在有实测包的工作区中，`python3 examples/choreo_report.py --cloud71` 重新生成画廊，`--archive` 另生成便携档案。使用 `cargo run --locked --example cloud71` 可重新导出像素核验的世界空间中心线。与 `examples/cloud71.centerlines.json.gz` 解压内容比较时需保留行尾换行。

用 `python3 -B examples/cloud71_audit.py` 单独复核点睛四刻，或将上述测试文件名换成 `test_cloud71_audit.py`。固定相机和背景，重新测量 76°、77°、78° 的差别并依次剔除单个时刻。正面四刻均出现更多缺口，近景差距中 73/88 来自第 273 刻。原版和智能版第 258–273 刻同序同指令，去掉 273 刻后近景缺口率差距为 0.56 个百分点。单帧改善不充分支持运动补偿的因果判断。

## 0.72　自适应发射与运动连续性

[从空白制作](../examples/SWIFT72.md)包含「墨境 · 燕回」「墨境 · 一掠」、三件基础练习、点睛三版和后续的四点保底练习。节奏工具和 F6 原排程对照共用逐刻数据。原排程对照保留时域采样，并给相同本体点配对随机外观。拖尾、接触判定和事件沿用原有时钟。参见[操作指南](CADENCE.md)及[编译与复算](CADENCE-ENGINE.md)。

- Java 1.21.8 专用预览实验室，同一台默认 G1 虚拟机、同一场地，正面、侧面、近景、俯视共 80 轮逐刻与 84 轮实时。逐刻和实时合计收到 704,340 包。各轮核对发射时刻、请求量、存活峰值、驱逐和 80 刻尾段。另有 10 轮近景回放，每轮从 320 刻中按顺序取 32 帧，合成 [16 秒无声短片](../dist/studies/swift72/gallery/swift72.mp4)。174 轮共 64,480 个刻，原始计时均可配对。
- [离线画廊](../dist/studies/swift72/gallery/index.html)含 1,512 张主研究原图及 48 张补测原图。主研究三轮轮换顺序，25 刻连续快段按尾线像素加权，原排程、匀时、随势的缺口为 43.26%、52.93%、45.28%，相邻刻缺口的平均绝对变化为 22.11、7.37、4.72 个百分点。原排程覆盖更多，随势波动更小。旧四刻单列。主研究 936 张非空鱼图均另行计算并逐张核对了缺口和采样点数。
- 另做两轮相反顺序的四点保底补测。改动仅限随势版上下尾线的 minimum 以及作品 ID 和标题。每件作品仍为峰值 42、全程 4,546 条。随势和四点保底的快段尾线缺口分别为 45.32% 和 38.51%，六个出借刻为 27.00% 和 35.03%。主研究与补测分开统计，60 项投影校准中最大的 P90 为 0.7746 像素。该测量包含旧粒子的贡献，无法辨别单颗粒子的身份。
- [逐轮计时](playback-0720.json)保留「燕回」俯视首测的两次收包停顿及一个长帧。第 2 刻最长间隔 261.086 毫秒，与服务端 G1PauseRemark 重叠 243.141 毫秒。第 141 刻的等待主要在客户端排队。第 143 刻关联一个 159.068 毫秒的长帧，仍属其他或混合原因。俯视同机位两件作品各复测两次，最长收包间隔 59.260 毫秒，最长帧 11.160 毫秒。复测未重现，保留告警与默认 JVM 设置。燕回预计在场 467，设定的预测上限 510，实时首测峰值 524。
- 主实录和短片完成后，运行中的调度脚本受到修改而中断。检查进程身份与部署摘要后，从补测开始续跑，原始记录未被覆盖。退出专用客户端和实验室后还原原有选包、数据包和灯光。原主实验室保持不变。独立目录重新导入后，1,571 个派生文件逐字节一致。

在引擎目录使用以下方式复核。运行 Studio 的测试时使用单独的构建目录。

```bash
export MCFX_SWIFT_STUDY="$PWD/dist/studies/swift72"
cargo test --locked --test cadence72 --test art72
cargo test --locked --test wings swift72
CARGO_TARGET_DIR="$PWD/../.research/studio-test" cargo test --locked --manifest-path desktop/Cargo.toml -- writing72 gui_only_from_blank_swift72 cadence_comparison
python3 -m unittest discover -s tests -p test_swift_pixels.py
```

## 0.73　轮廓保真与时空联合采样

- [制作步骤和预算](../examples/EDGE73.md)覆盖「墨境 · 回锋」「墨境 · 一划」「疏而不断」「急转留锋」「借墨还形」，以及「点睛」随势基线、四点保底、衡锋三版。Studio 鼠标键盘回归从空白画布和旧作品分支重做，重新打开并导出。八个独立原版包在 Java 1.21.8 通过 363 项服务端断言。回锋与燕回都为 51 / 11,109。一划保留折返主线，预算为 15 / 2,025。
- [离线对照](../dist/studies/edge73/gallery/index.html)包含 1,692 张逐刻原图。56 轮逐刻与 80 轮实时共 542,572 个粒子包，含 24 轮同机位复测。核对发射序列、请求、驱逐、80 刻尾段与镜头。独立目录重新生成的 1,708 个文件逐字节一致。另用两套客户端各取 10 段，每段取 32 帧，以 20 帧每秒拼成 [原版](../dist/studies/edge73/gallery/edge73.mp4)和[光影](../dist/studies/edge73/gallery/edge73-shader.mp4)各 16 秒的无声近景。二者的逐刻发射摘要与采集镜头相同，粒子寿命和画面历史独立。光影使用 Iris 1.9.6、Sodium 0.7.2、Complementary Reimagined r5.10.1。Iris 记录了方块映射等兼容提示，本次只核对该场景的实际激活与画面。短片不用于测量实时帧率。
- 回锋 4 轮实时在场峰值为 508、516、512、503。独立寿命模型的期望峰值 488、90% 预测区间 460～538、余量 50、下一批积压压力值 584。样本量不足以校准覆盖概率。

### 点睛的取舍

三版每刻峰值 42、全程 4,546。两个对照与 0.72 原始实测包的发射指令逐刻一致。所有版本共用两条尾线，按三种次序轮换。四机位合并后每版快段有 59,460 个可见尾线采样点。投影半径六像素内缺少相应前景即记缺口。慢段采用预先固定的六个时刻，不能代指所有出借时刻。连续缺失率单独按相邻两刻同一可见弧段均缺失的比例统计。

| 模式 | 快段缺口 | 相邻刻波动 | 连续缺失率 | 慢段缺口 |
|---|---:|---:|---:|---:|
| 随势基线 | 45.12% | 4.81 个百分点 | 26.81% | 26.93% |
| 四点保底 | 38.69% | 6.72 个百分点 | 21.37% | 34.27% |
| 衡锋 | 41.77% | 6.03 个百分点 | 22.18% | 29.25% |

衡锋三轮快段缺口分别约 41.9%、41.7%、41.7%。侧面和俯视的缺口最小，正面与近景仍落后于四点保底。近景第 250 刻在三版中都存在严重缺口。对照 40% 快段缺口、6 个百分点相邻波动和 30% 慢段缺口这组目标，衡锋只达到了慢段目标。后续优先检查近景中连续缺失的弧段与可出借笔画，保留三种取舍。

### 播放告警

[完整记录](playback-0730.json)保留首采 3 次超过 100 ms 的收包间隔和 6 个超过 50 ms 的客户端帧，暂停之前的 11 个尝试单列。疏而不断侧面第 133 刻间隔 6,419.804 ms，服务端连续两次写包相隔 49.936 ms，客户端网络回调相隔 6,416.8 ms，随后同一帧处理 128 刻。没有对应的客户端 GC 或服务端停顿证据，尚未确认具体原因。随势基线近景第 227 刻 116.445 ms，衡锋俯视第 200 刻 102.975 ms，后者与 79 ms 客户端 GC 重合。随势基线另一次正面采集还出现 4 个长帧。

各告警机位在整组原包中按正反顺序复测两次。练习侧面 6 轮、点睛近景和俯视 12 轮、点睛正面 6 轮，最大的收包间隔分别为 58.456、59.285、60.262 ms，最长帧分别为 10.944、26.155、15.584 ms。复测未越线，首采告警继续保留。

在引擎目录、完整实测档案和配套工具链下复核。

```sh
export MCFX_EDGE_STUDY="$PWD/dist/studies/edge73"
cargo test --locked --test contour73 --test agent73
cargo test --locked --test wings edge73
CARGO_TARGET_DIR="$PWD/../.research/studio-test" cargo test --locked --manifest-path desktop/Cargo.toml -- edge73 writing73 agent_exchange gui_only_from_blank_pen70
OPENBLAS_NUM_THREADS=1 python3 -B examples/edge73_report.py
OPENBLAS_NUM_THREADS=1 python3 -B tests/test_edge_pixels.py
```

## 0.77 · 风竹的挂点与离枝

- 从「空白造型」按[八件作品的步骤](../examples/REED77.md)重做。另测从空白起笔、拖梢、把根点拖到枝上、Alt 复制、撤销与恢复。双击空白处不得修改选择，双击副本应进入命中的母版。检查[关联页截图](images/reed77.png)中的挂点、梢点、形变键和金色离枝标记。
- 对照风柳原版、柔枝、随枝。A 逐刻比对 0.76 原始实测包的粒子指令。B 只弯柳丝。C 让叶子挂接并继承运动。检查离枝前的几何误差、离枝当刻和下一刻的位置、单槽祖先优先和本版编译器重建的 ZIP。抽稀测试在独立用例中进行，演示沿用原版发射预算。
- 原版四机位拍摄主作与简作各 27 刻、三个练习各 27 刻、风柳三版各 32 刻，每段另留 80 刻尾迹。首轮应有 32 轮逐刻和 32 轮实时，画廊共 924 幅。发现停顿或长帧时以相同包、相同机位换序复测，保留首轮记录。另在同一近景拍摄风竹原版与光影两段影片，各十段 32 帧，按 20 帧每秒合成。两段的发包轨迹须完全相同。
- 单机位的 MCP 复测只用于定位。演示组的四机位数据用于检查新造型，切勿将不同叶尖轨迹当成同笔采样差异。便携包和独立画廊分别校验，保留上一版播放记录。

在引擎目录运行以下回归。档案测试需要本机保留两版实测与原始 ZIP。

```sh
cargo test --locked --test art77 --test flex77
cargo test --locked --manifest-path desktop/Cargo.toml -- reed77 links77
MCFX_REED_STUDY="$PWD/dist/studies/reed77" OPENBLAS_NUM_THREADS=1 python3 -B tests/test_reed77.py -v
python3 ../mc.py engine gallery verify reed77
```

## 0.77.1 · 独立启动和回放

- [播放环境对照](ISOLATION.md)使用已封存的 0.77 作品。空场、本地回放、只收包、完整播放分开计量。每轮先核对两条逐刻参考，再单独记一次预热。正式数据采用四种配置各两次独立启动，保留未完成尝试与宿主资源预警。重启后不能拼接两次启动的样本。
- 用封存的原始摘要验证 `isolation.json` 和 HTML 校验值。分组检查启动顺序、带与回放配对、本地回放没有网络间隔、告警阈值、时间窗和唯一收据。不把同一进程的十轮当作十次独立启动。

## 0.78 · 共享动作与空间风场

- 从「空白造型」按[八件作品的步骤](../examples/SNOW78.md)逐件重做。测试拖动共享梢点、单笔修正、笔刷遮罩、移动风心和命名帧、取消、撤销、重做，以及工程动作导入和另存。重新打开真源，切换「动作」和「关联」，时间轴寻帧不能改变保存状态。
- 风竹原版和同风版分别与 0.77 封存包核对每一刻的粒子指令。提取动作后离枝时刻和所有笔尖位置应保留。过风版只增加空间传播，核对位移时差、事件跟随、挂点连续性和尾段。三版共享峰值、全程发射数与在场预算。练习依次增加空间传播、阈值离枝。
- MCP 从已存作品和 Studio 草稿发起小步改动。读出受影响的笔触、离枝时刻、世界轨迹和预算，再预览、确认、写入或撤销。验证过期版本、损坏的工程动作、未确认写入和错误引用均不修改真源。
- 每件作品使用正面、侧面、近景、俯视四个机位。原版采集 32 轮逐刻、32 轮首测实时和同机位告警复测，每轮含 80 刻尾段。芦雪和一穗各取 27 刻，三个练习各 27 刻，风竹三版各 32 刻，共 924 张。光影另在这组机位上取每件六个共有时刻，32 轮逐刻共 192 张。两种渲染分别核验逐刻发包、驱逐、残留、相机和截图。每次采集的粒子寿命随机，不能将两幅图相减当作纯光影效果。
- 芦雪原版和光影各采集 320 张连续逐刻画面，以 20 帧每秒合成两段影片。播放稳定性只使用实时轮次。报告和离线画廊分别核验两套画面，确认两种模式均能切换到相同机位和时刻。

在引擎目录运行以下回归。隔离报告、风竹和芦雪实机原始档案均需存在。

```sh
cargo test --locked --test art78 --test motion78 --test mcp
cargo test --locked --manifest-path desktop/Cargo.toml -- snow78 motion78
MCFX_ISOLATION_STUDY="$PWD/dist/studies/isolation771" python3 -B tests/test_isolation771.py
MCFX_SNOW_STUDY="$PWD/dist/studies/snow78" MCFX_REED_STUDY="$PWD/dist/studies/reed77" OPENBLAS_NUM_THREADS=1 python3 -B tests/test_snow78.py
python3 ../mc.py engine gallery verify snow78
```

### 本轮结果 · 2026-12-29

- 八件作品从空白画布经 GUI 保存、重开和导出。风竹原版与同风版的 9,138 条命令按刻与 0.77 原件一致。过风版两片金叶的离枝刻由 142、164 变为 135、177。三版每刻最多 45 条。
- 原版逐刻、光影逐刻、原版实时三组各 32 轮，各收 165,672 个粒子包。两部短片另计 20 次逐刻采集。116 次独立收据共 41,920 刻，原始日志按轮对应。将采集档案导入临时目录后，重建的 1,116 张照片和两部短片与交付文件逐字节相同。Chromium 验证 8 个窗口宽度、同步放大和全套定格，Windows Edge 验证两段 H.264 影片解码、同步跳转、变速、重新播放和画面对比。
- [0.78 记录](playback-0780.json)保留 5 次宿主低内存预警。实时组最大间隔 84.629 毫秒，最长帧 21.887 毫秒。6 件作品至少在一组超过在场预算。「芦雪」最高 501，预算 488。完整分组数据与离线调整试算见[芦雪手册](../examples/SNOW78.md)。
- [0.77.1 隔离对照](ISOLATION.md)的 80 轮正式试验中，16 轮正常播放未超阈值，其他阶段保留 3 次收包间隔告警。旧版本的异常和本次未完成尝试仍然单列，不能据此判断停顿已经消失。

- 用 `MCFX_SNOW_STUDY` 指向本次实机目录后，`test_lifetime_forecast_and_fixed_sample_size_experiment` 直接读取 8 个包导出的粒径，核对预测区间、风险刻和固定点位试算。Windows 便携版安装独立画廊后，`desktop/tests/windows-smoke.ps1` 会复核两组定格摘要、影片、数据包、对应实测包数与修订号。便携包中的 2,186 个文件和画廊中的 1,132 个文件在应用退出后再次复核通过。

## 0.78.1 · 原版运行时和多人投递

1. 从 [0.78](playback-0780.json) 的归档取原始数据包。使用相同工程、相同世界原点，检查全部八份作品的粒子指令序列。按刻校验空帧、顺序、位置、材质和参数。相邻相同帧可以共用时间段，空帧不能被吞掉。
2. 按[多人基线](VANILLA.md)启动一次性 Java 1.21.8 世界，四个协议连接站在 12、20、24、25 格。同一原点同步播放「芦雪」或「一穗」的 1、4、8、16 个实例。分别运行旧导出、分段调度、分段调度加逐人分档，预热后正序和逆序各一次。检查每位观众的包顺序、摘要、数量、边界和超距回收。
3. 独立运行图形客户端，单一正面机位每个组合一轮逐刻、两轮实时。实时采集启用 `--delivery`。分别记录服务器整刻和发射耗时、粒子协议字节、客户端生成耗时、画面长帧和在场数。只有本地归档的原始真源与站位吻合时，MCP 才附实测证据。

[0.78.1 记录](playback-0781.json)保留了四个协议连接的 48 轮、15,360 刻和 377,958,856 字节，以及图形端另测的 18 轮。八件作品普通导出逐刻一致。四人测试的 9 条异常时刻合并为 7 段，图形端有 2 次在场超限和 5 条宿主机预警。四人连接没有同时开启四个渲染窗口。

### 分段查找兼容性

在引擎目录完整重建 `dist` 后，运行 `python3 -B tests/dispatch_history.py`。本机用 Observer 的[调度读取器](../observer-adapter/dispatch_table.py)重新读取 0.35 至 0.78 共 44 个版本、259 份不同真源的 348 份原版烘焙包。逐刻对照共 82,420 刻，其中 69,517 刻发射。所有原点偏移、帧调用、空刻和其余函数一致。「点睛」专项的第四份对照 `swift_d` 从归档真源在临时目录重建。各组复用的同一作品会分别计入包数。

[Rust 档案检查](../tests/support/dispatch_archive.rs)另行展开实际命令，检查每条分支的摘要、时钟、范围、调用次数和逐刻代价。再将还原的线性函数与原包逐字节对照，包括时钟推进、循环与结束清理。[反向测试](../tests/audience781.rs)覆盖范围重叠、缺失端点、改动计分项、错误摘要和错误代价。历史包与告警留档均保留。

## 0.79 · 粒子外观精修与采样锁定

- 在 Studio 从「空白造型」按[霜菊手册](../examples/FROST79.md)逐件重做八件作品。验证命名、保存、重开、独立导出、笔刷涂抹与擦除、Esc 取消、一次撤销、外观关键帧拖动、沿线高光和五个机位的读数。锁定后核对每刻的来源、位置、发射顺序与时钟。调整粗细后按实际尺寸复算寿命与上界。
- 「芦雪」A 对照 0.78 归档指令。B 与 C 采用相同粗细，核对重采与锁点的不同结果。每刻同时按顺序和坐标多重集核对，避免把一次插点算作后续所有点移位。三版都须保持 45 条峰值、9,138 条全程和 488 在场目标，原作的超限预警保留。
- 使用 MCP 对原稿自动试五档尺寸，另对「霜菊」的第八瓣分别试局部飞白、逆向凝霜、末段收墨。验证超限提示、预览、作者确认、版本冲突和逐字节撤销。编辑后不能继续套用 0.78.1 原稿的实测数据。
- 原版、Complementary 光影都从正面、侧面、近景、俯视检查八件作品。原版逐刻检查 924 张，光影在相同机位选 192 张共同刻。每个机位另做原版实时播放，出现停顿或长帧时在相同机位复测，全程保留首次告警。每次轮播多测 80 刻尾段。短片使用「霜菊」近景，分别用 320 张逐刻图合成 20 fps 的原版和光影视频。随机寿命会影响画面，短片不作为帧时间证据。

在引擎目录复核已保存的采集结果。原始观察包与图形测试需要本机的完整归档。Cargo 目标目录按工作区设置。

```sh
cargo test --locked --test audience781 --test refine79 --test art79 --test mcp
cargo test --locked --manifest-path desktop/Cargo.toml -- frost79 --test-threads=1
python3 -B -m unittest discover -s tests -p 'test_dispatch_table.py'
MCFX_VANILLA_STUDY="$PWD/dist/studies/vanilla781" python3 -B tests/test_vanilla781.py
MCFX_FROST_STUDY="$PWD/dist/studies/frost79" OPENBLAS_NUM_THREADS=1 python3 -B tests/test_frost79.py
python3 ../mc.py engine gallery verify frost79
```

### 实测结果与异常保留

[本轮记录](playback-0790.json)收录 56 轮原版实时、32 轮原版逐刻、32 轮光影逐刻，合计 716,328 个粒子包。两部影片另用 20 轮近景录制。算上影片，140 份服务端记录共 51,520 刻、899,088 个粒子包，每份都有对应的客户端记录。没有孤立轮次。逐刻核对发射序列、请求量、相机、尾段和驱逐，八件作品均通过。观众使用普通原版数据包，Observer 仅在专用采集端运行。

- 从归档重建后，924 张原版图、192 张光影图和两部视频与交付文件逐字节一致。Chromium 检查 8 种窗口宽度、6 图同步放大、56 轮记录的过滤和全部 8 个告警跳转。Windows Edge 检查 4 种宽度、H.264 解码、重播、变速、同步定位与分隔线拖动。
- 这次「霜菊」「一瓣」四机位实测在场峰值分别为 457 和 103，预算分别为 488 和 114。三个练习最高 41、36、37，预算均为 54。「芦雪」A、B、C 计入复测的最高在场量为 495、471、474。原作 A 的俯视逐刻为 491，追加实时正面和俯视分别有一次 495 和 492。以上三次均超过 488，未改原作。详见[各批次对照](../examples/FROST79.md)。
- B 改动 241 刻，按同刻坐标和重复次数匹配后，4,710 个点无法配对。C 的 9,138 个点保留原顺序、时间、位置与颜色，其中 9,136 个尺寸发生变化。五个机位的平均缺口估计由 B 的 39.03% 降到 C 的 38.24%，最长断口由 307.18 降到 287.75 像素。原作平均缺口为 36.12%。缩细后线条覆盖仍有损失，锁点可以减少额外的重排。
- MCP 为「芦雪」试算五档颗粒倍率。0.95 倍的在场上界为 486，1.05 和 1.12 倍均因上界超限被拦下。「瓣尖飞白」「逆向凝霜」「末段收墨」三个局部候选的上界分别为 482、479、481。这些候选是编译试算，实机使用表中八份定稿。

| 原版实时 | 轮次 | 收包超 100 ms | 帧长超 50 ms | 最大收包间隔 | 最长帧 | 服务端最长整刻 |
|---|---:|---:|---:|---:|---:|---:|
| 四机位首测 | 32 | 2 | 0 | 228.519 ms | 44.576 ms | 181.346 ms |
| 芦雪三版正面和俯视复测 | 12 | 1 | 5 | 101.358 ms | 69.582 ms | 44.287 ms |
| 同机位追加复测 | 12 | 0 | 0 | 85.176 ms | 32.851 ms | 30.247 ms |

三版芦雪从第 4 刻发射到第 282 刻。实时客户端按最近收到的服务端标记给采样打标签，同一刻可出现多次，收包扎堆也可能跳过某刻。`alertContext` 保存告警前后实际采样刻、在场量和排队量。`livePeaks` 保留每轮的在场峰值和原始记录摘要，时间阈值正常的轮次也会查预算。

1. 锁点版正面首测第 1 刻间隔 119.563 ms，与服务端 G1 的 71.328 ms Remark 暂停重合。重采版俯视复测第 2 刻间隔 101.358 ms。两次都在首颗粒子发出前。
2. 原作俯视首测第 313 刻间隔 228.519 ms，写包间隔 50.058 ms，网络回调间隔 229.674 ms。该服务端整刻耗时 181.346 ms，主线程 CPU 时间 181.328 ms，主要耗时在标记之后。没有该刻的直接在场采样。最近的第 312 和 317 刻均无在场和排队粒子。仍需进一步定位主线程耗时。
3. 原作俯视复测第 310、315、317、318 刻四个长帧均在粒子消散后，窗口交换区间占 47.019–66.485 ms。锁点版正面复测第 88 刻是唯一落在发射过程中的长帧。时长 52.915 ms，当刻有 299 颗在场，建粒 0.030 ms，粒子更新 0.492 ms。宿主和客户端心跳均有延迟，未记录客户端 GC。还不能确认根因。
4. 采集启用了 `MCFX_AVOID_SAVE=1`，启动前遇到即将到来的自动存档会等待。所有五次环境读数均有低内存提示，首轮还有宿主 CPU 提示，关场时另有电源提示。光影使用 Iris 1.9.6、Sodium 0.7.2 和 Complementary Reimagined r5.10.1。保留了 `inSulfurCaves`、`inIceCaves`、`endFlashFactor0` 和 `stone_slab.variant` 兼容提示。光影用于画面对照，未用来推断原版帧率。

采集结束时专用客户端和预览服均已退出，原来的数据包、灯光、选择项及主场地快照核验通过。追加复测没有再出现时间超限，仍保留所有首测与复测异常。

### 编辑器与交付检查

- 682 项引擎测试通过，其中 `wings` 的 49 项启用了所需的历代艺术档案。发布构建下另跑 18 项多人投递、采样锁定、作品与 MCP 检查。两个 Rust 目标均通过格式检查和严格 Clippy。
- Studio 386 项通过。需要渲染适配器的截图测试单独对首页、霜菊、一瓣和芦雪 C 各跑一次。缩小时间轴后仍保留只亮一刻的关键帧，横向缩放保持纵向刻度。第 181 刻的[编辑界面](images/frost79.png)显示每刻 45 点、合看三刻 135 点。
- 146 项工具与档案测试、214 项 Observer 测试通过，包含 Windows PowerShell 的真实画廊安装测试。289 个独立作品和共享工程的 316 份粒子真源通过 Schema。共享工程做了 13 轮切换与检查，430 份素材均未改动。仅构建霜菊生成 378 个函数，构建全部示例为 93,250 个。
- Windows 版的 MCP 用临时工程执行了手册里的完整试笔。五档自动候选、三种第八瓣局部候选、未预览拒绝、未确认拒绝、修订不一致拒绝、写入与逐字节撤销均通过。给芦雪临时加入 24 格实测预算，25 格观众从默认候选的 3,471 包变为 0，24 格仍是 3,471 包。移除这份预算后，原报告恢复。Windows PowerShell 5.1 单独验证了中文 JSON 的读取和还原控制台原来的 936 代码页。
- 旧战斗档案另按对应发布版本检查。0.21 至 0.34 的附加测试中，13 项在 0.78 与 0.79 上同样要求旧版探测次数或原始包摘要。0.21 至 0.31 的 11 个原提交复核通过。0.32 至 0.34 缺少独立 Git 快照，转而逐文件比较 0.78 和 0.79 对同一批 57 包的输出，仅清单编译器版本不同。保留历史实测与严格的同包检查。

### 原版服务端与桌面验收

8 件作品分别在独立的 Java 1.21.8 世界中运行，共通过 462 项断言。两件主作和三个对照各 60 项，三个练习各 54 项。每轮将 CLI、构建脚本、粒子真源及数据包的摘要与验收对象核对。八个服务端均完成存档并退出。共享工程解压副本通过 61/61 项校验，工作区通过 20/20 项，均包含校验器的 19 项反向测试。

在 Windows 上从桌面的 0.79.0 便携目录启动，检查了 246 次加载、197 份粒子预算，并逐文件比对 187 个连续发射、动力学与接触作品包。显示缩放 175% 时，可用工作区为 2560 × 1516，窗口上下各留 34 和 35 像素。按 F8 能进入历史并返回编辑器，退出正常。最终安装目录有 2,320 个 Studio 文件和 1,132 个画廊文件，逐一核对后均与交付包一致。

## 0.79.1 · 外观评价与播放异常诊断

对同一片「霜菊」花瓣分别做两套明暗方案，固定颗粒尺寸和全部 9,138 个点。五机位平均几何缺口率相同。暗场推荐亮色，在浅色背景上推荐暗色。交换输入顺序不改变结果。等分候选并列展示。计算只使用参考背景和投影，详见[评价方法](ANOMALY.md)。

[0.79 实时旧档复核](playback-0791.json)保留 56 轮的原始收据摘要和 8 项告警。分段、尾窗或 CPU 没有记录时保留缺测。启用分段探针后，另用四个协议连接复跑六组「芦雪」「一穗」，两实例同步，共 192 刻逐刻实收一致。记录了启动时落后 7,597 ms 的警告。编译也在运行，这轮只验证分段是否齐全。

## 0.80 · 共享外观与色彩编排

### 从空白画到导出

[八件作品的制作步骤、实测峰值与 ZIP 差额](../examples/AUTUMN80.md) · [Studio 界面](images/autumn80.png) · [调色手册](COLOR.md)

用 Studio 的鼠标键盘测试从空白重建「染秋」「初红」「一色多笔」「点染一叶」「逐枝入秋」和三版「霜菊」。独立保存再打开，检查作品字节与数据包。核对共享外观提取、独立副本、项目库更新冲突、三层调色时间轴与曲线编辑。三维视口拖动、反向色标、取消、撤销及 F6 的灰度、背景、调色前后切换另行检查。

- 「染秋」9 笔，用 3 组共享外观和沿枝传播完成一枝三叶。「初红」4 笔，保留叶尖、叶脉与左右边缘的错时变化。峰值和全程发射分别为 45 / 9,138 和 12 / 2,022。三个练习均为 12 / 948。
- 三版「霜菊」都保留每刻最多 45、累计 9,138、在场预算 488。原版与共享版的发射命令逐字相同。循光版从第 120 刻开始有 3,830 条命令改变 RGB，其余字段和顺序都相同。重放用本次数据包，0.79 原包与告警独立保留。
- 单独导出「染秋」生成 370 个函数，构建完整示例工程生成 95,582 个函数。14 轮工程检查前后 439 份素材摘要一致。已对照 0.79 留存的 509 个数据包，排除清单编译器版本后 180,566 个文件一致，含 177,956 个函数。

### 逐刻与实时采集

Java 1.21.8，工作室灯光，粒子设置为全部，正、侧、近、俯四个机位。原版逐刻 32 轮，光影逐刻 32 轮。后者使用 Iris 1.9.6、Sodium 0.7.2 和 Complementary Reimagined r5.10.1，保留 6 条变量解析警告及方块映射等日志。原版画廊共 924 张，光影 192 张，其中同刻配成 192 对，187 对双方可辨像素均不少于 32 个。两段 1280 × 720 无声短片各用 10 轮分段逐刻录制，按每秒 20 帧合成，各 16 秒。

原版实时 32 轮，另对「初红」侧面换序复测 4 轮。共 13,440 刻、187,992 条粒子指令，逐刻一致。各作品均在原有在场预算内。实时整刻最高 2.109 ms，数据包函数阶段最高 0.959 ms。逐刻、实时与分段短片合计 120 轮、43,520 刻。另列自动调色复测，避免重复计算。

[首测和复测时间窗](playback-0800.json)保留同一轮中的一次收包间隔超限与两个长帧。第 313 刻处理间隔 181.255 ms，缺少该刻的客户端粒子计数。第 315 刻长帧 140.755 ms，窗口交换与第 313 刻排队至少重叠 136.241 ms。第 317 刻另有长帧 69.338 ms。四轮复测最长间隔 58.526 ms、最长帧 11.107 ms。收包处理与窗口交换的时间关联值得追查，暂不归因到某个驱动或网络。宿主低内存、CPU 计数器分歧均保留。两套专用客户端与预览服已退出，原包、选择项、照明和主场地快照一致。

### MCP 试色与独立复拍

先用暗场、浅色和林地测试不同笔触、共享外观、全作与局部方案，核对生效范围和预算。推荐仍是离线估计。`view_review` 按机位报告弱对比、亮点重叠、相邻帧变化和有效覆盖。只在同一份已保存的源文件、同一作用范围、同一组调色参数及导出数量下引用已拍摄的候选。MCP 试算与预览均不改原稿，明确同意保存后才能应用。空白工程草稿仍通过 Studio 的补丁预览和撤销流程。

[实机复测和具体步骤](../examples/AUTUMN80.md#枝干提亮实机复测) · [复测清单](grading-0800.json) · [独立对照页](../dist/studies/autumn80/gallery/grade/index.html)

「染秋」共享枝干的提亮候选只改 2,140 处 RGB。每个机位各放原稿、候选、原稿，原版和光影各 12 轮。24 轮的 9,600 刻均有独立收据，逐刻收包、原始机位、八段计时和包摘要相符。两套渲染各有 19 组画面的取样面积达到 32 像素。候选的区域平均色差在原版 14 组、光影 16 组提高。超过两次原稿差值的提升分别有 10 组和 13 组，下降分别有 3 组和 0 组。用这次重复间的差值标出值得复看的时间点，样本量不足以估计显著性。原版采集前宿主可用内存 2,966 MiB，保留低内存警告。本次复拍采用逐刻模式，不能用于推断实时帧率。

### 离线复核

从引擎目录运行。需要对应的 `dist/studies` 原始收据、NumPy 和 Pillow。便携画廊带有可独立打开的画面与统计，复算时另需含逐刻记录的开发档案。

```bash
cargo test --manifest-path desktop/Cargo.toml --locked gui_only_from_blank_autumn80
cargo test --locked --test art80 --test color80 --test mcp
MCFX_AUTUMN_STUDY="$PWD/dist/studies/autumn80" \
  python3 -B -m unittest discover -s tests -p test_autumn80.py
python3 -B examples/autumn80_grade.py
(cd dist/studies/autumn80/server-clock && sha256sum --quiet -c SHA256SUMS)
(cd dist/studies/autumn80/grade/server-clock && sha256sum --quiet -c SHA256SUMS)
python3 -B ../mc.py engine gallery verify autumn80
```

`test_autumn80.py` 对照两类渲染、原始收据、可见像素、ABC 变量和播放异常记录。检查随附画廊时使用本地 Chromium 读取 924 张原版图、192 张同刻光影及 144 张试色定格，切换两次原稿和 8 种窗口宽度。Windows Edge 另测两段短片的解码、进度、倍速、重播和分割对照。

### 编译、原版服务端与回归结果

- 引擎测试 696 项通过，含启用历代档案的 `wings` 49 项。发布构建下补测 30 项，覆盖两代作品、采样锁定、色彩、逐人投递与 MCP。Studio 通过 395 项。需渲染适配器的截图用例在首页、染秋、初红、霜菊 C 和一色多笔五个场景单独运行。两个 Rust 工程的格式与严格 Clippy 检查通过。
- 工具、发行与采集归档共 161 项通过，含从常规套件中分开运行的 PowerShell 安装测试。Observer 226 项通过。297 个独立作品、星图工坊内 324 份真源和各类库格式通过 Schema。
- Linux 与 Windows 发布版分别重建并检查 8 件作品及「染秋」枝干提亮候选。每套 9 个包、2,725 个文件，与 Observer 使用的版本逐字节相同。ZIP 由相同的工作区打包步骤生成。
- 另用 8 个独立的 Java 1.21.8 原版世界加载并执行作品，合计 496 项断言。两件枫叶和三版霜菊各 64 项，一色多笔与点染一叶各 59 项，逐枝入秋 58 项。核对 CLI、验收脚本、真源、数据包摘要与每个世界的正常保存退出日志。
- 共享工程解压副本 61/61，工作区 20/20，两者均包含 19 项校验器反向测试。两个时钟目录独立核对 SHA-256，原 0.79 的 8 个留存数据包和历史告警记录未改写。
- 另用只读 MCP 跑七次共享调色。原稿六个候选中只有实拍项附带 `observer_reference`。仅增加源文件末尾换行、更换背景、更换倾向、加入预算文件、以内联文档提交，五次均不附旧测。还原相同条件后再次匹配唯一实拍项。

### Windows 桌面验收

从桌面独立的 `MCFX-Studio-0.80.0-windows-x64` 运行。用 Windows PowerShell 按校验值安装「染秋」画廊，检查 254 次加载、205 份粒子预算和 195 个数据包的全部构建文件。覆盖工程级示例、多人投递与定向复测。Windows 版 MCP 对共享外观的提亮结果与实际拍摄的候选文档一致。全作试色改变 9,138 个 RGB，本笔、共享和全作都在临时副本验证了预览、确认和撤销。共享与全作另测了拒绝过时修订。随附工程与库文件保留原样。

DPI 为 168，桌面工作区 2560 × 1516，窗口四边分别留出左 191、上 34、右 192、下 35 像素。按 F8 打开历史记录，首次关闭返回编辑器，再次关闭后进程正常退出。退出后校对程序目录中的 2,348 个发行文件和另行安装的 1,277 个画廊文件。Edge 在桌面目录再次解码两段短片，通过试色页导航、144 张图片、拖动分割线和返回画廊检查。

## 0.80.1 · 客户端呈现与帧同步

[诊断方法与采集命令](PACING.md) · [每轮记录](playback-0801.json) · [前次告警](playback-0800.json)

复查「初红」侧面第 313 刻。使用封存包、空场与「染秋」对照，保持机位和 80 刻尾窗相同。原版和 Complementary 各测窗口上限 120、上限 60、开启垂直同步三种配置。每种配置两次独立启动，每次预热后播放三种负载，第二次反序。Studio 的「预算 → Observer → 客户端帧同步对照」可查看各轮及被排除的尝试。

正式 36 轮记录 70,855 帧，实收 133,920 包。最大帧间隔 21.895 ms，最大标记处理间隔 68.456 ms。「初红」第 313 刻 12 次处理间隔 49.990–52.288 ms。0.80 的 181.255 ms 告警仍保留。旧场次的排队与交换存在重叠，这轮没有复现长停顿，未能定位到唯一原因。宿主低可用内存、光影 uniform 警告、光影单次轮询和两次不完整采集均留档。不要把交换函数耗时解释为显示器的实际呈现延迟。

## 0.81 · 动态光色与视觉层次

[光色操作](LIGHT.md) · [八件作品的步骤与预算](../examples/LAMP81.md) · [播放记录](playback-0810.json) · [调色复测](grading-0810.json)

### 空白创作和采样锁定

`gui_only_from_blank_lamp81` 从新建和命名开始，通过 Studio 的鼠标和键盘事件完成《枫灯》《一盏》、灯下、冷暖、移目和《染秋》三版。对比保存的副本和独立导出时自动保存的版本，再与留档逐字节核对。重开八件作品拖动时间轴、切换工具，另测拖动光区、Esc 取消、撤销和重做。独立渲染可在同一刻关闭光色层，切换纸白、灰度和弱对比提示，结束对照后原稿保持不变。

《枫灯》沿用《染秋》的 45 条每刻、9,138 条全程。《一盏》沿用《初红》的 12 条每刻、2,022 条全程。三个练习各 12 / 948。《染秋》A 保持原色，B 与 0.80 的提亮候选一致，C 把颜色限定到移动光区。A、B、C 的 9,138 个输出位置、刻、粒径和发射方式相同，B 从第 75 刻改变 2,140 处 RGB，C 从第 54 刻改变 1,327 处。四个完整版的预计在场 90% 上界均不超过 488。实机随机消失单独统计。

### 实机画面与播放

Minecraft Java 1.21.8，独立预览服，默认 G1。原版与 Iris 1.9.6、Sodium 0.7.2、Complementary Reimagined r5.10.1 各录一段《枫灯》近景。1280 × 720、20 fps、320 帧、16 秒，十段逐刻录制，第一个到最后一个发射计数逐刻一致。八件作品各取正面、侧面、近景、俯视。共 924 张原版和 192 张光影定格。光影只用于画面对照。

| 作品 | 原版逐刻峰值 | 光影逐刻峰值 | 原版实时峰值 | 预算 |
|---|---:|---:|---:|---:|
| 枫灯 | 457 | 449 | 453 | 488 |
| 一盏 | 100 | 100 | 103 | 114 |
| 灯下 | 43 | 43 | 45 | 54 |
| 冷暖 | 43 | 44 | 44 | 54 |
| 移目 | 41 | 43 | 43 | 54 |
| 染秋 A | 461 | 465 | 457 | 488 |
| 染秋 B | 465 | 456 | 457 | 488 |
| 染秋 C | 463 | 453 | 455 | 488 |

原版实时 32 轮首测、6 轮复测，14,240 刻实收 220,500 个粒子包，覆盖 84,026 个客户端帧。最长客户端帧 27.063 ms。首测《染秋 · 原色》正面第 239 刻标记处理间隔 103.123 ms，服务端入队间隔 50.067 ms、写出间隔 110.286 ms。与 G1CollectForAllocation 安全点重叠 56.806 ms，其中 GC 事件的重叠为 56.513 ms，两项不能相加。该刻服务端世界更新用时 61.032 ms，线程 CPU 只有 0.538 ms，45 条粒子命令累计 0.066 ms。客户端同期最长帧 10.480 ms。相同机位三版各两次复测，最长处理间隔 63.856 ms，最长帧 22.879 ms。原记录保留。宿主可用内存偏低，实时阶段前为 878 MiB，环境读数和光影兼容告警随档案保存。

### MCP 局部试色与原稿复拍

实测使用 `qiu81_c` 独立副本的 `pool` 光区。先比较六个候选，兼顾明暗选择保留原稿。原版优先、黛色背景、32 刻窗口、0.01 容差选出 `contrast-bold`。只改这层明度，9,138 条输出中有 1,328 条相对《随枝映光》发生改色，首处为第 54 刻。这个数量与三版中 C 相对 A 的 1,327 处使用不同的基准。自动提出俯视 169 / 171 / 173 刻。实拍扩充到正面、侧面、近景、俯视，第 95、134、167、171、195、232 刻。两种渲染各自确认计划，使用原稿、候选、原稿，24 轮共 9,600 刻，144 张图。复核相同机位、原始定格、数据包和计时摘要，不将复拍纳入实时帧率。

| 渲染 | 有效组 | 原稿平均色差 | 候选平均色差 | 色差提高 | 提高超过两次原稿差值 | 降低超过差值 | 可辨占比降低超过差值 |
|---|---:|---:|---:|---:|---:|---:|---:|
| 原版 | 23 | 0.03463 | 0.03765 | 14 | 12 | 3 | 6 |
| 光影 | 23 | 0.04699 | 0.04968 | 18 | 9 | 2 | 3 |

每种渲染都因侧面第 232 刻只有 21 个目标像素而略去这一组。正面第 134 刻在两种渲染下的色差与可辨占比都退步。原版另有俯视第 95、195 刻，光影另有俯视第 167 刻的色差下降超过两次原稿的差距。均保留在[实机试色页](../dist/studies/lamp81/gallery/grade/index.html)中，打开即定位正面第 134 刻。复拍只能给出局部证据，无法估计统计显著性。选择保留原稿，测试前后源工程字节一致。

### 离线复核

以下命令在引擎目录运行。画面复算需要开发工作区的 `dist/studies/lamp81`、`dist/studies/autumn80`、配套 Observer 解析器、NumPy 和 Pillow。两份 `server-clock` 各自封存，二者的 JVM 和时钟相互独立。

```bash
cargo test --manifest-path desktop/Cargo.toml --locked lamp81
cargo test --locked --test art81 --test light81 --test mcp
MCFX_LAMP_STUDY="$PWD/dist/studies/lamp81" python3 -B -m unittest discover -s tests -p test_lamp81.py
MCFX_AUTUMN_STUDY="$PWD/dist/studies/autumn80" MCFX_LAMP_STUDY="$PWD/dist/studies/lamp81" \
  MCFX_TEST_CLI="$PWD/../.research/particle-target/release/mcfx" python3 -B tests/mcp_grade.py
python3 -B examples/lamp81_grade.py
(cd dist/studies/lamp81/server-clock && sha256sum --quiet -c SHA256SUMS)
(cd dist/studies/lamp81/grade/server-clock && sha256sum --quiet -c SHA256SUMS)
```

### 编译、工程和实测档案复读

- 用新版重建 304 个上版已交付的独立数据包，仅忽略清单的编译器版本。107,482 个文件内容一致，包含 106,266 个函数。保留 0.80 的 8 个原始包，核对 30 份既有记录、0.80.1 帧同步报告、0.81 播放与调色记录的摘要。
- 新版 Schema 校验 305 份独立图案真源、共享工程中的 332 份图案，以及行为、动作、骨架、关节映射、挂点、画笔、风场动作和共享外观。文档中的光区片段同时通过 Schema 和引擎编译。
- 在共享工程副本依次只构建八件新作品、五件前作，再全量构建，最后回到《枫灯》。每次校验生成物与全部 447 个内容文件。默认《枫灯》374 个函数，1,171,166 字节。全量 97,791 个函数，645,228,867 字节。
- 新开只读 MCP 连接，复算原版和光影两份真实任务，48 组逐项与原记录一致。在临时工程中只改文件尾换行和只替换预算都会令结论过期，移除作品会返回来源不可用。三次均能保留 24 组原版局部读数。恢复工程后重新匹配，改动复测计划文件则拒绝读取。
- 浏览器离线检查双片同步播放、定位、倍速、分界线及原始定格。试色页在八个窗口宽度检查原稿与复拍的切换、同步放大与风险时刻定位。帧同步报告在三个宽度下检查筛选与展开。

### 0.81 的跨平台检查

- 引擎 708 项通过。另以发布配置跑 39 项。Studio 常规 404 项通过，单独启用的离屏窗口测试通过。八项光色专项包含从空白制作、保存重开、三轨调时、重叠手柄、取消拖动、撤销和 F6 对照。引擎与桌面端通过格式检查和严格 Clippy。
- 工具及发行 178 项、Observer 234 项、MCP 调色 5 项和定向复测 22 项通过。Windows 与 Linux 各重建八件作品和一件实拍调色候选，各自 9 个 ZIP、2,602 个文件与录制时的版本逐字节相同。
- Windows 安装版用独立工程试调光区，检查预算、过期预览、审批、撤销和两份实拍计划。撤销后工程还原至原始字节，安装目录内的示例未改动。
- Windows 安装版加载 262 份示例，校验 213 份预算和 203 个包内的全部文件。画廊读到 924 张原版定格、192 张光影定格、144 张试色定格及两部影片。DPI 168 下窗口四边都在工作区内，底边保留 35 像素。F8 打开历史页，关闭历史页返回编辑器，再关闭主窗口，进程正常退出。安装位置的 2,388 个 Studio 文件与 1,277 个画廊文件校验通过。Edge 在该位置复测双片同步、四个窗口宽度和试色页的 144 张原图。
- Minecraft Java 1.21.8 以独立世界加载八件作品，合计 511 项服务端断言通过。星图工坊解压副本通过 61 项检查。工作区验证 20 项通过，含 19 个校验器反向用例。

### 早期战斗档案的版本限制

这是 0.81 常规验收之外的附加检查。把 0.21 至 0.34 的实测目录交给当前编译器，13 组被拒。用上版 `f06766c` 重跑，拒绝项与原因完全一致。两组是旧版轨迹探针数量的区别，其余 11 组是数据包摘要检查。保留这些检查，跨版本复核分开记账。

- 0.23 的档案可直接复核。0.21、0.22、0.24 至 0.31 用录制时的 Git 版本通过。0.32 和 0.33 各用留存的同版 CLI 核对 19 个案例、38 轮、6,080 刻，差异为零。
- 0.34《穿隙》没有留存同版编译器，无法验证同版重编的数据包摘要。单独读取 12 个原始压缩档案，核对 21 个案例、52 轮、8,320 刻的逐刻收包数、请求量、判定和事件。两项旧对照使用各自留存的程序。其余案例与当前引擎核对。15 组基准摘要与当年视觉检查记录一致，每组 10 种视觉变体的判定摘要均与基准相同。这个结果只说明上述数据相符。

## 0.81.1 · 保护区与局部复测

0.81 的[原始实测](grading-0810.json)留在原处。恢复此前暂停的采集，核对首批 3 轮与续拍 9 轮后，另取完整的两套连续复测记录用于对比。通过 MCP 从相同源文件生成新候选，用原版和光影各拍四个机位。每个机位依次拍原稿、候选、重拍原稿。共 24 轮、9,600 刻、144 张定格，逐图复核摘要。

沿用 95、134、167、171、195、232 刻的原始取样集合，校正其中五刻。四机位十刻的自动选时另外评估，避免将自动挑选的新时刻与旧稿混为同一次对照。每处用有效像素核对原稿重拍波动。再将画面切成边长 24 像素的格子看局部。两次原稿之间的变化量是参考值，不能用作统计显著性或实时播放证据。

每种渲染条件各有 23 处满足至少 32 像素的门槛。[新一轮](grading-0811.json)中超过参考波动的下降项由原版 9、光影 5 增至原版 16、光影 7。两项指标分别计数，同一处可有两项。MCP 复读原始回执后按默认规则停止，未写回。见[复测方法](INSPECTION.md)和[画册](../dist/studies/inspect811/gallery/index.html)。

## 0.82 · 统一光色与跨图层联动

[从空白开始的步骤](../examples/FERRY82.md)包含《渡萤》《一萤》、借光、余温、点水和《枫灯》原作、同染、映夜。Studio 使用输入事件操作，保存副本、独立导出、重开和样例对比。发射器、原始位置与指令精度分别检查。

| 作品 | 单刻指令上限 | 全程指令 | 预计在场峰值 | 预测上界 | 沿用在场预算 |
|---|---:|---:|---:|---:|---:|
| 渡萤 | 45 | 9,138 | 414 | 459 | 488 |
| 一萤 | 12 | 2,022 | 90 | 113 | 114 |
| 借光、余温 | 12 | 948 | 34 | 48 | 54 |
| 点水 | 12 | 948 | 34 | 49 | 54 |
| 枫灯三版各 | 45 | 9,138 | 421 | 467 | 488 |

1.21.8 独立数据包压缩后，《渡萤》400,914 字节，《一萤》178,759 字节。借光、余温、点水依次为 67,189、67,059、88,577 字节。《枫灯》原作、同染、映夜依次为 415,337、414,532、415,698 字节。

《枫灯》原作与上一版逐条相同，同染和映夜保持 9,138 个发射点和全部颗粒大小。映夜有 4,665 个输出改变了颜色。《渡萤》用形状和光区编排点水时机，水圈不依赖运行时碰撞。实际客户端留存数量与上表中的寿命预测分开记录。

### 实机条件与对照

专用 Java 1.21.8 预览服，默认 G1，正面、侧面、近景、俯视。原版条件不启用 Iris、Sodium 或光影，光影条件采用 Iris 1.9.6、Sodium 0.7.2、Complementary Reimagined r5.10.1。每件作品四个机位，原版与光影各 32 轮逐刻观察。逐图复核 924 张原版与 192 张光影定格。两段近景均为 H.264，1280 × 720、20 fps、320 帧、16 秒。短片由逐刻采集制成，实时统计独立测量。画面见[双版实录](../dist/studies/ferry82/gallery/index.html)。

| 作品 | 原版逐刻峰值 | 光影逐刻峰值 | 原版首轮实时峰值 |
|---|---:|---:|---:|
| 渡萤 | 426 | 435 | 433 |
| 一萤 | 101 | 101 | 99 |
| 借光 | 39 | 41 | 40 |
| 余温 | 42 | 40 | 40 |
| 点水 | 42 | 41 | 41 |
| 枫灯 · 原作 | 448 | 445 | 451 |
| 枫灯 · 同染 | 446 | 447 | 446 |
| 枫灯 · 映夜 | 454 | 446 | 456 |

近景第 126 刻，萤火和灯芯的亮点短暂重叠，光影下最亮处尤其难分。第 210 刻能看到右下方的水圈与萤火。原版暗枝偏淡，光影下水圈更亮。光影管线确认启用，同时保留 6 条解析警告。

《枫灯》同染从第 71 刻起改色 5,398 处，映夜从第 72 刻起改色 4,665 处。只在两份改稿都变色的共同投影上比较。四机位六刻中有 20 处达到 32 像素门槛。下表对有效机位与时刻等权平均，候选间没有重拍波动校正，数值只描述本次照片。

| 条件与指标 | 原作 | 同染 | 映夜 |
|---|---:|---:|---:|
| 原版局部对比度 | 0.032881 | 0.036223 | 0.034173 |
| 原版可辨像素占比 | 8.04% | 8.21% | 8.09% |
| 光影局部对比度 | 0.041222 | 0.045037 | 0.043173 |
| 光影可辨像素占比 | 10.48% | 10.76% | 10.78% |

在原版 12/20 处、光影 15/20 处，映夜的对比度高于原作。在两种条件下，映夜都只有 5/20 处超过同染。保留三版，便于比较整枝提亮和局部明暗的取舍。

### 播放异常

[播放记录](playback-0820.json)保留 32 轮首测和 6 轮正反序近景复测，共 13,760 刻。三个告警都来自「点水」首轮近景的发射期。

- 第 150 刻，应用记录的刻标记间隔 114.436 毫秒。同段服务端发送完成间隔 49.976 毫秒，客户端网络线程到达间隔 50.083 毫秒。第 150 刻等待客户端处理 65.188 毫秒，随后与第 151 刻几乎同时处理。该刻服务端计算 0.672 毫秒，粒子阶段 0.026 毫秒。没有直接的第 150 刻在场快照，前后两刻分别为 22 和 32。
- 第 151 刻，客户端帧长 99.016 毫秒，其中窗口交换 97.582 毫秒。第 155 刻帧长 90.064 毫秒，窗口交换 34.720 毫秒。第二处长帧剩余耗时仍待定位。两次客户端粒子绘制都低于 0.54 毫秒。
- 三项练习按正反序各重拍一次，6 轮没有复现。首轮数据保留。现有记录能定位到客户端排队和窗口交换附近，不能据此判定驱动、垃圾回收或外部负载是根因。采集时有低可用内存和 CPU 读数分歧提示。

首次开机检查发现历史客户端 PID 被无关程序复用。启动器同时检查程序名和进程启动时间，关闭路径仍校验代次、命令与启动时刻。停服时最后一个 tmux 会话关闭，首次状态查询遇到 `no current target`。重新确认服务端退出、所有维度完成保存、世界摘要与选择一致后封存。仅对这类已知退出竞态再查一次，权限错误仍须停止。

### 0.82 的定向调色与独立检查

针对「枫灯 · 映夜」的 `reflection` 图层，MCP 在保持原版预算的前提下提出了增强对比度的候选 `contrast-bold`。9,138 个位置可逐点对应，输出颜色有 4,286 处改变，颗粒大小不变。四个机位分别拍第 72、141、163、169、187、275 刻。每个机位都拍原作、候选和重拍原作。两套条件各 24 组全部达到像素门槛。可在[复测画册](../dist/studies/ferry82/gallery/grade/index.html)逐格切换三张图，[测量记录](grading-0820.json)保留每项变化和重拍波动。

| 条件 | 平均局部对比度 | 平均可辨像素占比 | 超过重拍波动的下降项 |
|---|---|---|---:|
| 原版 | 0.033411 → 0.038374 | 7.44% → 8.10% | 对比度 1，像素占比 4 |
| 光影 | 0.043382 → 0.043377 | 10.62% → 10.05% | 对比度 5，像素占比 6 |

第 141 刻单独留作检查。原版和光影各有两项在这一刻退步。即使原版的两项均值都上升，仍然不推荐写回。`observer_iterate` 读取两份回执后提出更温和的 `gentle` 方案，只把第 163、169、187、275 刻用于局部校正。新提案尚未审批或拍摄。随附作品仍是三件独立创作的枫灯，未经自动改写。

### 0.82 的构建、编辑与兼容性

- 引擎常规测试通过 719 项，发布配置另通过 61 项。用环境变量指定本轮及保留的历史实测档案。Studio 常规测试通过 413 项。另在独立进程生成「渡萤」「借光」、首页和窄屏编辑器四张离屏图。960 像素宽时通过「外观 · 切换」选择笔触属性，文件工具保留「保存副本」与「独立导出」。两端都通过格式和严格 Clippy 检查。
- Python 工具及发行测试共 197 项通过，包含 Windows PowerShell 安装校验与手册链接回归。Observer 通过 235 项，MCP 调色与复测分别通过 5 和 22 项。只读模式另试了「风柳」近景第 257 刻的定向复测计划。
- 检查文档片段、示例目录 313 份效果、随附工程 340 份效果、共享外观、动作及场景光色结构。随附工程在单件、全量、再回到单件的 23 次构建中，455 份素材文件逐次重算摘要，内容一致。单独构建「渡萤」时为 378 个函数，切到全量为 100,027 个函数。
- 用新编译器重建 0.81 交付的 312 个独立包。仅排除清单内的编译器版本号，109,723 个文件内容一致，其中 108,475 个函数。原始 0.81 归档和 33 份既有记录复核通过。既往版本只按各自已封存的证据评估。
- Windows 和 Linux 命令行分别重建八件作品与本次调色候选，每端 9 个 ZIP、2,633 个文件都与实拍时的版本逐字节相同。打包时发现新增手册会保留工作区画廊链接，改用画廊源文件清单自动收集 28 份手册，并保留 50 份早期或独立诊断说明。便携版检查包内链接与选装入口。
- 最终八件作品在独立 Java 1.21.8 世界中共通过 632 条断言。第一次验收时打包工具更新，八件作品全部重新测试。每件同时核对编译器、工具脚本、真源与独立包的摘要。随附工程通过 61 项检查，工作区通过 20 项检查。
- Windows 桌面目录加载 270 份示例，核对 221 项预算、211 个包内的全部文件和上版的实拍计划。MCP 在临时副本复现「映夜」4,286 处颜色变化以及两套复测计划。修改需要先预览再审批，撤销后字节与原稿相同。验收脚本中的旧版外观路径和本版实拍目录已分开，重跑完整测试通过。
- Windows DPI 168，工作区 2560 × 1516，窗口边距从左到下依次为 191、34、192、35 像素。F8 历史页可返回，Studio 正常关闭。Edge 在四种宽度下核对三组画面、四个机位、两段 H.264 的同步跳转、倍速、重播和滑动对照。两份调色画册各核对 144 张图和 48 处局部覆盖图。

## 0.82.1 · 多目标评价与自适应调色

复用「枫灯 · 映夜」的两份历史回执，由 `observer_iterate` 选择 `gentle`，复测计划保留原始输入和独立检查刻。0.82.1 独立编译器在两套渲染环境各运行 12 轮，每轮 400 刻。原稿、候选、重拍原稿在四个机位和六个时刻共 144 张照片。第 141 刻抽检两端均改善，但原版和光影的训练损失均上升。综合损失从 0.001662 升到 0.006014，`renderer_regression` 阻止继续迭代，保留原作者版本。第 187 刻在三个机位的局部投影有 1 到 5 个像素变化。详见[两轮对照及限制](ADAPTIVE.md)、[复测数据](grading-0821.json)和[定格照片](../dist/studies/adaptive821/gallery/index.html)。

## 0.83 · 共享运动轨迹与事件联动

[空白工程制作步骤](../examples/SKIFF83.md) · [轨迹与事件手册](RIDE.md) · [原版及光影画廊](../dist/studies/skiff83/gallery/index.html) · [逐轮数据](playback-0830.json)

### 同预算的八件作品

下表是四机位分别取到的最高在场数。前两列采集按刻推进，最后一列连续播放。预计上界使用作品时间，每个现场试次还观察 80 刻余辉。对「振翅」把余辉期也纳入统计，非空刻数由 237 增至 255，上界由 47 增至 48，仍低于 54。两种窗口用同一份导出的粒子指令核算。

| 作品 | 每刻上限 | 总发射 | 预计上界 / 预算 | 原版逐刻 | 光影逐刻 | 原版实时 |
|---|---:|---:|---:|---:|---:|---:|
| 蜓戏 | 45 | 9,138 | 356 / 488 | 330 | 329 | 333 |
| 轻点 | 12 | 2,022 | 89 / 114 | 76 | 78 | 80 |
| 同飞 | 12 | 948 | 50 / 54 | 42 | 41 | 45 |
| 振翅 | 12 | 948 | 47 / 54 | 39 | 38 | 40 |
| 触水 | 12 | 948 | 48 / 54 | 38 | 40 | 41 |
| 渡萤 · 原作 | 45 | 9,138 | 459 / 488 | 435 | 432 | 444 |
| 渡萤 · 同轨 | 45 | 9,138 | 459 / 488 | 432 | 427 | 451 |
| 渡萤 · 随波 | 45 | 9,138 | 459 / 488 | 429 | 431 | 442 |

Java 1.21.8 隔离场地，G1，正面、侧面、近景和俯视。原版关闭 Iris、Sodium 与光影，光影使用 Iris 1.9.6、Sodium 0.7.2 和 Complementary Reimagined r5.10.1。两边各 32 轮逐刻，分别取 924、192 张定格。原版另有 32 轮实时，共计 497,016 个发射包。两段短片各 320 帧，1280 × 720、20 fps、16 秒，逐刻发射序列一致。录制分段和上述测试共 116 份服务器时钟记录，41,920 刻，均可配对。光影条件不提供实时帧率结论。

第 183 刻蜻蜓接触水面，金色亮点集中，翅面和波心不易分开。第 213 刻俯视能看到主体已离开，波纹留在接触位置。直接拖高轨迹可以取消接触，拖动水面会重新计算交点。「轻点」触发刻仍为 183，水圈在第 184 刻播放，错开翅膀与草叶。

### 渡萤的三种做法

A 原作和 B 同轨都与 0.82 的 `ferry82` 逐刻发射一致，含位置、颜色和粒径。C 随波保留逐刻数量和粒径，从第 162 刻起只改变 700 个水面点的坐标与颜色。其中 210 个浅滩点预先编排，另 490 个由触水联动。将接触刻从 207 改到 201 且 X 减一，490 个点都跟随位移并提前六刻。把水位降到 0.5 后，它们消失，浅滩仍保留。

四机位使用同一水面投影区域比较，排除未改动的邻近粒子，计入 40 刻历史。下表是第 207 刻该区域超过可见阈值的像素数。A、B 的输入相同，成像仍有波动，每个组合只取一张，不能从小差值推断稳定收益。

| 机位 | 原版 A / B / C | 光影 A / B / C |
|---|---:|---:|
| 正面 | 236 / 230 / 78 | 252 / 287 / 101 |
| 侧面 | 2 / 2 / 22 | 1 / 3 / 18 |
| 近景 | 396 / 357 / 214 | 664 / 559 / 147 |
| 俯视 | 0 / 0 / 0 | 0 / 0 / 0 |

随波版的侧面触点更容易看见，正面和近景更淡。俯视的 0 只描述所选局部区域。第 237 刻近景，随波版在原版有 663 个可辨像素，原作为 835，同轨为 845。光影下依次为 885、998、1,116。联动能省去手动追关键帧的步骤，仍需按目标机位调节水纹的视觉强度。

### 播放稳定性

原版实时覆盖 11,840 刻、69,629 帧。各轮平均帧率介于 117.64 与 118.01，最长一帧 11.274 毫秒，各轮 P99 最高 10.082 毫秒。服务端单刻最高 16.337 毫秒，收包标记最长间隔 60.531 毫秒。32 轮未触发停顿或长帧告警，无需追加异常机位复拍。保留宿主机可用内存偏低、负载读数差异和 6 条光影解析警告。历史异常独立保留，本次记录仅适用于这个配置和这批试次。

### 0.83 的编辑、导出与兼容性

通过 Studio 输入事件从空白逐件重做八件作品，保存、重新打开并与样例比对。首页直接进入共享轨迹，拖动视口水面、球心、半径、父子轨迹点后可以撤销。时间轴会区分第 183 刻触发和第 184 刻响应。960 像素宽视口布局单独检查。MCP 新增 3 个只读模式可调用的轨迹工具和 2 个写入工具，默认共 42 个，开启写入共 55 个。超预算、未预览、未经批准或版本冲突的写入均拒绝。

逐个启动 8 个 Java 1.21.8 测试世界，通过 631 项服务端断言。单独构建「蜓戏」有 411 个函数，完整构建为 102,289 个函数。31 次单件、全量及返回单件检查期间，463 份素材文件的摘要不变。重新导出 0.82 随附的 320 个独立数据包，排除清单中的编译器版本后，111,991 个文件一致，含 110,711 个函数。两次游戏测试关闭后，预览服状态、原控制包与预览设置均复核还原。归档重新解包检查，原版与光影短片和全部 1,116 张定格一致。

## 0.83.1 · 触水局部复测

样本为「渡萤 · 随波」。按第 207 刻触水对齐，取第 201、207、210、216、225、237 刻。原版与 Complementary 光影各四个机位，每个机位均含原稿、候选和重拍原稿。24 轮含尾窗共 9,600 刻，留 144 张实拍。通过原始逐刻命令的事件行序号分离水纹，只调整了 490 个水纹点，8,648 个其余点完全一致。屏蔽整个水纹层另行编译会重新分配笔触采样点，因而只用该导出交叉检查总量。

扩大水纹 16% 的方案通过离线检查，峰值 45、全程 9,138、存活上界 459 均未增加。第 201 刻只作背景参照。第 207 刻俯视窗口面积仅 16 像素，低于 32 像素测量下限。其余 19 组的均值如下。

| 渲染 | 局部色差均值，原稿 → 候选 | 可见像素占比均值，原稿 → 候选 | 超出两次原稿差异的退步项 |
| --- | ---: | ---: | ---: |
| 原版 | 0.02585 → 0.02989 | 3.983% → 4.895% | 8 |
| 光影 | 0.03627 → 0.04299 | 5.145% → 6.365% | 2 |

第 237 刻，原版正面水圈展开得更宽，右下方的点稀疏，可见像素依次为 436、371、421。同一刻原版近景为 801、1,090、699，光影近景为 1,242、950、1,028。两个指标各自计数，不能将退步项数当成退步机位数。保留原作与候选，结论为 `renderer_regression`。原始记录包括可用内存偏低、CPU 计数差异与光影解析警告。逐刻试验只用于局部画面评价。

[双环境复测](../dist/studies/visibility831/gallery/index.html) · [记录](grading-0831.json) · [测量方法](VISIBILITY.md)

## 0.84 · 运动挂点与多次事件实例编排

[从空白制作八件作品](../examples/PEARL84.md) · [编辑挂点和单次触发](REPLAY.md) · [实机画廊](../dist/studies/pearl84/gallery/index.html) · [播放记录](playback-0840.json)

按第 123、183、225 刻复查露珠下沿或蜻蜓尾尖。点水由挂点和水平面的交点决定。基础练习依次覆盖触点定位、重复接触和速度控制。第 135 刻「尾尖」触水。「三触」与「轻重」均在第 90、135、171 刻触水。初稿第二个练习在第 102 刻预计存活上界达到 60，调整岸线出场时间后，两件练习的上界都为 52。

| 作品 | 峰值 | 总量 | 预计存活 / 90% 上界 | 存活预算 | 独立 ZIP 字节 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 跳珠 | 45 | 9,138 | 307 / 345 | 488 | 386,238 |
| 三涟 | 12 | 2,022 | 84 / 106 | 114 | 159,480 |
| 尾尖 | 12 | 948 | 36 / 51 | 54 | 82,981 |
| 三触 | 12 | 948 | 37 / 52 | 54 | 72,975 |
| 轻重 | 12 | 948 | 37 / 52 | 54 | 72,580 |
| 蜓戏 · 手排 | 45 | 9,138 | 322 / 362 | 488 | 352,966 |
| 蜓戏 · 连点 | 45 | 9,138 | 322 / 362 | 488 | 352,973 |
| 蜓戏 · 叠波 | 45 | 9,138 | 322 / 362 | 488 | 353,122 |

旧「蜓戏」保留为峰值与总量参考。三件新作使用同一条三次点水航线。A 手排和 B 连点在 320 刻内逐刻发射一致。C 叠波保持逐刻数量，只有水纹的 588 条命令变化，其余 8,550 条相同。各版本均使用静止单颗彩尘和原版 1.21.8 数据包。存活上界为预测区间的上端，实收与存活峰值另行记录。

### 0.84 的游戏实拍与播放稳定性

在同一场地按正面、侧面、近景、俯视检查。原版每件四轮逐刻定格、四轮实时播放，光影每件四轮定格。每轮含 80 刻尾窗。画廊有 924 张原版图和 192 张同刻光影图，另有两段 1280 × 720 的《跳珠》H.264 短片。每段用 320 帧游戏实拍按每秒 20 帧合成，长 16 秒。光影环境为 Iris、Sodium 与 Complementary Reimagined r5.10.1。原版拍摄时关闭上述组件。光影定格不参与实时帧率统计。

| 作品 | 原版逐刻在场峰值 | 原版实时在场峰值 | 光影逐刻在场峰值 |
| --- | ---: | ---: | ---: |
| 跳珠 | 316–324 | 313–325 | 313–320 |
| 三涟 | 85–90 | 85–91 | 86–91 |
| 尾尖 | 38–41 | 37–42 | 38–39 |
| 三触 | 39–44 | 38–41 | 38–41 |
| 轻重 | 40–42 | 39–43 | 38–44 |
| 蜓戏 · 手排 | 330–334 | 334–339 | 322–344 |
| 蜓戏 · 连点 | 328–331 | 325–333 | 324–341 |
| 蜓戏 · 叠波 | 321–336 | 325–330 | 317–344 |

同一镜头中，第 183 刻近景可见金色露珠接触水面，第 192 刻已弹起，珠沫还在原接触处。第 243 刻光影俯视能定位第三圈，早先的水纹很淡。建议看近景确认点水与珠沫的先后，再换俯视检查三处接触的间距。「蜓戏」手排与连点命令完全相同，客户端随机寿命仍使实测在场数量不同。

32 轮原版实时测量中，最长客户端帧 12.958 ms，最长服务端刻 12.604 ms，最长函数用时 0.983 ms。未记录到收包停顿或超过 50 ms 的长帧，未触发异常机位复测。保留客户端启动、可用内存偏低以及光影解析告警。此前版本的告警仍有效，本次结果限于本机、该场地和本轮负载。

两个环境合计 96 轮，共 497,016 包，不含短片拍摄。32 轮实时共 165,672 包，最大收包间隔 59.383 ms。比较水纹时，两个环境各有 19 组具备共同观察范围。第 183 刻近景从连点到叠波，原版可见像素由 162 增至 204，光影由 294 增至 312。第 225 刻同一机位则由 375 降至 226、444 降至 314。叠波改变了三次触水的轻重，第三次近景的轮廓更淡。

### 0.84 的编辑与发布回归

- Studio 的 `gui_only_from_blank_pearl84` 用真实 egui 鼠标与键盘输入从空白制作八件作品。自动化指定临时目录，保存、导出后与封存真源逐字节相符。关闭采集再跑一次，检查首页、视口拖拽、时间轴错拍、撤销与切换作品。1280 × 800 和 960 × 640 下检查实例、挂点标签与侧栏。
- 在 8 个隔离的 Java 1.21.8 世界分别加载数据包，通过 687 项服务端断言。只构建跳珠得到 409 个函数，全量得到 104,666 个。39 次单件、全量和返回单件操作中，471 份素材摘要保持不变。
- 重新构建 0.83 发行的全部 328 个独立样例，比较 114,285 个包成员，其中 112,973 个为函数。仅忽略清单内的编译器版本号，内容全部相同。
- 用独立的 stdio 子进程和临时工程检查 `ride_edit`、`ride_optimize` 与 `ride_retest`。同一图层有两个波纹重叠时，按每刻发射行分别追踪。调色只针对第二圈，批准前不写入，撤销后恢复原文件。重排后序号与接触身份不一致时拒绝复测。

## 0.84.1 · 多触点节奏复测

[测量方法](RHYTHM.md) · [四机位双端复拍](../dist/studies/rhythm841/gallery/index.html) · [原始指标与告警](grading-0841.json)

在切换到 0.85 前，用 0.84.1 编译「蜓戏 · 叠波」原稿与候选。第 123、183、225 刻各取 −6、0、9、30 刻的相对画面。每组都用原稿、候选、原稿顺序，分别在原版和 Complementary 下测量。24 轮共 9,600 刻，收到 219,312 个粒子包，保留 288 张图和各轮计时。每端有 12 组触发前参照、28 组可测和 8 组共同区域过小。均值改善，但原版 8 项和光影 9 项局部指标退步。判定 `renderer_regression`，继续使用原稿。定格计时不能替代实时长帧测试。

## 0.85 · 多图层事件片段与联动编排

[八件教程与自由创作](../examples/RAIN85.md) · [片段工作台](RESPONSE-CLIPS.md) · [两种渲染环境](../dist/studies/rain85/gallery/index.html) · [播放记录](playback-0850.json)

| 作品 | 每刻峰值 | 总点数 | 预计在场峰值 / 90% 上界 | 在场预算 | 独立 ZIP 字节 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 听雨 | 45 | 9,138 | 288 / 325 | 488 | 383,824 |
| 一响 | 12 | 2,022 | 61 / 79 | 114 | 155,566 |
| 一触多响 | 12 | 948 | 39 / 54 | 54 | 93,127 |
| 一式三用 | 12 | 948 | 39 / 54 | 54 | 93,313 |
| 错落有致 | 12 | 948 | 39 / 54 | 54 | 93,263 |
| 跳珠 · 原作 | 45 | 9,138 | 307 / 345 | 488 | 386,637 |
| 跳珠 · 合轨 | 45 | 9,138 | 307 / 345 | 488 | 386,704 |
| 跳珠 · 余韵 | 45 | 9,138 | 307 / 345 | 488 | 386,813 |

「听雨」每一触分配 410 点，水纹 350 点、映光 15 点、珠沫 45 点。把「跳珠」的部分珠沫点数转给映光，仍保留 1,230 个响应点。第 183 至 185 刻可逐刻检查顺序。「一响」只保留一次触水。三个练习的初稿上界都是 58，将金梭粒径从 0.5 调为 0.4 后全部回到 54。每次都重新从 Studio 导出，对照编译结果复算寿命。

「跳珠 · 原作」保留原工程除 ID 与名称以外的全部内容。「合轨」叠加片段结构，两版的发射顺序、位置、颜色和粒径与原「跳珠」在 320 刻内完全一致。「余韵」仅改变水纹与珠沫的 1,230 点，其他 7,908 点不变。采样分配和粒径未增加。

### 0.85 的四机位实拍

正面、侧面、近景和俯视共 32 轮原版定格、32 轮原版实时和 32 轮光影定格。每组收 165,672 个粒子包，共 497,016 包。另拍两段 320 帧的「听雨」，影片和异常机位加测不计入前述 96 轮。光影定格覆盖每件作品的六个关键时刻，不能据此推算光影实时帧率。

| 在场峰值 | 原版定格 | 原版实时 | 光影定格 |
| --- | ---: | ---: | ---: |
| 听雨 | 291–306 | 294–299 | 295–298 |
| 一响 | 62–67 | 60–69 | 61–72 |
| 一触多响 | 41–46 | 39–45 | 39–45 |
| 一式三用 | 39–45 | 39–42 | 39–46 |
| 错落有致 | 41–42 | 38–41 | 40–43 |
| 跳珠 · 原作 | 314–318 | 311–318 | 312–328 |
| 跳珠 · 合轨 | 312–328 | 307–325 | 308–319 |
| 跳珠 · 余韵 | 307–317 | 310–317 | 313–320 |

### 「跳珠」的局部可见度

下表比较「跳珠」三版的近景。每个时刻用最近 40 刻发生变化的点生成共同投影遮罩，统计其中可见的像素。只在相同时刻、机位和渲染环境下横向比较。遮罩覆盖部分尚未消散的旧波纹，数据不能单独代表新水圈的完整度。

| 触水时刻 | 遮罩像素 | 环境 | 原作 | 合轨 | 余韵 |
| --- | ---: | --- | ---: | ---: | ---: |
| 第 183 刻 | 28,546 | 原版 | 252 | 345 | 306 |
| 第 183 刻 | 28,546 | 光影 | 388 | 283 | 383 |
| 第 225 刻 | 33,622 | 原版 | 652 | 676 | 836 |
| 第 225 刻 | 33,622 | 光影 | 1,107 | 1,023 | 867 |

第 225 刻，「余韵」在原版的可见像素最多，在光影下最少。连发射内容相同的「原作」和「合轨」也有差距，随机寿命和残留粒子会影响单帧结果。保留三版供逐刻对照，不凭一张图替换原稿。

### 播放复测和保留告警

另做 12 轮原版侧视复测。连同主测共 108 轮、606,672 包，影片拍摄和中断后没有完整回执的五组记录另存。44 轮原版实时播放覆盖 16,640 刻、275,328 包，最大收包间隔 82.298 ms，没有触发收包停顿告警。最长服务端刻耗时 19.685 ms，最长函数耗时 4.236 ms。

「合轨」侧视出现两次超过 50 ms 的客户端长帧。主测第 214 刻耗时 56.328 ms，采样中的渲染、窗口交换、粒子创建和更新合计不足 1 ms。交替复测第 50 刻耗时 83.860 ms，渲染区间占 80.515 ms。两次告警的服务端 GC 均为 0。客户端 GC 和宿主心跳都缺少同期样本，不能据此排除影响。

恢复测试后，静默环境六轮每轮都收到 9,138 包，最长帧 18.948 ms，最大收包间隔 58.911 ms。复测重启了 JVM，未重现长帧不能证明问题已解决。两段时钟分别保存在 `rain85/server-clock/` 和其 `resume/` 子目录。开拍及复测前宿主可用内存分别约 919 MiB 和 1,013 MiB。Complementary Reimagined r5.10.1 启动时记录 6 条变量解析告警。

### 0.85 编辑与发布回归

- **八件教程**。`gui_only_from_blank_rain85` 用 egui 鼠标和键盘事件从空白命名，执行[八组教学步骤](../examples/RAIN85.md)，保存副本并独立导出。重新保存的八份真源与存档逐字节一致。1280 × 800 和 960 × 640 两档窗口检查了节奏与片段面板。
- **自由创作**。`gui_only_from_blank_free_clip85` 在新会话从空白制作「星潮」。只使用通用轨迹、视口和事件片段工具，建两层同触点动画。整组拖动、撤销与重做、空格播放与暂停、保存、独立导出后，从新窗口拖入重开，快照一致且首刻仍有 36 点。此项使用 Studio 界面自动化，未加入内置示例，也未计入八件作品的实机拍摄。
- **服务端**。逐件加载到八个独立的 Java 1.21.8 世界，通过 683 项断言。核验了编译器、实际加载的数据包和源文件摘要。
- **示例工程**。45 次单件构建后转全量，再切回「听雨」。每次都执行产物校验，479 份素材摘要保持不变。单件生成 409 个函数，全量生成 107,211 个。另对照上版 336 个示例数据包中的 116,694 个成员，含 115,350 个函数，除编译器版本标记外内容一致。
- **跨平台构建**。Windows 与 Linux 的成品编译器分别重建八件作品。2,577 个成员和八个 ZIP 本身均逐字节一致。引擎通过 772 项测试，Studio 通过 440 项测试，另执行六次离屏截图。Python、Observer 和 MCP 共通过 546 项测试。随附工程验证 61/61，工作区验证 20/20。
- **Windows 操作**。在独立的 0.85.0 发行目录运行，加载 294 份示例，核对 245 份预算和 235 个连续发射、动力学及接触类数据包。DPI 168，窗口完全落在工作区内，底边留出 35 像素。F8 打开历史，关闭历史返回编辑器，再退出进程。此项检查实际桌面窗口，前述从空白制作使用界面自动化。
- **MCP**。Windows 成品对临时工程执行三触点优化、双端各 12 轮的定向复测计划生成、片段合轨和快照复用。第二圈只改颜色，保持原有 1.12 倍尺寸、锁与相邻两圈。缺少预览、未确认或已过期的提案无法提交，撤销后原稿字节相同。另用只读桥接重开 0.84.1 的双端实机档案，确认局部退步判断与初测相同。
- **画廊**。Edge 在四档宽度测试三组作品、四个机位，双片定位、调速、重播、擦拭对照和 H.264 解码通过。另检查 288 张复测图的双端切换与局部叠图。

## 0.85.1 · 分层视觉评价与实机复测

[分层判据](LAYERS.md) · [39 轮记录](grading-0851.json) · [原版与光影定格](../dist/studies/layers851/gallery/index.html)

「跳珠 · 合轨」与「跳珠 · 余韵」沿用 0.85.0 原始包。完整作品以原稿、候选、原稿复拍的顺序在四机位对照。每种环境另做六轮隔离近景，保留水纹或珠沫及运动依赖，与只含运动依赖的画面配对。隔离结果只用于解释原因，不能覆盖完整画面的退步。

两种环境各 132 处起势后观察中，只有 21 处有足够轮廓点同时评价两版。第 225 刻近景水纹在完整画面中重叠超过 80%，单层近景两端均未发现可检轮廓缺口。原版与光影的完整画面仍有 24 和 19 处指标退步，保留原稿。三轮原版实时收包各 9,138 个，在场峰值 337、334、338，最长收包间隔 58.4235 毫秒，最长帧 11.237 毫秒。第三轮缺少足够的时钟锚点，GC 偏差无法确定。共留存 432 张原图和 39 轮服务端时钟记录。

## 0.86 · 事件片段参数化与动态节奏

[八份教程与自由创作](../examples/BELL86.md) · [参数与时间映射](PARAMETERS.md) · [双环境画廊](../dist/studies/bell86/gallery/index.html) · [播放记录](playback-0860.json)

| 作品 | 每刻峰值 | 总点数 | 预计在场峰值 / 90% 上界 | 在场预算 | 独立 ZIP 字节 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 风铃 | 45 | 9,138 | 294 / 332 | 488 | 368,176 |
| 一声 | 12 | 2,022 | 77 / 99 | 114 | 162,129 |
| 一参多用 | 12 | 948 | 39 / 54 | 54 | 93,778 |
| 轻重缓急 | 12 | 948 | 39 / 54 | 54 | 93,810 |
| 同源异形 | 12 | 948 | 39 / 54 | 54 | 94,062 |
| 听雨 · 原作 | 45 | 9,138 | 288 / 325 | 488 | 385,532 |
| 听雨 · 应势 | 45 | 9,138 | 288 / 325 | 488 | 385,638 |
| 听雨 · 缓急 | 45 | 9,138 | 285 / 323 | 488 | 385,626 |

「风铃」由铃舌触壁的水平速度驱动声纹、描金和金屑。第 123、183、225 刻的力度分别是 0.55、1.48、0.90。第二次金屑延长一倍，只改发射时刻。「一声」只保留第二次。各层和整组仍受原预算约束。

「听雨 · 原作」逐刻匹配上版原始发射。「应势」改变 1,227 点，「缓急」在应势的基础上另改 92 点的发射时刻。三版保持相同的峰值和全程点数。变速实验另测共享限额，若把触点独立出来会补回被抽稀的点，操作会被拒绝。

### 创作与操作

- 八份教程从空白画布通过 Studio 命名、绘制、编排、保存和独立导出。复做文件与正式真源逐字节相同。另在 1240 × 800 窄窗核对折叠后的旧教程入口与「缓急」续编。
- 第九件[「双璧」](../dist/studies/bell86/free86.mcfx.json)只用通用界面制作。新建两层和事件片段，添加力度，将本次 1 改为 1.2，恢复联动、重新加重、撤销与重做。保存、独立导出、重开后核对变化。它单独用于交互验收，不计入八件实机作品。
- 视口青色手柄只调整所选触点。鼠标拖动第二段右端，持续倍率从 1 变为 80/72，触点和起笔时刻不变，撤销恢复原始字节。关联版本测试覆盖重绑、预览、冲突、更新与离线重开。
- MCP 在临时工程里预览、批准、应用和逐字节撤销。按「风铃」均衡节奏试算六份候选，离线评分选出 `match`。这只表示值得复拍。实机对照使用封存的原始力度，未自动替换工程。

### 0.86 四机位实拍

「风铃」第 183 刻的近景中，铃舌与红笺偏到左侧，右侧第一圈声纹剩下很淡的蓝点。第 243 刻右侧的青色声纹已离开铃身，与左侧残影可以区分。光影下红笺和金色撞点周围有柔光，青色尾段依然稀疏。上面是逐刻画面对照，两个 16 秒短片分别按 20 帧每秒合成。实时停顿另看播放记录。

原版首轮「风铃」在场峰值按正面、侧面、近景、俯视分别为 323、325、342、334。近景和俯视超过寿命模型给出的 90% 上界 332，均在 488 预算内。「一声」分别为 92、89、91、94，预算 114。两件作品八轮中最长收包间隔 59.614 毫秒，最长帧 11.175 毫秒。原版第一组前 Windows 一度仅余 227 MiB 可用内存，定格期间抽查最低 212 MiB。保留内存预警。光影使用 Iris 1.9.6、Sodium 0.7.2 和 Complementary Reimagined r5.10.1，加载时有 `block.10104` 映射警告，已留档。

「听雨」三版的原版实时峰值依次为 327、327、325，略高于预测上界，均低于 488 颗。近景第 192 刻，同一区域原版可检像素为 643、936、967，光影为 1,086、1,143、940。到第 234 刻，原版为 908、668、602，光影为 908、818、692。延后发射能强化局部重拍，也会让尾段变淡。像素数量只反映该次曝光下的可见范围，三版保留供选择。

三个练习原版首轮峰值为 50、49、55。「同源异形」近景第 105 刻比 54 颗在场预算多一颗。按同一机位交错复拍三个练习，各两轮。「一参多用」为 46、43，「轻重缓急」为 45、41，「同源异形」为 46、46。首测仍列为超限。进入画廊点击「在场 · 105」回看相邻定格。定格与实时测量来自不同轮次，不能用定格计数替换告警。

### 0.86 播放与中断记录

- 四机位覆盖全部八件作品，原版 924 张与光影 192 张定格。实时播放只统计原版 32 轮主测加 6 轮复拍，共 171,360 包、13,760 刻、81,012 帧。主线程收包间隔最长 60.121 毫秒，最长帧 28.358 毫秒。未触发 100 毫秒收包或 50 毫秒长帧告警，不能据此排除低频停顿。
- 首次复测在第五轮断连。单独保存四轮完整和一轮未完成的服务端日志，五轮都不计分。重新启动后整组重测，按两次服务端进程各自的时钟核对回执。退出时核验场地和进程恢复情况。
- 38 轮都有服务端八段计时、逐刻回收计数及宿主心跳，共 47,677 段心跳。首测 32 轮有独立客户端 GC 日志，复测 6 轮启用了离线读取，只有累计计数可判断区间内发生过回收，不能还原精确暂停时间。报告分列两种覆盖率。

## 0.86.1 · 粒子寿命风险与视觉保真复测

[操作与口径](RISK.md) · [原始告警](playback-0860.json) · [复测记录](grading-0861.json) · [近景复测](../dist/studies/risk861/gallery/index.html)

「同源异形」在场限额 54。保留旧包和第 105 刻的两次客户端读数 55、46，第 104 刻缺测。用同一组随机数模拟 128 轮，逐刻 P95 为 43，晚一刻压力值 52，实测补偿 3，另留 2 颗，保守值为 57。只把 `foam/k90` 粒径乘以 0.96 可降到 56，仍然超限。0.94 在近景消散阶段损失过多面积，拒绝。配对的两个包都用 0.86.0 编译器生成，只有 6 个帧文件中 18 处颗粒尺寸变化，峰值 12，全段 948。

- **同包重复**。原版近景实时播放 8 次，在场峰值依次为 43、41、40、42、43、40、41、45。第 105 刻分别为 39、34、39、39、35、38、37、34。第 4 轮第 93 刻收包间隔 152.061 ms，窗口内有服务端 GC 暂停重叠 128.315 ms，客户端在场快照缺这一刻。两组实时播放都已取得独立客户端日志。保留告警，不能由重叠时长断言唯一原因。
- **原稿、候选、原稿复拍**。三轮实时峰值 43、44、49，第 105 刻为 33、41、37。逐刻近景各拍 20 张，2 个前景参照窗口和 12 个活动窗口。11 项可测的局部密度和对比度平均变化小于两次原稿之间的波动，轮廓缺口无可靠样本。12 个活动窗口均有不确定性。保留首轮连接中断的检查点及续测回执。作品沿用原稿，原有超限告警继续显示。
- **五阶段覆盖**。按每次事件各自的起势、爆发、展开、驻留、消散取样。「风铃」和三版「听雨」共 36 个响应实例，另补 105 张原版近景。180 个阶段窗口都有图，可可靠评价的依次为 6、4、8、12、12 项，共 42 项。另 138 项保留不确定标记。历史四机位的原版与光影缺图仍按缺测记录，不能用近景替代别的机位。
- **范围**。上面共 19 轮、6,400 刻。用定格画面判断局部覆盖，实时记录判断寿命波动、收包与帧耗时。Studio 的估算及 MCP 提案均保留独立的实测与应用确认步骤。

## 0.87 · 共享参数轨道与动态调制

[创作步骤、逐件预算与 ZIP 大小](../examples/HALL87.md) · [调制编辑器](MODULATION.md) · [四机位画廊](../dist/studies/hall87/gallery/index.html) · [播放记录](playback-0870.json)

**从空白开始**。Studio 界面自动化逐件输入名称，用书写笔绘制八件作品，执行保存副本、独立导出与重开。另开空白画布制作第九件[「回光」](../dist/studies/hall87/free87.mcfx.json)，拖动普通轨迹穿过平面，建立环形层和球面层，给环形层亮度与整组宽度绑定同一条局部包络，反向输出、撤销、恢复、回放、保存、导出与重开。自由作品只用通用工具。实机比较覆盖八件教学作品。

| 作品 | 全程发射 | 每刻峰值 | 在场预算 | 核对动作 |
| --- | ---: | ---: | ---: | --- |
| 风过长廊 | 9,138 | 45 | 488 | 三铃的采样延迟分别为 0、60、102 刻，依次触壁 |
| 一阵风 | 2,022 | 12 | 114 | 只留中铃，区分触壁、出圈和描金的时差 |
| 呼吸微光、一触渐隐、层层传递，各 | 948 | 12 | 54 | 全局明暗、逐次重启、相隔 6 刻传播 |
| 风铃 · 原作、余音、共鸣，各 | 9,138 | 45 | 488 | 原作、逐声包络、再叠加全局曲线 |

**触点与预算**。风速每刻 0.06 格，风源 X 为 −3.6。铃舌位移先于碰撞求值，触壁在第 123、183、225 刻。增加 3 刻延迟会把三次触点一起向后推，增益减至 0.5 时三个触点都消失。每铃 410 个响应点，三版「风铃」在全部 320 刻发射数一致。原作逐条保留 0.86 版「风铃」的粒子命令，其余两版只改响应，任意两版间各有 1,230 条不同，从第 123 刻开始。

### 0.87 四机位实拍

同一份数据包，各用原版和 Complementary 渲染，场地与机位不变。每件作品在正面、侧面、近景、俯视各做原版定格、光影定格和原版实时播放。两版短片均为同一近景，逐刻录制，每 32 刻一段，共 320 帧，1280 × 720，20 帧/秒，时长 16 秒。定格和短片不用来推断实时帧率。

| 原版实时在场峰值 | 正面 | 侧面 | 近景 | 俯视 |
| --- | ---: | ---: | ---: | ---: |
| 风过长廊 | 293 | 293 | 299 | 298 |
| 一阵风 | 80 | 87 | 83 | 79 |
| 呼吸微光 | 39 | 38 | 38 | 38 |
| 一触渐隐 | 40 | 38 | 40 | 37 |
| 层层传递 | 41 | 37 | 38 | 39 |
| 风铃 · 原作 | 294 | 305 | 297 | 302 |
| 风铃 · 余音 | 296 | 298 | 302 | 297 |
| 风铃 · 共鸣 | 299 | 307 | 298 | 296 |

- **观感**。第 225 刻中铃的青色大圈仍在，右侧新生金圈很小。第 243 刻右圈向外舒展。正面和近景容易跟上三次动作，侧面三铃挤在一起，俯视时难以看清铃舌。原版远处细线较暗，光影下红笺发亮。「一阵风」在第 243 刻只剩单铃和较淡的尾圈。「风铃」三版近景第 192、234 刻可见「余音」的金色与「共鸣」的冷白。三练习第 135 至 144 刻可见金色水滴和随后展开的青色水纹。不同轮次的粒子年龄有随机差异，单帧用于观察构图。
- **播放**。原版 924 张、光影 192 张，另录原版实时 32 轮。最长客户端帧 12.973 ms，最长收包间隔 75.435 ms。全部实时轮次都有独立客户端日志，在场峰值均低于预算。没有触发机位复测。寿命专项的历史超限和停顿告警分别保留。
- **运行环境**。首次光影录制到 128 帧因内存不足中止，保留 4 段回执，恢复原场地后重新录制。正式组使用独立的低堆配置，客户端 384–1536 MiB，服务端 384–1280 MiB。全程每秒监视内存，2,601 次采样的可用物理内存最低 542 MiB，提交余量最低 1,911 MiB，轮间有 4 次等待。光影管线实际启用，Iris 记录 6 行与洞穴变量、末地闪光有关的兼容提示。原版客户端未载入 Iris 或 Sodium。两部正式短片没有混用首轮残片。

**局部可读性**。第 123 刻四个机位的响应区域分别为 0、2、0、0 像素，低于 32 像素的比较门槛，不能判定优劣。其余 20 个窗口以三版共同区域为准，先抵扣三版共有的命令。相对「原作」，「余音」在原版有 3 个窗口对比度升高、17 个下降，光影为 6 升 14 降。「共鸣」在原版为 8 升 12 降，在光影为 11 升 9 降。第 192 刻近景的原版对比度按原作、余音、共鸣依次为 0.00767、0.00765、0.00719，光影为 0.00965、0.01010、0.01065。两个渲染环境给出了不同的排序，三个工程都保留。每格来自单次定格，未测出显著性。

**记录与恢复**。正式档案覆盖 116 个服务端记录，共 41,920 刻。三组对照合计 497,016 包，另有两部短片的 20 段录制。每段短片都从第 0 刻重播，只取对应的连续 32 帧。中断的 4 段另存。独立归档重建核对了 1,159 个文件，定格和两部影片逐字节相同。画廊逐刻验证三组差异和六图同步放大，Windows Edge 实测播放、变速、触点定位和双片拖动。结束后复核实验室的原始数据包、选中项、照明和进程状态。

### 0.87 编辑与发布回归

- 8 件教程作品和第 9 件自由作品均完成从空白制作与重开。Studio 常规测试通过 451 项。需要图形适配器的一项另跑 6 次，检查首页、主作、简作、窄窗口和两种宽度下的事件审查页。
- Rust 引擎通过 794 项。Python 工具通过 327 项、Observer 通过 248 项，另有 36 项独立 MCP 测试。历史归档通过显式路径加载。Rust 两个工程的格式与 Clippy 检查通过。
- 8 份独立数据包在全新的原版 1.21.8 世界分别加载，共通过 682 个断言。Windows 与 Linux 各自独立导出，8 个 ZIP 及其中 2,588 份文件相同。复核 352 个旧数据包、121,875 个归档成员，其中有 120,467 个函数。忽略清单中的编译器版本后内容一致。共享工程验证 61 项，工作区验证 20 项。
- 默认只构建「风过长廊」的 414 个函数。切换到全工程得到 112,339 个函数，切回后还原到 414 个，495 份源文件未变化。核心包和独立画廊均校验通过。
- MCP 临时工程中，指定「风铃 · 共鸣」的 `chorus` 在第 183 刻向 0.92 靠近。入选方案的误差降低，并通过 9 个响应实例 × 4 个视角 × 5 个阶段的 180 项保护。验证了双端复测计划的生成。正式画廊展示八件原稿，未将该拟合提案算入实机结果。

**Windows 桌面成品**。独立安装目录核对 2,625 份核心文件、1,196 份画廊文件。加载 310 个示例，核查 261 个预算、251 份发射、动力学与接触类数据包。临时工程中执行共享波形编辑、拟合和寿命调整，未预览或未批准时写入被拒，确认后可逐字节撤销。两种渲染环境各生成 12 轮定向复测计划。主显示器 DPI 168，工作区 2560 × 1516，窗口四边均在其内，底边余 35 像素。F8 打开历史，关闭后回到编辑器并正常退出。Edge 核对 3 组作品、4 个机位、4 种宽度下的同步播放与拖动，另查寿命复测的 60 张图及 32 张局部阶段表。退出后重验安装内容、原始真源与历史记录。

## 0.87.1 · 双环境视觉保真与智能复测

[风铃复测台账](grading-0871.json) · [查看 A/B/A 六图](../dist/studies/fidelity871/gallery/index.html) · [判读方法与局限](FIDELITY.md)

将 0.87 的「风铃 · 原作」与「风铃 · 共鸣」分别作为 A、B。原版和光影按 A、B、A 的顺序在四机位定格。每条轨迹取 15 个时刻，24 轮共 360 张图，含尾段 9,600 刻、219,312 条粒子指令。核对 48,000 条独立的服务端标记。0.87 的实时首测保留在原台账。

原先的 5 个对比度分歧至少一端落入复拍波动带，继续保留。对照扩至 60 个窗口后，51 个窗口有足够的像素。第 235 刻正面与第 183 刻俯视再次呈现原版升、光影降的分歧，幅度很小。原片、缺测和偏好排序全部保留。9 个缺测与 25 个回落窗口进入复核，三种偏好下均暂停自动采用。两次基线复拍只用于估算波动范围，无法给出统计显著性。定格在场峰值原版 311、光影 318，保留光影警告。

## 0.88 · 参数化特效组件与空间编排

[九件作品重做步骤与逐件预算](../examples/PUFF88.md) · [组件手册](COMPONENTS.md) · [原版和光影](../dist/studies/puff88/gallery/index.html) · [MCP 编辑](MCP.md) · [缓存保护](CACHE.md)

创作检查分四类。教程复现用鼠标、键盘操作 Studio，从空白制作八件作品。自由创作另用通用笔触和组件工具完成「双弧」，不调用作品专用按钮。实机检查拍摄八件教程作品，第九件只验证独立创作链路。Windows 发行包单独检查窗口、示例、MCP 与离线画廊。

- 「墨境 · 蒲风」三株共用四层。7 条调制绑定展开至 21 条，首束白絮分别在 96、126、156 刻迎风，金絮各晚 14 刻。320 刻，峰值 45，全段 9,138，存活预算 488。
- 「墨境 · 一絮」单株，峰值 12，全段 2,022，存活预算 114。练习「一源三色」「沿线悬灯」「风过草尖」分别验证色调覆盖、沿路径等距排列、传播速度，每件峰值 12，全段 948，存活预算 54。
- 「风过长廊」三版与「蒲风」同预算。「原作」与「同源」逐刻比对发射点、颗粒及颜色。「逐风」只移动东铃 0.36 格，风速为每刻 0.06 格，触点由 225 延至 231，另两铃仍在 123 和 183 刻触壁。固定采样用来隔离位移影响。正式导出保留自适应采样，其他图层少量点位也会改变。

**近景目视记录**　将《蒲风》的近景停在第 93 刻，三株可辨，暖色中株较高，左、右两株偏冷。光影画面中的白絮和金絮较亮，暗绿色茎在两种环境中都有间断。第 183 刻，先离开的白絮已经升到花心上方，金絮在较低的位置，右株的两束仍离得较近。保留原有疏密与预算。以上为本次定格观察，不把单张画面的差异解读为稳定的质量排名。

### 0.88 实机和档案

[首测与资源中断记录](playback-0880.json) · [双片与四机位定格](../dist/studies/puff88/gallery/index.html)

原版和光影分别完成 32 轮逐刻定格，得到 924 和 192 张原图。原版另做 32 轮实时，包含 11,840 刻。两端加上原版实时共 497,016 包，另有两部《蒲风》实机短片，每部按 10 段合成 320 帧，逐刻请求 9,138 条。正式记录合计 116 轮、41,920 刻。独立复算比对 1,159 个文件，定格和影片逐字节相同。

| 作品 | 原版定格峰值 | 光影定格峰值 | 原版实时峰值 | 存活预算 |
|---|---:|---:|---:|---:|
| 蒲风 | 313 | 313 | 316 | 488 |
| 一絮 | 77 | 78 | 75 | 114 |
| 一源三色 | 37 | 36 | 36 | 54 |
| 沿线悬灯 | 35 | 34 | 35 | 54 |
| 风过草尖 | 36 | 34 | 36 | 54 |
| 风过长廊 · 原作 | 295 | 303 | 296 | 488 |
| 风过长廊 · 同源 | 303 | 295 | 301 | 488 |
| 风过长廊 · 逐风 | 293 | 291 | 291 | 488 |

**原版实时**　最长服务端刻 7.205 毫秒，最长收包间隔 61.081 毫秒。仅统计作品播放段时客户端最长帧 21.569 毫秒，含结束观察段时为《风过草尖》俯视的 36.374 毫秒。32 轮均记录到客户端 GC 日志。未触发收包间隔超过 100 毫秒、客户端帧超过 50 毫秒或在场超预算的补测条件。光影拍了定格和短片，本轮没有测其连续实时帧耗时。

**环境告警**　首次采集的宿主提交余量最低 1,129 MiB。光影组在 23 轮定格后因内存压力暂停，原地保留检查点，恢复后仅补余下 9 轮。两次服务端启动的标记分别匹配，监测间断期没有采集。保留两段资源记录、光影告警及环境恢复回执。上述结果只覆盖本次场地和配置。

**MCP 自动优化**　对同源版东铃进行定时拟合，目标 231 刻，误差由 6 刻降为 0。用临时工程把「一源三色」中间一笔与源重合，自动选取位移后，XY、ZY、XZ 三个平面上的重叠指标由 0.833、0.917、0.833 降至 0、0、0.667。另两笔未变，可逐字节撤销。同样检查「蒲风」第 93、135、183 刻的中株，三个平面重叠指标均为零，未提出改动。上述候选均属离线操作验证，正式实拍使用八件封存原稿。

### 长廊三版的双环境视觉观察

「原作」和「同源」逐刻指令相同，实拍仍受原版粒子随机寿命影响。用两张等价画面中较小和较大的局部对比度作为参考范围，再看「逐风」落在其中、之上还是之下。计算取自台账 `waterResponse`，每机位 123、183、192、225、231、234 六刻。用相同的作品时刻观察构图变化，东铃的响应阶段会有六刻差异。

- 共 24 格，最小区域 554 像素。原版 11 格低于两张参考图、6 格在范围内、7 格高于两张参考图。光影依次为 16、4、4 格。
- 两端有 10 格同向、9 格至少一端留在参考范围内、5 格反向。反向的是正面 123、183、192 刻，近景 123 刻和俯视 123 刻。
- 东铃触壁的第 231 刻，正面、近景两端均低于参考范围，俯视两端均高于参考范围。保留三版供取舍，不能仅凭这一次错峰对照得出哪一版更清楚的结论。

### 0.88 编辑、构建和回归

- Rust 引擎通过 809 项，Studio 常规测试通过 460 项。需要图形适配器的单项另跑 6 次，核查欢迎页、蒲风、一絮、窄窗口组件页及两种宽度的事件审查页。界面回归包含从空白制作八件教程和「双弧」、视口取消与拖动、参数覆盖与恢复、库快照重用。两个工程的格式与 Clippy 检查通过。
- Python 工具通过 363 项，Observer 通过 248 项。另有 36 项独立 MCP 验证。档案通过显式路径加载。八件正式作品的原稿和独立包均按录制前摘要复核。两端画廊在原始档案复算后检查了浏览器播放、定格图切换与局部放大。
- 八个全新 Java 1.21.8 世界通过 775 项断言。第一次《蒲风》检查因临时服无人 60 秒自动暂停，结束后的 `tick step` 无效。只在临时测试服设置 `pause-when-empty-seconds=0`，原断言全部保留。共享工程 61/61，工作区 20/20。
- Windows 和 Linux 独立编译的八个 ZIP、包内 2,255 份文件完全一致。另检查 360 个旧包、124,463 个成员和 123,023 个函数，忽略清单内编译器版本后内容一致。工程切换验证 71 次，默认《蒲风》381 个函数，全量构建 114,562 个，切回后恢复为 381 个，503 份源文件均未改变。

### 0.88 Windows 安装验收

在 D 盘的独立安装目录核查核心包 2,628 项与实机画廊 1,496 项。发行阶段重新编译 Windows 程序，已核对 ZIP 中的两个可执行文件与最终构建逐字节相等，再用最终程序重做八件作品并比对 2,255 个文件。

Windows 初次检查《沿线悬灯》时将源层数量当作运行时投影数量。回归脚本现按启用的副本生成名称清单，已收录的原始图层只计一次。复查 318 份示例、269 份粒子预算和 259 份发射、动力学与接触类数据包。Windows MCP 对临时副本执行组件快照读取、局部染色、按路径排列、触发时刻优化和空间优化检查。未预览、未批准、修订不符的写入被拒，撤销字节一致。安装目录的原始文件再次通过校验。

主屏 DPI 168，工作区 2560 × 1516，窗口四边余量依次为左 191、上 34、右 192、下 35 像素。F8 打开历史，关闭后返回编辑器，退出正常。Edge 实测三组、四机位、四种宽度、两部 H.264 短片解码、拖动、变速、重播与滑动比较。双环境复测画廊另核对 360 张图、60 个窗口、三种偏好和四个锚点。

## 0.88.1 · 视觉连续性与事件阶段复测

[复测记录](grading-0881.json) · [比较方法与分歧](PHASE.md)

- 「风过长廊」原作、逐刻等价的同源版和逐风版用了 24 轮实机定格、9,600 刻、219,312 个粒子包，共 144 张图。四机位的同刻对照 16 格、同阶段对照 12 格均有数据。东铃初响从第 225 刻改到 231 刻，按各自初响对齐后，四个机位都受参考波动影响。后续 3、9 刻仍有 5 格光影与原版方向相反。
- 「蒲风」旧档花茎在稳定期的原版缺口率 12.68%，最长断口 65.16 px，光影 10.95% 和 45.07 px。补笔离线试算了共享 29 组和局部 3 组，全部未通过逐株保护。只给副本补点也会引发全局重新分配，源株的插值次数由 66 次改到 68 次。保留原稿与退步告警。没有把被拦下的候选记作实机结果。

## 0.89 · 组件时间轴与群体动画

[时间轴](TIMELINE.md) · [八件教程和第九件自由作品](../examples/BLOOM89.md) · [实测说明](OBSERVER89.md) · [播放台账](playback-0890.json) · [逐株记录](stems-0890.json)

### 创作与预算

从空白画布按可见步骤重做八件作品，保存、独立导出、重开和回放。另用普通书写笔在视口画「雁行」，走从本层创建、两次关联复制、单独染色、依次起演、撤销与恢复。时间轴从 184 刻延长到 196 刻，尾笔到第 195 刻。它单独验收通用工具，未参与下表的实拍。

每件教程为 320 刻。表中三个实测峰值依次为原版定格、光影定格和原版实时首测，各取四机位最高值。预测列为估计峰值和预测上界，独立预算上限另列。每刻峰值和全程发射量均与约定的原预算一致。

| 作品 | 每刻 / 全程 | 预测 / 上界 | 存活预算 | 三组实测峰值 | 独立包字节 |
|---|---:|---:|---:|---:|---:|
| 花潮 | 45 / 9,138 | 352 / 395 | 488 | 379 / 371 / 374 | 340,900 |
| 初蕾 | 12 / 2,022 | 81 / 103 | 114 | 91 / 97 / 91 | 158,050 |
| 逐灯 | 12 / 948 | 29 / 43 | 54 | 33 / 34 / 37 | 67,539 |
| 花开 | 12 / 948 | 34 / 49 | 54 | 38 / 38 / 39 | 108,658 |
| 风浪 | 12 / 948 | 29 / 43 | 54 | 34 / 33 / 34 | 69,399 |
| 蒲风 · 原作 | 45 / 9,138 | 293 / 332 | 488 | 319 / 318 / 314 | 308,551 |
| 蒲风 · 次第 | 45 / 9,138 | 294 / 333 | 488 | 313 / 311 / 309 | 316,284 |
| 蒲风 · 随风 | 45 / 9,138 | 294 / 333 | 488 | 318 / 316 / 313 | 318,549 |

### 观察结果及告警

1. 「花潮」三株从第 0、21、42 刻起演。第 150 刻近景可分辨暖白、橙红和粉色三个花冠，光影让花瓣更亮。两端的暗部花茎都有断续。「初蕾」第 96 刻尤其明显。第 249 刻三片花瓣靠拢。完整作品保留七层一株的源结构，简版保留一株并单独表现一瓣落下。
2. 「蒲风」原作重编后与旧包逐刻指令相同。次第仅给两份副本延迟 9、18 刻，随风延迟 12、24 刻。第 93、135、183、225 刻的三株合计，次第的最长断口原版从 63.89 降到 38.38 px，光影从 63.89 降到 34.42 px。但原版源株缺口率从 9.17% 升到 10.69%。光影帧中缺少精确的同阶段配对，保留三版供取舍。
3. 原版定格 32 轮、光影定格 32 轮、原版实时 38 轮共收到 502,704 个粒子包，无驱逐、尾段残留或存活超限。两部无声近景片另用 20 轮逐刻定格合成，合计 182,760 包。总计 122 轮、47,200 刻。原版 924 张、光影 192 张，拍摄同一机位但定格时刻只部分重合。光影没有单独测实时性能。
4. 「逐灯」侧面首测第 113 和 115 刻收包间隔 100.796、102.648 ms，两个时刻均无粒子命令。对应的服务端推进间隔和写包间隔分别为 97.905、102.319 ms。该组同机位三件作品各复测两轮，逐灯的间隔峰值为 58.571 和 58.390 ms。复测未复现。38 轮客户端最长帧 16.502 ms，服务端单刻最大 7.286 ms。保留两次告警，根因未确定。
5. 光影俯视首拍期间采集进程收到了终止信号，恢复时核验已完成三轮并续拍余下五轮。失去配对的 400 刻时钟列在排除记录中，未重复计数。实机结束后恢复实验室。离线画廊逐项核验了 1,133 个条目，并在 Edge 检查四种宽度、四机位、影片同步和告警筛选。

### 编辑、回归与交付

- 引擎通过 828 项。Studio 全量首轮通过 463 项，「风竹」入口移到首屏以下后，测试点击了窗口外。改成在欢迎列表滚动再点击，七项欢迎页测试通过。两轮合并核对了全部 464 个常规测试名。另将需要图形设备的检查单独跑了五次，覆盖首页、初蕾、花潮、时间条和窄窗口。使用默认测试线程栈。
- Python 工具首轮 392 项、Observer 248 项、独立 MCP 36 项通过。后续的画廊复测通过 54 项，包含两项新测试，覆盖相同帧共享、重建时分离与无硬链接文件系统。曾保留不同编译器版本的历史实拍，现用临时目录单件重建供核对，57 项历史回归包含在引擎总数中。
- 八件作品分别在 Windows 和 Linux 导出，两端的 8 个数据包及包内 2,379 份文件与实拍使用的版本一致。八个独立的 Java 1.21.8 测试世界共通过 955 项断言。共享示例工程 61/61，工作区 20/20。
- Windows 开发安装使用固定目录。系统缩放 175%，主屏工作区 2560 × 1516，窗口左、上、右、下各留 191、34、192、35 像素。F8 查看历史后可返回编辑器并正常关闭。组件时间轴的四项 MCP 测试分别在 Windows 和 Linux 运行通过。
- 本轮画廊中 112 个重复的空场帧共用磁盘数据，保留各自的路径和首采校验值。处理前后核对 1,116 张图。再从原始档案重建，含实拍回执在内的 1,162 个文件逐字节一致。测试结束回收临时重建目录。未另存本地安装压缩包或画廊压缩包。

## 0.89.1 · 局部视觉保真与采样预算隔离

[蒲风的同阶段复测](ISOLATION.md)使用 0.89 当时的三个发布包。原版和光影各 12 轮、264 张定格，合计 9,600 刻、219,312 个粒子包。对每株分别匹配起风阶段，在每个环境比较 96 对机位与时刻。次第版中株有所改善，东株的缺口率却从原版 10.07% 升到 11.42%，光影从 9.36% 升到 9.95%。两个候选都保留局部退步提示。定格拍摄只验证画面与计数，启动等待、光影环境和旧版实时告警分别保留。

新采样锁在软件中另验。以「蒲风 · 原作」锁定 `stem`，把另外两株起点改为第 9、18 刻，核对锁定层最终发射签名、每刻峰值 45 和全程 9,138。超预算、移动锁点、删除锁定层必须阻止采用。没有可比较的笔触参考线时不得自动标记为视觉改善。

## 0.90 · 动态组件阵列与群体空间动画

[空白制作步骤](../examples/FLOCK90.md) · [航线和联动](FLIGHT90.md) · [实拍与告警](OBSERVER90.md) · [MCP 创作](MCP.md)

### 从空白到原版导出

通过 Studio 鼠标与键盘事件分别重做八件作品。核对保存的真源、独立导出、拖动时间轴与重开。额外练习「流叶」从普通画笔开始，关联复制后设置组航线，拖动、取消、撤销、恢复再导出，保留手绘的可编辑笔触。

| 作品 | 每刻峰值 | 全程发射 | 预计在场峰值 | 90% 估计上界 | 预算 |
|---|---:|---:|---:|---:|---:|
| 归雁 | 45 | 9,138 | 328 | 369 | 488 |
| 孤鸿 | 12 | 2,022 | 68 | 88 | 114 |
| 行舟 | 12 | 948 | 31 | 44 | 54 |
| 列阵 | 12 | 948 | 29 | 43 | 54 |
| 风过 | 12 | 948 | 29 | 42 | 54 |
| 花潮 · 原作、联动、迎风各一件 | 45 | 9,138 | 352 | 395 | 488 |

把 0.89 原始「花潮」与新三件作品逐刻比较 320 刻。原作、联动两版与旧作发射指令相同。迎风版有 273 刻移动了 9,030 个发射位置，各刻数量、粒子类型、颜色、尺寸和速度保持一致。额外检查从后向前跳转、振翅节奏、变换队形期间的支点距离和解除起点联动后的逐刻稳定性。

### 实机和差异

使用 1.21.8 测试场地，同一套已封存的数据包、灯光和四个机位。原版客户端关闭 Iris、Sodium 和光影，另一端开启 Complementary Reimagined。实拍前后逐一核对 8 份真源与数据包摘要。两端分别收齐 32 轮定格，原版另有 32 轮实时。两部 16 秒短片各用 10 轮采集 320 帧，按每秒 20 帧合成，只用于观察动作和构图。合计 116 轮、44,800 刻、679,776 个粒子包，另有 0.89.1 的独立复测。

- 原版实时在场峰值依次为归雁 350、孤鸿 80、行舟 37、列阵 36、风过 32、花潮原作 376、联动 374、迎风 374。未观察到粒子驱逐或尾段残留。32 轮实时收包最大间隔 60.667 ms，最长客户端帧 11.648 ms，服务端最慢刻 10.784 ms，均未触发复测。光影端没有实时基准，不能从短片推断帧率。
- 花潮 20 个局部区域中，迎风版低于两份参照、处于两者之间或高于两者的数量，原版分别为 6、6、8，光影分别为 6、5、9。正面第 96、249 刻，侧面第 183 刻，近景第 228 刻的变化方向在原版与光影间相反。近景第 183、249 刻两端对比度都下降。保留三版供选择。
- 保留光影编译警告、低内存提示和临时交接脚本缺失造成的 70.785 秒监测空档。切换客户端后分两段核对 JVM 时钟，全部轮次均配对。监测空档位于两个采集阶段之间，未计入游戏内停顿。实验室结束时已经核对控制包、光照、选择状态和服务端退出状态。
- [画廊](../dist/studies/flock90/gallery/index.html)含 924 张原版和 192 张光影定格。逐文件复建核验 1,159 项，发行画廊另验 1,133 项。Edge 离线检查四种宽度、两影片同步、逐帧跳转、花潮对照与蒲风逐株读数。原始档案和[播放清单](playback-0900.json)保留，临时拍摄目录逐项核验后释放约 881 MiB。

### 编辑、回归与交付

- 引擎 848 项、Studio 471 项常规测试通过，另外运行 6 次离屏检查，覆盖首页、动画面板、孤鸿、归雁和 960 × 640 的行舟。组件航线检查量的是支点间距，翅尖、叶片和余辉仍需通过机位回看。
- Python 420 项、Observer 248 项、独立 MCP 36 项通过。逐条执行 [MCP 文档](MCP.md)中从 0.86.1 到 0.90 的 18 个示例。组件时间轴与阵列的首次 MCP 检查包含整组保存复用、联动冻结、局部锁定、错误输入与修订核对。
- Linux 和 Windows 分别从真源重建，八个包和 2,284 份包内文件与实拍封存版本逐字节一致。八个独立的 Java 1.21.8 测试世界共通过 871 项断言。共享示例工程包含全部八件作品，验证通过 61/61，工作区复验通过 20/20。
- 全量回归后加测副本「朝目标」，复现整组转向导致额外偏航。修正时反解组内水平朝向，另测整组侧倾与局部平面竖直的情况。修正后引擎专项 21 项、Studio 专项 9 项通过。Linux 和 Windows 各通过 9 项组件 MCP 测试。重新执行 18 个文档示例，并在两端复建八个包，与上述实拍封存完全相同。全量测试数采用修正前结果，不重复累计。
- Windows 使用原来的开发安装目录。系统缩放 175%，工作区 2560 × 1516，窗口左、上、右、下分别留出 191、34、192、35 像素。F8 打开历史，返回编辑器后正常退出。只更新两个程序和随附台账，沿用桌面快捷方式。

## 0.90.1 · 多视角轮廓与遮挡诊断

以 0.90 的原始数据包、机位和截图复算[轮廓校准](occlusion-0901.json)。旧「归雁」原版侧面第 135 刻，近 3 刻成员邻域内有 845 个着色像素，其中 546 个落在共享区。旧光影无第 135 刻原图，另比 147、231 刻。保留旧「花潮」4 处双环境相反变化和 2 处近景同时降低的告警。投影覆盖、着色像素归属、在场数量分别留档，详见[测量口径](OCCLUSION.md)。

## 0.91 · 群体交会与智能避让

[八件作品与自由练习](../examples/SWALLOW91.md) · [工作台](ENCOUNTER91.md) · [原版和光影实拍](OBSERVER91.md) · [播放记录](playback-0910.json)

「双燕」第 120 刻交叉、第 253 刻跟随。「擦肩」保留交叉。三件练习依次验证升降让行、环绕与端点相接。另从空白用普通画笔绘制「回旋」。三版「归雁」共用同一套领雁、翼形和振翅时间。逐刻比较原作与 0.90 的数据包发射指令，320 刻相同。「错羽」和「远航」分别修改了 155 刻的 2,962 点、280 刻的 5,579 点，全部是副本发射位置。原有峰值和全程发射数不变。

| 作品 | 单刻发射峰值 | 全程发射 | 在场估计上界 | 实时在场峰值 | 预算上限 |
|---|---:|---:|---:|---:|---:|
| 双燕 | 32 | 8,624 | 270 | 249 | 488 |
| 擦肩 | 12 | 2,016 | 108 | 101 | 114 |
| 让行、环绕、交会 | 12 | 948 | 45 | 37、38、35 | 54 |
| 归雁 · 原作、错羽、远航 | 45 | 9,138 | 369 | 352、351、353 | 488 |

### 实机和差异

用 Observer 在同一测试场地、正面、侧面、俯视和近景拍摄。原版 924 张、Complementary Reimagined 192 张。两个 320 帧、16 秒的影片按游戏刻单步拍摄。另在原版正常速度下测了 32 轮共 12,800 刻。没有命中本轮的播放停顿、长帧或预算阈值。最长收包间隔 59.999 ms、最长客户端帧 19.094 ms、最长服务端刻 16.314 ms。主机可用内存最低约 302 MiB，仍保留资源告警。未做光影端常速基准，单步影片不能用来推断帧率。

- 「归雁」以同一轮的原作定格为基线。3 刻窗口的 52 组可比较机位和时刻中，「远航」没有一组共享着色比例上升。「错羽」两组上升，均为第 231 刻侧面。原版从 33.68% 增到 50.62%，光影从 32.20% 增到 54.59%。「远航」这两张均为 0%。
- 12 刻窗口下，「错羽」仍有 7 处上升。「远航」保留 2 处俯视退步，原版第 161 刻从 3.98% 升到 5.79%，光影第 118 刻从 1.34% 升到 1.86%。不能据此宣称整个动画没有重叠。
- 对原版近景单独量取底部留白。原作第 159 刻、错羽第 159 刻、远航第 156 刻分别在实拍中留出 146、4、27 像素。Studio 估算分别为 146.68、3.30、21.26 像素。后两者均触发 24 像素贴边复看提示，远航这张实际仍大于 24 像素。

### 软件验收

- Studio GUI 自动测试从空白工程重做八件作品，导出的真源逐字节匹配。普通画笔另作「回旋」，保存、重开后的文件也与练习真源一致。手动试算、采用、撤销、拖动取消、后台结果过期和放行空轨道分别检查。常规界面测试通过 479 项。离屏单独跑启动页、双燕、擦肩、远航和 960 × 640 的让行工作台。归一化修正后再跑 7 项相关界面测试和文件比对。
- 引擎通过 864 项。新增用例区分支点距离和屏幕重叠，覆盖迎面穿越绕行、只放行一对成员、侧倾局部坐标、抽样时仍检查全部新发射点的画框边距及第 159 刻近景回归。9 个工程文件通过 Schema 校验。Rust 两个目标的格式与 Clippy 检查通过。
- Python 441 项、Observer 248 项，另跑 36 项独立 MCP 测试。用临时工程重放 MCP 文档中的 22 个请求，检查试算、稀疏读帧、过期拒绝、批准写入和精确撤销。MCP 输出复拍计划，画面结论取自单独采集的 Observer 回执。
- 八个独立 Java 1.21.8 测试世界共通过 872 项断言。原始时钟覆盖 116 轮、44,800 刻。实拍归档可逐字节重建 1,159 个文件，画廊装配校验覆盖 1,132 个条目。
- Linux 和 Windows 分别重新导出 8 个数据包，2,218 份文件和完整 ZIP 逐字节一致，匹配实拍用包。共享示例工程 61/61，工作区 20/20。两端各跑 12 项群体编排 MCP 测试。Windows 使用独立临时状态检查开发版程序，在 175% 缩放的 2560 × 1516 工作区四边余量为 191、34、192、35 像素，F8 打开历史后可以返回并正常退出。没有另打离线安装包。

## 0.91.1 / 0.92 · 墨境 · 燕阵

[制作步骤](../examples/SWARM92.md) · [留白与余辉](FRAMING.md) · [观察画廊](../dist/studies/wing92/gallery/index.html) · [实测与复测](OBSERVER92.md) · [播放台账](playback-0920.json)

### 创作和预算

从空白开始，先用「列弧」练习引导线，再用「分流」「合阵」练习切分和接续。另从普通空白造型手绘七点折翼，用关联复制、独立染色、分合片段和造型帧制作[三羽](../examples/practice/free92.mcfx.json)。[操作记录](../examples/practice/free92.txt)由界面测试保留。八件展示和练习作品都通过 Studio 图形界面自动化重做，保存后的文件与实拍真源逐字节相同。Schema 检查覆盖以上九件。

| 作品 | 发射峰值 | 总发射 | 在场预算 | 90% 预测上界 | 原版实时最大在场 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 燕阵 | 45 | 9,138 | 488 | 310 | 287 |
| 分飞 | 12 | 2,016 | 114 | 108 | 99 |
| 列弧 / 分流 / 合阵 | 各 12 | 各 948 | 各 54 | 各 42 | 33 / 34 / 33 |
| 双燕 · 原作 / 分路 / 相随 | 各 32 | 各 8,624 | 各 488 | 各 270 | 253 / 253 / 248 |

「燕阵」沿用五成员的「归雁」预算，「分飞」沿用「擦肩」预算。「双燕」三版相对 0.91 原作逐刻核验发射数、顺序和外观，A 位置不变，B 改变 158 刻的 4,592 个位置，C 改变 229 刻的 6,662 个位置。第 90–150 刻三版发射相同。这一段的实拍差异还包含随机寿命、之前留下的颗粒及渲染波动。

### 画面和告警

- 「燕阵」第 72 → 73 刻从整队分成两路，第 191 → 192 刻合队。第 120 刻正面可分辨左二右三，第 249 刻的近景能看到五只沿弧线展开。远景的单只翼尖较稀，保留原预算。另对照「分飞」60 → 61 和「合阵」126 → 127 的交接。
- 对照 924 张原版定格与 192 张光影定格。两个 16 秒近景影片各 320 帧，每段影片从 10 轮独立录制中各取连续 32 帧拼合，用于比较构图。性能只看实时回执。Edge 核对四种窗口宽度和定向跳转。归档重建核对 1,162 项，发行画廊装配核对 1,133 项。
- 「双燕」固定取样 156 条，原版定向另记 24 条。正面第 195 刻的近 3 刻混叠在原版和光影分别从 22.14%、23.48% 降至 B、C 均为 0%。侧面第 171 刻 C 的近 12 刻混叠反而从 2.39%、1.82% 升至 10.69%、8.32%。侧面第 33 刻，B 的原版短窗从 42.44% 降至 35.00%，长窗却从 46.14% 升至 70.99%。保留 10 条常规和 7 条定向余辉退步。旧「远航」的两项俯视回退继续记录在[校准台账](framing-0911.json)。
- 实拍 120 轮、46,400 刻，影片以外收包 500,748 个。原版实时 36 轮、14,400 刻，客户端最长帧 38.646 ms。燕阵侧面首采尾段第 364 刻出现 261.891 ms 收包间隔，首段服务端 G1 安全点重叠 216.687 ms。「燕阵」和「分飞」各做两次侧面复测，均未复现，最长间隔 67.519 ms。保留告警，不能据此断言已根治停顿。
- 原版「双燕」采集在第 7 轮定格后因内存提交余量不足安全中断，核对断点后继续剩余 5 轮定格和 12 轮实时采集。两个 JVM 的时钟独立保存，重启前后都核对数据包和计划。测试结束后环境还原，首段数据未被重试覆盖。

### 软件验收

- 引擎 882 项通过。测试覆盖切段两侧的成员身份、槽位固定、交叉和转向的取舍、原位还原、重复成员拒绝、画框边距以及新生和残留颗粒分开统计。九件工程通过 Schema 校验。两套 Rust 目标通过格式和 Clippy 检查。
- Python 465 项、Observer 248 项，另外执行 36 项独立 MCP 回归。在临时工程重放文档中的 28 个 MCP 请求，核对候选和预览。智能复测给出待拍时段、镜头与对照顺序，允许回读同版同机位的实拍统计。启动和测量游戏仍由 Observer 单独完成。
- 八个独立的 Java 1.21.8 测试世界共通过 880 项断言。Windows 和 Linux 的导出各覆盖 2,198 个文件，八个 ZIP 与实拍包逐字节一致。带课程的示例工程 61/61，工作区 20/20。
- Linux、Windows 各验证 18 项编排 MCP 操作，另单测队形与粒子到达造型的 Schema 隔离。Windows 用独立状态启动开发版程序，175% 缩放下工作区 2560 × 1516，窗口四边余量为左 191、上 34、右 192、下 35 像素。F8 可进入历史再返回，正常关闭。沿用现有安装目录，没有另打离线包。
- Studio 常规回归 489 项通过。离屏另跑启动页、「燕阵」「分飞」、选中分队的工作台和 960 × 640 下的「列弧」，合计 5 项。组件库的「装入组件」曾被新增的一行操作挤到可点区域外，改成主要操作靠前的自动换行布局。另存整组时同步改源成员、固定槽位和交会目标，装入时避开副本名称。最后的名称避让改动后复跑 17 项相关测试和 12 项创作、交会及分合测试，两组有交集。

## 0.92.1 / 0.93　双燕专项与墨境 · 剪水

### 从画布到原版包

[八件作品与步骤](../examples/SKIM93.md) · [运动事件](WAKE93.md) · [余辉检查](TRAIL921.md) · [原版与光影画廊](../dist/studies/skim93/gallery/index.html) · [实拍记录](OBSERVER93.md)

从 Studio 空白画布用鼠标与键盘事件重做八件作品，独立导出并重开，八份真源逐字节相同。另从空白手绘折翼「合羽」，在普通组件工具里建立两份关联副本、单独染色、拆队再合队，第 77 刻发出星芒。[手绘记录](../examples/practice/free93.txt)保留原始步骤。手绘稿单独验收，未混入八作实拍。

每件 320 刻。核对数据包中每刻发射数、反馈索引和总预算。反馈点已包含在总量内。

| 作品 | 单刻峰值 / 总量 / 存活上限 | 响应点 | 1.21.8 包字节 |
|---|---|---:|---:|
| 剪水 | 45 / 9,138 / 488 | 1,090 | 363,015 |
| 轻沾 | 12 / 2,016 / 114 | 104 | 145,591 |
| 触水 | 12 / 948 / 54 | 40 | 59,531 |
| 相遇 | 12 / 948 / 54 | 44 | 59,378 |
| 齐鸣 | 12 / 948 / 54 | 44 | 59,268 |
| 燕阵 · 原作 | 45 / 9,138 / 488 | 0 | 370,963 |
| 燕阵 · 错影 | 45 / 9,138 / 488 | 0 | 371,141 |
| 燕阵 · 掠波 | 45 / 9,138 / 488 | 505 | 368,353 |

「剪水」让五只燕子每隔 30 刻擦过水面，每次同时发水纹和水珠。「轻沾」保留两只燕子的错身和一次触水。「燕阵 · 原作」逐刻复用 0.92 成片。「错影」只移动 142 刻的 3,360 个发射位置。「掠波」只在错影上加两次触水和一次合队响应，合计替换 61 刻的 505 个位置。三件基础练习的每次申请都是 128 点，只有本体在发射且有可用点时才能兑现。

### 第 33 刻之后会发生什么

[双燕专项](trails-0921.json)重读 54 张历史侧面定格，以近 12 刻可见并集为共同分母，分别核对双方都新、一新一旧、双方都旧的贡献。另拍分路版及其[局部修正](../examples/practice/sy921.mcfx.json)共 56 张，其中 4 张是空场。只移动副本 19 刻的 278 个点。提案选用 Z 轴正向半格，拒绝把峰值推到第 37 刻的向下半格方案。

实拍第 33 刻原版混叠占比从 69.04% 降到 63.33%。光影占比从 65.10% 降到 58.37%，重叠像素却由 416 增至 443。第 41 刻光影从 5.52% 升至 9.91%。13 个非空时刻的均值，原版 19.24% → 18.64%，光影 19.46% → 19.70%。保留两个版本，避免把局部优化当作全片双端通过。第 52 刻后两版采样窗的发射输入相同，仍存在独立拍摄差异。实拍按原稿与修正稿各一轮记录。MCP 的三轮复测协议另有模拟回执测试。

### 实机检查

- 共 120 轮、46,400 刻，八作原版定格 924 张、光影 192 张。两端各 32 轮定格，原版另测 32 轮实时播放，每类 165,648 包。加双燕专项 34,496 包和两部影片 182,760 包。每部影片由 10 轮合成 320 帧。光影仅用于观感对照。
- 「剪水」第 132 刻近景能看见蓝色水纹与金色水珠。与「错影」同机位比较，「掠波」第 122 刻侧面反馈可见性提升。仍保留第 153 刻近景原版局部像素 90 → 88 的回退，以及 420 个含响应的窗口中 32 个在本体外没有读数的样本。事件兑现由报告、导出和收包交叉确认。
- [台账](playback-0930.json)保留光影兼容性和可用内存告警。原版实时收包最长 76.658 毫秒，客户端最长帧 21.127 毫秒，服务端最慢刻 24.163 毫秒。本轮未达额外复测阈值。0.92 的 261.891 毫秒停顿仍保留在[原始台账](playback-0920.json)。还原后核对主场地与运行设置。

### 回归与交付

- 引擎 895 项通过，单独复查运动事件、分合、交会与预算。十份工程通过 JSON Schema，覆盖八件作品、手绘稿和双燕局部修正。控制水位降低到航线之外时，两条反馈一起消失。移动挂点路径时，触发刻与触点跟随变化。另查一刻掠过球体、挂点局部变换、锁定修正不可移除、工程资产另名安装和反馈点排除。
- 八个独立 Java 1.21.8 世界共 896 项断言。最终 Linux、Windows 编译器各自重建八个包、2,183 个文件，压缩包逐字节一致。完整示例工程 61 项通过，工作区 20 项通过。
- 工程工具 484 项、Observer 248 项、独立 MCP 脚本 36 项通过。文档 34 个调用经真实标准输入输出复查。Windows 安装版另过 20 项 MCP。重点检查预览前拒绝复测、批准、还原、文件修订冲突、回执顺序和渲染环境。空场分母为零时不计为改善。占比下降而重叠像素增加时要求人工复核。
- Windows 以 168 DPI 启动，工作区 2,560 × 1,516，窗口距四边最少 34 像素。验证 F8、返回和退出。实机台账的 PowerShell 校验覆盖本轮与 0.92 留存记录。完整创作回放使用 Studio 的 egui 输入测试，实机画面来自单独运行的游戏客户端。
- Studio 常规 498 项通过。离屏单独跑启动画面、剪水、轻沾、运动事件工作台、余辉检查和 960 × 640 触水，共六项。初测小窗口中「层层传递」的上级菜单在新增分类后不易选中，调整列表行距后复查旧入口，再跑全套确认。窄窗里反馈半径标注向外侧排布，余辉四项贡献按两行显示。
