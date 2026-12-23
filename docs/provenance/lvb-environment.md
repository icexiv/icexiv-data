# LVB 环境引用的偏移基准

Windows 数据档案 `2026.11.03.0000.0000`，SqPack entry
`bg/ffxiv/est_e1/hou/e1h1/level/e1h1.lvb`。解包长度 1,086 字节，`LVB1`
头记录一个 `SCN1`。以下均为文件绝对位置和小端值。

- `SCN1` 数据基准是 `0x14`；General 相对偏移字段位于绝对位置 `0x1c`，值
  `0x40`，因此 General 始于 `0x54`。
- General `+8` 的环境列表相对偏移为 `0x60`；`+12` 的计数为 1。
  列表首条在 `0xb4`，四个 u32 值为 `329, 0, 6864785, 399`。
- 以 `0xb4` 为记录基准，329 与 399 分别指向 509 和 579。两处
  NUL 结尾串分别为 `bgcommon/env/global/ffxiv_genv/genv_est_e1/genv_e1_hou/genv_e1h1.envb`
  和 `bgcommon/env/sound/est_e3/e3_fld/sound_e3f1_coast.essb`。

以上是布局引用，不是客户端活动区域或天气权重。库的回归夹具由人工
构造，验证相对基准、两个资源类型的分离和坏偏移拒绝。

## 区域碰撞资源和图层选择

同版 Windows 包中，`TerritoryType` 的 EXH 有 46 列、固定区长 64 字节。列 1 是偏移 4 的字符串。行 132 给出 `ffxiv/fst_f1/twn/f1t1/level/f1t1`，客户端的 `bg/%s.lvb` 路径模板在 `0x14070d0df` 等调用点。LVB 的 SCN1 数据基准为文件位置 20，基准 +8 指向 General，General +4 指向以 General 为基准的地形目录字符串。基准 +20 和 +24 分别给出外部 LGB 路径表和计数，表内路径偏移相对表首。

`0x140725d41` 将 `/collision/list.pcb` 拼接到地形目录。`list.pcb` 的头与其后各条记录都长 32 字节。头首字为条目数；每条记录首字为区块号，随后的六个 f32 为世界空间包围盒。原版 `0x14206b8c6` 读取区块号，`0x14206b8d0` 使用 `%s/tr%04d.pcb` 构造文件名。行 132 的 173 条记录使用 815 到 2818 之间的稀疏编号。1,134 个含有效布局路径的区域行中，162 行的 LVB 地形目录为空，其余行共有 483 个不同目录，均有碰撞清单。最大的两份清单各含 1,024 块。

普通区域、未指定副本条件时，`0x140718d60` 按布局过滤键的升序寻找第一条匹配 TerritoryType 的记录。是否建立一个图层由 `0x140719550` 判断。在没有活动节庆的普通布局中，图层 +24 的 u16、+28 和 +32 的字节都须为零。没有选中过滤记录时通过。选中记录时，图层 +20 是带符号的相对偏移，指向操作和键列表。操作 0 通过、1 要求包含选中键、2 要求不包含。对 6 份实际背景 LGB、其各个过滤键及空键运行原版共 4,853 次，2,482 次通过。BG 实例 +56 的碰撞类型 1 使用 +52 的显式 PCB 路径。实际 `planmap.lgb` 也含这种实例。

行 128、130、132 各选 6 个地形区块和 6 个放置物的点。原版 `MeshPCB::Intersect 0x142070b10` 求出每条正面射线的最近高度。将这些命中交给 `0x14038cae0` 的普通及逻辑坐标两个分支，共 72 次检查射线与输出矩阵平移。例：行 132 的 `tr1420.pcb` 在 X/Z 为 −76.42045、301.17500 处给出 Y −26.00017，同城放置的 `f1t0_ia1_dsk2.pcb` 在 32.24100、109.27331 处给出 Y −18.10002。

字段名参考 FFXIVClientStructs 的 MIT 许可声明，固定版本 `7a01d7b1af981801f11367ee0c7e939bb9d9dc1a`；Lumina 的字段声明沿用家具 SGB 记录的 WTFPL-2.0 许可审查。偏移、路径、过滤及命中数值以上述安装包与可执行文件复核。[FFXIVClientStructs 的布局声明](https://github.com/aers/FFXIVClientStructs/blob/7a01d7b1af981801f11367ee0c7e939bb9d9dc1a/FFXIVClientStructs/FFXIV/Client/LayoutEngine/FileFormat.cs)
