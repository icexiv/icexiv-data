#import "./_components/support/lib.not" as support;

# 格式支持总览

可用：所列能力有实现与验证。部分：存在解码或语义缺口。资料：没有公共解析接口。
点击格式名查看参考，展开卡片查看限制。

#support.catalog(r#"""
[
  {"title":"资源与表格","items":[
    {"name":"SqPack","status":"partial","route":"sqpack/","summary":"资源定位、提取与模型重建。","limit":"Win32 index/index2；type-2/3/4，含选组读取。短 volume 无法完整重建；主 index synonym 不解析。"},
    {"name":"EXH / EXD","status":"ready","route":"excel/","summary":"表结构、普通行、subrow 与类型化字段。","limit":"EXH v3 / EXD v2。列名需外部 schema；字符串保留原始字节，不解释 SeString。"}
  ]},
  {"title":"模型与装备","items":[
    {"name":"MDL","status":"ready","route":"mdl/","summary":"几何、LOD、骨表、shape 与材质引用。","limit":"Win32 v6。部分顶点语义与非空 Glass 缺实样本验证；不烘焙 shape 或蒙皮。"},
    {"name":"IMC","status":"ready","route":"imc/","summary":"模型 variant、部件及材质/VFX 字段。","limit":"保留原始动画字节与部件掩码；不执行动画或候选路径回退。"},
    {"name":"EQDP","status":"partial","route":"eqdp/","summary":"race/sex 的模型与材质可用位。","limit":"装备/配饰五槽稀疏表。完整材质回退语义缺证据。"},
    {"name":"EQP","status":"partial","route":"eqp/","summary":"装备显示参数与耳、尾、头发声明。","limit":"提供槽位来源和耦合字段；不计算完整组合显隐。"},
    {"name":"GMP","status":"ready","route":"eqp/","summary":"头盔 /visor 开关、平滑标志、三轴旋转角与标量速度参数。","limit":"限 Win32 稀疏 64 块（每块 160 槽）布局；尾 3 字节保留原值。"},
    {"name":"LVB / LGB","status":"partial","route":"lgb/","summary":"区域环境引用、外部图层组路径、环境范围和探针。","limit":"单 SCN1 或 LGP1，仅读顶层环境实例。"},
    {"name":"ENVB","status":"partial","route":"provenance/envb-layout/","summary":"ENVS v6 环境容器与轨道 0–14 类型化解码及周期插值权重。","limit":"不选择天气槽或执行运行态插值；未证实用途的轨道字节保留原值字段。"},
    {"name":"TERA","status":"ready","route":"lgb/","summary":"terrain.tera 地形板表、有符号网格坐标、负象限边界与 bgplate MDL 路径辅助。","limit":"Win32 版本 0x01000003；头尾部 40 字节元数据保留原始切片。"},
    {"name":"GZD / GGD","status":"ready","route":"provenance/grass/","summary":"grass_zone_data.gzd 区域草地/灌木表与分格 .ggd 26 字节实例解码。","limit":"支持 GZD >= 0x02000500 与 GGD 0x40/0x44/0x64 子块布局；保留未证实着色器用途的实例参数字节。"},
    {"name":"PCB","status":"ready","route":"lgb/","summary":"collision/list.pcb 区域分块目录与 v0/v1/v4 二叉树碰撞网格（含 6B/12B 三角面）。","limit":"保留三角面尾随材质/标志原字节；不解释碰撞材质行为表或执行物理步进。"},
    {"name":"SGB","status":"ready","route":"sgb/","summary":"家具实例、TRS 与模型/场景依赖。","limit":"限单 scene/group 家具布局；其他实例类型仅保留公共头。"}
  ]},
  {"title":"材质与纹理","items":[
    {"name":"MTRL","status":"ready","route":"mtrl/","summary":"材质参数、色表转换与双通道染色。","limit":"支持 Legacy 16 行与 Dawntrail 32 行。实际 544 字节 Legacy dye 材质缺样本验证；不执行 shader。"},
    {"name":"SHPK","status":"ready","route":"shpk/","summary":"Shader、资源绑定、keys、pass 元数据与纯数据语义 ID 常量表。","limit":"DX11 0d01/0e01。Hull/Domain 缺非空实样本；不执行 shader 或选择 permutation。"},
    {"name":"STM","status":"ready","route":"stm/","summary":"Legacy/Dawntrail 染色模板与 stain 查询。","limit":"提供 half/f32 输出；额外历史索引表示缺输入证据。"},
    {"name":"TEX","status":"partial","route":"tex/","summary":"2D、array、cube、volume 的 mip 解码。","limit":"整数、BC1–7 支持 RGBA8；七种非压缩浮点及 BC6H 支持非截断 RGBA32F。短 volume 可读完整 base mip，但不能补齐整文件；不支持 tiled/swizzled。"},
    {"name":"ATEX","status":"ready","route":"atex/","summary":"复用 TEX 的纹理解析与像素解码。","limit":"实样本含 cube/mip；float/array/volume 缺 ATEX 实样本验证。"},
    {"name":"AMB","status":"partial","route":"amb/","summary":"版本 1 的显式秒键、天空可见度、ID 目录、RGB 球谐系数与周期插值。","limit":"天气槽由调用方选择，返回原始通道值。"}
  ]},
  {"title":"骨架与动画","items":[
    {"name":"SKLB / Havok","status":"ready","route":"sklb/","summary":"骨名、父索引与本地 rest TRS。","limit":"SKLB 1110/1200/1300/1301、tagfile v3。其他版本不支持；辅助区语义不完整。"},
    {"name":"EST","status":"ready","route":"sklb/","summary":"面部、发型、头部与上衣额外骨架 (race, set) -> 模板 ID 映射表与 .sklb 路径辅助。","limit":"验证键升序与重复键一致性；不校验目标 .sklb 资源是否存在。"},
    {"name":"PHYB","status":"ready","route":"sklb/","summary":"角色骨骼碰撞体（胶囊/球/平面/椭球/三点平面）与链式弹簧物理定义。","limit":"Win32 版本 0x01000001 及空 12 字节哨兵；不执行物理求解。"},
    {"name":"PBD / EPBD","status":"partial","route":"pbd/","summary":"种族关系、骨矩阵、祖先路径与仿射数学。","limit":"矩阵可读，不等于完整变形规则已确认；source/target/bind 空间与 EPBD 选择规则缺证据。"},
    {"name":"CMP","status":"ready","route":"cmp/","summary":"外观色区、体型范围与百分比插值。","limit":"限八种族 human.cmp 布局；不计算姿态或 NPC 回退。"},
    {"name":"PAP","status":"partial","route":"pap/","summary":"动画 binding、轨道映射、spline 采样与骨架空间挂点。","limit":"Win32 0x00020001，transform spline 毫秒采样；不支持 float tracks，不组合 blendHint。"},
    {"name":"TMB","status":"partial","route":"tmb/","summary":"actor/track 引用、动画名、子时间线和特效命令。","limit":"C012 的目标、变换、颜色和可见性可读；条件轨道与命令生命周期由播放器处理。"}
  ]},
  {"title":"特效资产","items":[
    {"name":"AVFX","status":"ready","route":"avfx/","summary":"节点、曲线、纹理、内嵌几何与 Binder。","limit":"限六类节点及已验证的 31 种 Data 组合；不模拟特效或合成宿主姿态。"}
  ]}
]
"""#)

验证基准包括 Win32 `2026.10.06.0000.0000` 的格式样本，以及 `2026.11.03.0000.0000`
的动作时间线与 Binder 消费路径。支持以卡片所列能力为准，
不穷尽历史变体。GPU 渲染、角色装配与 VFX 模拟不在本次范围内。

[详细覆盖与缺口](requirements-coverage.md) · [来源与验证](provenance/README.md)
