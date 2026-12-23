# AVFX Binder 与武器宿主元数据证据

## 来源与许可

需求来自 xiv-companion 的 `docs/render-book/vfx-assets.not`：binder 的 BPID 与
实际 owner MDL ElementId / SKLB 关联。只读需求文档，不读取该项目解析代码或
本项目 legacy，不实现角色装配、GPU、运行时宿主选择或特效模拟。

对已使用的 Dalamud-VFXEditor commit `ed6b39dcca04225c15c404a35a46945119462015`
先重新获取根 LICENSE，确认为 MIT、Copyright 2021 Michael Kaminsky，再阅读：

- `VFXEditor/Formats/AvfxFormat/Binder/AvfxBinderProperties.cs` 截止构造方法之前
  的声明，包含字段、UI 成员及静态 BinderIds 名称字典；
- `Binder/AvfxBinderPropertiesName.cs` 全文，包含 Name 字符串的空负载与零填充读写；
- `Base/Enums.cs` 的 BinderRotation、BinderType、BindPoint、BindTargetPoint 声明。

源中的 BinderIds UI 字典确已见到，但不被复制为全局 ID→骨名或固定变换表，
也不作为运行时优先级的证据。Rust 使用独立的受检块视图和显式资源预算，
Python 用 struct 独立观察；没有复制、翻译或机械移植来源解析实现，不引入其
依赖，不宣称严格 clean-room。

## 属性块样本

Win32 安装 `2026.10.06.0000.0000`。基础六份与扩展二十份 AVFX 的 binder 属性
逐项对照共 40 槽：34 Start、4 Goal、1 First、1 Second。BPT/BPTP 组合包括
`0/0,0/1,0/3,1/0,1/2,1/3`。名字均为字面量 `null`，有零填充，不能据此把
所有非空 Name 视作缺省名称；空与缺少 Name 的区别另有受控回归。

`tools/verify_avfx_assets.py` 同时核对 `examples/validate_binder.rs` 的全部选择器、
名字节、延迟/更新/坐标参数、ring 标量、位置组边界。属性行哈希分别固定在
`tests/fixtures/avfx{,-variant}-observations.json`。没有属性槽的样本输出空列表，
不是创建默认 Start 或 Goal。

## 武器资源链

`tools/find_weapon_vfx.py` 在 base chara index 对 weapon roots w0101..w2901、
body 1..2000 的最多 58000 个命名候选作有界查找。检查 21 个候选，其中 20 个
IMC 可定位、3 个有非零 VFX ID，取得以下路径链的实际资源：

| Weapon / body | IMC 非零 subset | VfxId | AVFX 文件名 | Binder BPID |
| --- | --- | --- | --- | --- |
| w0101 / b0011 | 2 | 1 | vw0001.avfx | 5、3、4、4 |
| w0101 / b0019 | 2 | 2 | vw0002.avfx | 3 |
| w0101 / b0021 | 2 | 2 | vw0002.avfx | 4 |

完整路径和资源哈希位于 `tests/fixtures/weapon-binder-observations.json`。
例如第一条为 `chara/weapon/w0101/obj/body/b0011/b0011.imc` → 同 body 下
`vfx/eff/vw0001.avfx` 与 `model/w0101b0011.mdl`，骨架为
`chara/weapon/w0101/skeleton/base/b0001/skl_w0101b0001.sklb`。
候选命名通过 index 定位、资源头和字段关联逐项验证，不推广为所有武器领域、
主副件共享或路径回退的运行时规则。

三份 IMC 的全部记录分别与 Rust 输出比较，VfxId 1/2 的非零位置均为 subset 2。
AVFX / SKLB 的 type-2 解压与 MDL 的 type-3 全逻辑重建各有独立 Python 字节
对照。三份 MDL 合计 3733 顶点，完整 scalar/index 输出再与独立 MDL observer
比较；SKLB v1200 的完整骨架元数据和 rest TRS 也独立逐字段核对。

六个实际选择项均为 BPT=0、BPTP=3、Name=`null`。每个 BPID 都在实际 owner
MDL 中唯一匹配一条 ElementId，其父骨名又唯一匹配 animation container 所选
骨架的一条骨。匹配为 `n_hara`，对象 ID 3、bone index 1，所选骨架共两骨。
MDL 的 ID 3/4/5 是标识，不等于骨索引。ElementId 位移由每个 owner 原值输出；
没有根据 source UI 字典或其他模型的骨顺序重排。

该链是静态一致性证据，不证明客户端执行时一定采用这条候选、Name/BPID 的
优先级、Caster/Target 生命周期、曲线驱动或局部到世界矩阵的合成。

## 受控回归与复现

回归覆盖缺省槽、空 Name 与缺少 Name、字面量 null、CoUF=-1、负 BPID、
负零浮点、未知属性、重复字段/槽、非终止字符串、错误宽度、预算及 4096 次
确定性变异。未知目标值保持原整数，不被转为一个默认的已解析骨骼。

```sh
nix develop -c cargo build --features local --example local_sqpack --example validate_binder \
  --example validate_imc --example validate_mdl --example validate_skeleton
python tools/verify_weapon_binder.py /path/to/game/sqpack /tmp/opencode/weapon-binder-check
```

完整报告、提取文件与输出行写入新目录，不修改安装或将游戏内容放入仓库。


## DamageCircle 的模型输入

Win32 客户端 `2026.11.03.0000.0000` 的动作监听器 `0x14038c800` 遇到 `BPTP=2` 时转入 `0x14038cdb0`。飞石的目标虽然写有 `BPID=0`，这个分支使用场景对象的方向查询。普通 CharacterBase 绘制对象在 `0x1404328e0` 的 61 号点优先取 ElementId 29 的世界位置，其次取当前姿态的 `n_hara`，最后取绘制对象世界包围球中心。模型例程 `0x1402737c0` 把线段两端变换到每根骨骼的局部空间，使用 MDL 逐骨包围盒求最先进入的位置。这些数据分别来自 MDL 的 ElementId、骨名及包围盒表，世界变换由宿主当前姿态提供。武器、怪物和亚人绘制对象共用此入口。人形对象在 `0x140441250` 另按绘制对象状态选择入口。

原始资源指针由 `0x140322fb8` 写入 ModelResourceHandle +0x160，对应 MDL 第一组包围盒。后续三组各长 32 字节，`0x140323032` 写入的 +0x180 指向逐骨数组。骨映射的高 4 位选择附加骨架，低 12 位选择该骨架上的关节，缺失索引 0xffff 在 `0x14027388b` 使用单位矩阵。61 号查询通过 `0x140432f40 → 0x14025b0b0` 查找骨架的 EID 29。读取世界姿态后，再将两端变换到每个已装配的 MDL 的骨盒空间。

`0x14043d2b0` 合并各 MDL 第一组包围盒，将半轴乘 1.2，非零半轴向量长度不足 1 时归一化，再求外接球。`0x14043bd91` 与 `0x14043c071` 解析的缓存骨名均为 `n_hara`。`0x14043d980` 以该骨姿态与绑定矩阵变换球心，半径按三轴中最大长度缩放，结果至少为 1。骨缺失或最大轴长超过 1024 时，`0x14043dc70` 直接复制本地球。正常动态更新的四维球参数差平方须大于 0.09 才替换缓存。附加计算 `0x14042f0b0` 在默认构造状态直接返回，非默认模式的上下文来自宿主。

RTX 场景回归从 c0101 骨架独立的 EID 表取得 29 号点。穿着 e0141 的角色，两个方向的 C012 粒子在角色局部坐标 Z 上命中 0.19710016 与 −0.17215943。将根骨和入射点同时抬高 0.35 后，第一击的 Y 从 1.0432147 变为 1.3932147。另对真实 m0029 的单根关节施加位移，核对了装载时的原始逐骨盒和本帧骨矩阵。


## Camera Binder 的空距离和随机距离

同一 Win32 版本的 Camera 距离数据构造器 `0x140399420` 将主曲线和随机曲线都初始化为共享描述符 `0x142aa2778`，清除读法缓存；`0x140399450` 用文件中的 `Dst` 和 `DstR` 填充各自槽位。Common 构造器 `0x1403c0880` 按存在的起点、终点依次生成三个轴的 First 字节。Camera 的 Emitter 和 Timeline 构造器分别在 `0x1403c0d6a`、`0x1403c1357` 从随机标量描述符读出 First 并保留在实例 +0x2bc。更新 `0x1403c1715..0x1403c1732` 取绑定定义 +0x30 的距离对、实例 First 字节及两种年龄，按编译缓存索引调用标量读法。

直接运行当前客户端的距离描述符构造器、文件块编译器、First 与读法分派表，以 `[123456789,362436069,521288629,88675123]` 初始化本次随机流。空 `Data` 的 First 原始字节为 211，首次读取后共享缓存设为 4，年龄 0、1、1、30 的 float 位均为正零，只有构造时消耗一次 RNG。令主值为 2.5、振幅为 1.5、RanT=0 时，四次结果均为 `0x3fe9999a`，缓存为 3。令 RanT=4 时，四次结果依次为 `0x403a37da`、`0x40289649`、`0x403b9fdc`、`0x40204200`，末尾四字为 `[3701687786,458299110,2500872618,3633119408]`。两个所有者类型的 Rust 回归均比较了这些位值。真实资源 `vfx/monster/gimmick/eff/crystal_dorazonb_yamigt_t0m.avfx` 的 SHA-256 为 `d9ad1f7ec512170a88fcaf8d7bc0b723072f4d6125a147f25ffc753434d7b625`，Camera 的 `Data` 长度为 0。


`BCT` 在 `0x14039cfc9` 以低两位写入 Binder 属性字节 +0x26 的第 6、7 位。取样时 `0x1403bff3a` 将其作为独立坐标模式传给监听器。普通 C012 的 30 号点在四种模式下均返回原点号的矩阵。绘制对象标志 `0x100000` 启用时，`0x14038d100` 对 25、26、30 号点按模式 1、2 改选 42、46，位置再减去绘制对象 71 号点，加上游戏对象的逻辑位置。


## Linear 的系数和端点曲线

同一 Win32 版本的 Linear 更新入口 `0x1403c3bd0` 通过定义 +0x30 的标量对和实例 +0x364 的 First 字节求系数。`0x1403bfbc0` 依次读取起点与终点位置，主矩阵写入后，`0x1403c4084` 再次分派起点 XYZ 读取，结果通过缓存起点变换写入实例 +0x310。Common 先构造两个端点共六个 First 字节，随后双端构造器另构造系数的 First 字节。

受控原版调用使用空系数、起点 X 的 RanT=4、常数振幅 1.5、单位目标基底和与 Camera 对照相同的初始随机四字。构造所得起点/终点/系数 First 为 [0, −45, −82]、[−42, −99, 1]、−49。年龄 1、2、2 的主矩阵 X 与连接起点 X 分别为 (0x3df324f3, 0x3db610b6)、(0x3f820282, 0x3f181e18)、(0x3e957c95, 0x3fb29c73)，随机流末态为 [137866584, 395339113, 1301295572, 1728310821]。预览对相同输入逐位核对这六个位置值与末态。真实文件 `vfx/monster/m0354/eff/m0354sp02c0c.avfx` 的空系数样本 SHA-256 为 `0ce59c3dac1125c7108c16d69d14c915055d341b047d45190878410d9efc8824`，`vfx/monster/m0458/eff/m0458sp_01c0t.avfx` 的随机端点样本为 `b30a3ab72a6334268f43cdbea2b528804c48041476dde46d887baa43b85ce515`。

## Point 的旋转和 Camera 缩放标志

Point 所有者的两个构造入口 `0x1403c1cf0`、`0x1403c1fb0` 调用 `0x1403c22a0` 初始化。普通更新 `0x1403c2860` 计算 SpS 和起点 XYZ。写入主矩阵后，`0x1403c2c3f` 有符号扩展定义 +0x2b 的旋转字节，1 复制相机基底，2 和 3 分别执行平行和透视朝向。其余值直接转至 `0x1403c2d6c` 写 Document 位置。Camera 更新在 `0x1403c1a77`、`0x1403c1acf`、`0x1403c1b46` 检查定义 +0x2a 的 0x08、0x10、0x20，分别对应 bDSE、bATS、bIFY。Point 的更新与公用目标查询均不检查这三个掩码。

受控原版 Point 更新令 SpS 为 0.375、Pos 为空、输入年龄为 1、查询截止年龄为 0，保留已设的目标、主矩阵和辅助矩阵。枚举五种缩放组合（0、8、16、32、56）和五个旋转字节（0、4、127、128、255），25 次原版完整更新的主矩阵与辅助矩阵逐位一致，Document 位置均为 [5.125, 6.125, 10.125]。初始化函数在 `0x1403c2342` 先查询目标，成功后在 `0x1403c23c3` 调用普通更新。
