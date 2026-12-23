#import "pele" as pele;

# LVB 场景和 LGB 环境实例

区域 LVB 描述场景的全局环境和图层组引用。外部 LGB 按层保存实例。
EnvSpace 定义局部区域，含环境参数、声音和探针绑定。EnvLocation
提供探针位置以及 [AMB](../amb/README.md) 和 [TEX](../tex/README.md)
路径。多个区域可以共用探针，关联键为实例 ID，位置距离不参与键匹配。

## LVB 引用

Win32 单 SCN1 布局中，文件头为 `LVB1`、文件字节数和块数，SCN1 位于
文件偏移 12。整数和 float32 为小端。下文偏移单位为字节，字符串以 NUL 结束。
SCN1 的数据原点在文件偏移 20。

- 数据原点 +8 的相对偏移指向 General。General +8 指向环境引用表，相对
  General 起点，+12 是记录数。每条 16 字节依次为 ENVB 路径偏移、布局索引、
  EnvLocation 实例 ID 和 ESSB 路径偏移。两条路径相对各自记录起点。
- 数据原点 +20 的相对偏移指向 LGB 路径偏移表，+24 为条目数。表内
  每项占四字节，所有字符串偏移都以表首为原点。

## LGB 图层组

图中单位为 bit，原点为文件起点。LGP1 固定头的 24 字节包含标签和大小字段。

#pele.diagram(r#"""
packet
0-31: "LGB1"
32-63: "File length: u32"
64-95: "Chunk count: u32"
96-127: "LGP1"
128-159: "Fixed header length: u32"
160-191: "Group ID: u32"
192-223: "Name offset: i32"
224-255: "Layer table offset: i32"
256-287: "Layer count: u32"
"""#)

组记录从文件偏移 20 开始。组和层的 +8、+12 分别表示相对记录起点的表偏移
和条目数。组内表定位层，层内表定位实例。表项为相对各自表首的 i32。
层的 +0 为层 ID，+16 为 active 字节，+24 为节庆 ID（u16）。
层筛选还涉及布局和其他条件，active 单独不能确定现场启用状态。

## 环境区域和探针

实例公共头与 [SGB](../sgb/README.md) 共用布局。+0 是类型，+4 是实例 ID，
+8 是名称偏移，+12、+24、+36 各有三个 float32，依次为平移、旋转和缩放。
EnvSpace 类型为 13，图中单位为 bit，原点是实例起点。

#pele.diagram(r#"""
packet
0-383: "Instance header"
384-415: "ENVB offset"
416-447: "Bound location ID"
448-479: "Shape"
480-487: "Capture flag"
488-495: "Priority"
496-511: "Unknown"
512-543: "Effective range: float32"
544-575: "Interpolation time"
576-639: "Audio fields"
640-671: "ESSB offset"
"""#)

形状码 1、2、3 分别对应椭球、长方体、圆柱体。+52 为绑定 ID，0 表示无显式绑定。
+60 是环境贴图拍摄点标志，+61 是优先级。+64 的有效范围和 +68 的插值时间
保留独立数值，单位及边界权重公式未定。EnvLocation 类型为 47，
+48 和 +52 分别为 AMB 和环境立方体 TEX 的偏移。两类实例的路径均相对实例起点。
