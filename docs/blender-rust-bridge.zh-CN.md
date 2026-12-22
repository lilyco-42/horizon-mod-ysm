# Horizon ↔ Blender：角色动作应该复用哪一层？

**2026-12-22 · Linux x86_64 · Horizon 26.3 / SDK 0a875da · Blender 4.2.3 LTS 与 5.0.1**

**决策：保留 Horizon 客户端和现有的 Rust 绑定器，不重写 Blender，也不把 Linker 作为运行依赖。**
在游戏里播动作，用同一份 YSM 骨骼绑定。要在 Blender 中编辑实际玩出来的动作，记录求解后的关节矩阵。
要录制世界和镜头，复用 Studio。三者要共享时间基准，但保存的内容不同。

## 1. 已经有人做了哪些部分？

| 目标 | 能利用的现成方案 | 本次核实的边界 |
|---|---|---|
| 把 Minecraft 内容送进 Blender 制作、录制、渲染 | [Linker 1.0.29 发布记录和包清单](https://github.com/Linker-DEV-Team/linker-releases/releases/tag/beta.1.0.29) | 发布页的完整 Windows x64 Blender 5 插件和 NeoForge 1.21.1 JAR 摘要与所给两项一致。另有 Fabric / NeoForge 26.3 包。同一游戏版本不等于相同加载器。未安装插件，仅核对发布元数据。 |
| 在 Horizon 里用玩家姿态驱动 Blender 网格 | 本仓库 [绑定与动作选择](blender-retarget.md)，[Horizon 原生 SDK](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/reference/sdk.md) | 本地实际运行，不需要 Java 模组、Blender 后台进程或 Nacre。不是完整的 Blender 材质或约束求解器。 |
| 录世界、数据包、摄影机 | [已有 Replay GUI](https://github.com/lilyco-42/horizon-mod-replay/blob/6667353d01a52d30aed284a754f45411bf2fd5df/src/lib.rs) 调用 [Horizon Studio](https://github.com/horizon-rust/horizon/blob/0a875da91dbb0fdcb7ba8c42c11341aa229af51a/crates/horizon-client/src/game/runtime/replay.rs) | 直接调用 Studio 做过归档和跳转测试。没有另写一个录像器，也没有把 GUI 模组安装测试算进去。 |
| 保留每帧可编辑的自定义关节 | 在最终姿势产生后另写一条带时间戳的骨骼轨，再导入 Blender | 隔离研究版已实测。正式版不写姿势日志，没有新增自动录制、联网或数据上传。 |
| 离线重放固定渲染负载 | [render-capture / scene_replay](https://github.com/horizon-rust/horizon/blob/0a875da91dbb0fdcb7ba8c42c11341aa229af51a/docs/graphics.md#render-capture-and-replay) | 主要服务渲染对比，不提供可编辑骨架。与 `.mcpr` 也不是一种文件。 |

Linker 的发布说明提到时间轴、父级变换和水下视口。它们并不证明 Horizon 会识别当前玩家的游泳姿势，也不证明有返回该客户端的原生接口。
[官方发行仓库](https://github.com/Linker-DEV-Team/linker-releases)说明源仓库不公开。没有发现可直接引入的 Horizon 原生版或已验证的 Linux 回传桥。
若手头已有标准 Blender Action，可从这个边界接入；不假设 Linker 的内部动作可以直接导出为某种特定格式。

## 2. 三个实验，分别回答三个问题

### A. 为什么有 swim 字样，却没游起来？

[玩家主动画语义](https://github.com/YesSteveModel/YSM-Wiki-Issues/blob/main/docs/notes/wiki/%E5%8A%A8%E7%94%BB%E5%88%B6%E4%BD%9C/%E7%8E%A9%E5%AE%B6%E4%B8%BB%E5%8A%A8%E7%94%BB.md)区分了俯身游进和直立水中动作。
在本地雨倩动作源中，原 89 个命名动作没有这两项，旧槽位 29 的内容和 `fly` 重复。
另外，靠“眼睛进水”会把站立浸水判为游泳；启动时强制选择一个保持末帧的动作，也会一直遮住自动动作。

- 从[同一客户端实体](https://github.com/horizon-rust/horizon/blob/0a875da91dbb0fdcb7ba8c42c11341aa229af51a/crates/horizon-mod-vocab/src/host/entities.rs)读取眼高、眼部流体和水深。参见 [Horizon 流体状态](https://github.com/horizon-rust/horizon/blob/0a875da91dbb0fdcb7ba8c42c11341aa229af51a/crates/horizon-client/src/motion/fluids.rs)。实测直立眼高 1.62 格，冲刺游泳 0.40 格。干地低姿态不能单独触发游泳。
- [水中动作选择器](../src/ytree_engine/water.rs)优先保留原作同名动作。仅在缺失且有可用人形骨架时补动作。旧编号不变，测试源新增 #90、#91；另一动作源仍使用自带 #58、#59。动作编号不是全局常量。
- [共用采样器](../src/ytree_engine.rs)让面板、命令与自动动作读取同一组轨道。水线切换混合 0.16 s，平稳游动不再每帧低通过滤；手持物跟随手腕，主动使用仍可叠加。以状态进入为时间原点，不以任意世界时刻开始。
- 10 套本地动作源 × 两种水中状态：核验躯干方向、双手与双脚位移。两个新增动作分别有 15/15 条有效轨道绑定；这与 31 根目标骨、89 个原动作是三个不同口径。
- 原动作 **89/89 有绑定，54 个全轨匹配，1238/1493 条有效轨道匹配**。原样本共 2,059 帧。其余 255 条按轨道出现次数统计：专属道具 74、局部形变 45、衣装 40、表情 38、道具旋转 26、翅膀 22、特效 9、托盘 1；没有对应控制时不强行映射为人骨。没有对所有作者自定义模型承诺等效。

### B. Blender → Horizon：两个版本的导出器是否同拍？

[Blender 5.0 Python 变更](https://developer.blender.org/docs/release_notes/5.0/python_api/)影响旧 Action 接口。4.2 走旧式曲线，5.0 走实际骨架的 slot / channelbag。
逐条隔离 NLA 轨和 Action，不用其他物体的时间范围拉长本轨。具体命令见[导出说明](../tools/blender_steve/README.md)。

| 检查 | 实测 |
|---|---|
| 1.2 秒动作，目标采样率 12 Hz | 旧版 14/12 = 1.1667 秒，100 圈早约 3.33 秒。改为保留 14 个不重复样本，按 14/1.2 写回有效频率。 |
| 同一动作的 NLA 重复两遍 | 两个版本均保留 2.4 秒；即使同一 Action 另有 10 秒的道具 slot 也不串时长。 |
| 同一可编辑工程，20 Hz 导出 | 两个版本的 JSON 字节完全一致。31 骨、7,429 顶点、11,808 三角形。游泳 24 个样本，踩水 32 个样本。 |
| 交换 GLB | [glTF 动画与蒙皮](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html)保留闭环末键，因此有 25、33 个采样时刻。不是多出一个周期。 |
| 双重检查 | [Khronos 验证器](https://github.com/KhronosGroup/glTF-Validator)零错误零告警；animsmith 将两臂共 4 条旋转轨的 44 个键统一四元数符号，复查 0 错误、0 告警，保留 152 条常量轨提示。 |
| 姿势不是只看格式 | Rust 独立验算 `关节世界变换 × 逆绑定矩阵`，统一坐标轴和单位后比对 31 × (25 + 33) = **1,798** 组矩阵，最大元素绝对差 0.00003219，阈值 0.0001。 |

格式正确并不说明单位正确。早期一次 GLB 去掉了带缩放的骨架对象，格式检查通过，但第一帧根变换误差约 5.83。保留骨架空间后再逐键复验才通过。
[Blender glTF 导出说明](https://docs.blender.org/manual/en/5.0/addons/import_export/scene_gltf2.html)和 [NLA 多动作讨论](https://blender.stackexchange.com/questions/289366/blender-to-glb-how-do-i-setup-nla-for-multiple-animations)可作为排查入口。
正式游戏加载的是 `player_models/blender.json`，GLB 用于交换和独立验算，不是直接拖进模组的文件。

### C. Horizon → Blender：回放能否代替骨骼记录？

同场景并行验证，两条时间线**分别计时**，不是声称它们已帧锁定：

1. 在独立本地测试世界执行 `/studio record start WaterResearch`，游动后结束。归档通过 ZIP 校验，按[源格式](https://github.com/horizon-rust/horizon/blob/0a875da91dbb0fdcb7ba8c42c11341aa229af51a/crates/horizon-client/src/studio/mcpr.rs)检查出单调时间戳的 235 个包、5,131 ms。Studio 重新打开，暂停并跳至 1,800 ms 成功。归档只有 `metaData.json`、`recording.tmcpr` 和对应 CRC；本次没有独立的 31 骨编辑轨。
2. 隔离调试构建在本地头像完成 FK 之后、镜头预览变换之前，仅采样实际 `swim` 区间。132 个不等间隔的姿势跨 4.053 秒，间隔 25–85 ms。按真实时间写成 Blender 小数帧，而不是把每次绘制都当作 1/20 秒。
3. 关闭并重开新工程，用 Blender 4.2.3、5.0.1 分别在原时刻回读。每版 **4,092** 组关节矩阵，最大元素绝对差 **0.000013832**。这是角色局部姿态回读，不包含世界位置、摄影机、方块、音轨或光影。不能据此断言已兼容 Linker 或联机同步。

## 3. Rust 生态：选型与复用条件

首轮 15 组中英文关键词（含 `minecraft blender`、`skeletal animation language:Rust`、`motion retargeting language:Rust`、`gltf animation language:Rust`），去重 112 个仓库名。
这是检索池，不是 112 项实测。再核对关键仓库、发行记录、crate 清单、相关讨论和本地样例。日期按 UTC 记录。
下列适配度是**限定任务**的四项等权判断：许可适用、可在本机运行、近六个月有维护证据、无需改写角色语义即可通过该层样例。不是整体功能完成度。

| 候选 | 本次定位与判断 | 维护证据、许可 |
|---|---|---|
| [glam](https://docs.rs/glam/0.30.10/glam/) | **100% · 沿用**。运行时保留 0.30.10；刚性关键帧绕关节枢轴做球面插值，缩放/剪切保留仿射路径。不要只线性混合矩阵的 12 个数。 | [2026-12-19](https://github.com/bitshifter/glam-rs/commit/983cf1d4d) · MIT OR Apache-2.0 |
| [animsmith 0.14.1](https://github.com/mmannerm/animsmith/releases/tag/v0.14.1) | **100% · 仅用作离线动画检查**。源码关闭默认特性编译，通过上述 GLB 样例。它的通用骨架猜测只命中 3 个角色，不能代替重定向。 | [2026-12-18](https://github.com/mmannerm/animsmith/commit/e2497d077) · MIT OR Apache-2.0 |
| [gltf 1.4.1](https://docs.rs/gltf/1.4.1/gltf/) | **75% · 离线独立验算**。只开 names、utils，读取本地可信单皮肤 GLB，不加载外部图像或 URI。发布版较旧，未把主干修复假定为已发布。 | [2026-05-11](https://github.com/gltf-rs/gltf/commit/ef6d5021db) · MIT OR Apache-2.0 |
| [character-retargeting 0.1.0](https://docs.rs/character-retargeting/0.1.0/character_retargeting/) | **75% · 仅做 SOMA 动作适配实验**。纯 CPU，可处理休止姿态和脚部 IK，但不是 YAN2 读取器。当前只有初始提交，保留为候选。 | [2026-11-26](https://github.com/PartiiGames/character-retargeting/commit/e5d890d69d1d5e2db1422ddb8ecbb8499fa8eded) · (MIT OR Apache-2.0) AND Apache-2.0，有 [NOTICE](https://github.com/PartiiGames/character-retargeting/blob/main/NOTICE) |

**容易误判的大腿和小腿。** 在同一 GLB 上，Partii 默认猜为 Mixamo，得到 12/23 个 SOMA 角色，把 `LeftShin` 指向 `LeftLeg`，且找不到 Hips，无法初始化。
在 V3 中，Waist 是 Spine 和 Pelvis 的共同父级，不能只带动下半身。改为 `Hips → Waist`、`Chest → Body`、`Leg → Leg`、`Shin → LowerLeg` 后命中 16/23，关闭脚锁做合成输入验证。
平移时头和脚同移 1.62039 个骨架单位；只对左前臂施加 0.6 rad，读回左 0.59993、右 0。这个小实验验证层级和左右，不是 SOMA 全部动作认证。[上游命名规则](https://github.com/PartiiGames/character-retargeting/blob/e5d890d69d1d5e2db1422ddb8ecbb8499fa8eded/src/map.rs)

### 备选与暂不引入的原因

- [Horizon KeyframeAnimation](https://github.com/horizon-rust/horizon/blob/0a875da91dbb0fdcb7ba8c42c11341aa229af51a/crates/horizon-mod-vocab/src/client/keyframe_animation.rs) 适合 ModelPart 树；不能直接替代自定义加权网格的逆绑定、蒙皮、手持挂点和辅助骨。
- [ozz-animation-rs](https://github.com/SlimeYummy/ozz-animation-rs)（MPL-2.0）适合另有 Ozz 管线的采样与 IK；[bevy_animation_graph](https://github.com/mbrea-c/bevy_animation_graph)（MIT OR Apache-2.0）适合已有 Bevy ECS 的项目。当前没有足够收益再引入另一套运行时。[社区重定向案例](https://github.com/bevyengine/bevy/issues/15612)也提示同名并不等于同一休止空间。
- [VRMA](https://vrm.dev/en/vrma/) / [bevy_vrm](https://github.com/unavi-xyz/bevy_vrm) 可作为下一种标准人体动作来源，不承诺能自动映射发梢、裙摆和道具。[Armatra](https://github.com/Speed126/Armatra)（MIT）可参考其本地角色对应表和预览交互，未实测其 Windows 包。
- [blend](https://github.com/lukebitts/blend)（MIT）能读文件结构，不代表能复现 Blender 求值依赖图、约束和 NLA；因此仍让 Blender 负责烘焙。
- [fastnbt / fastanvil](https://github.com/owengage/fastnbt)（MIT OR Apache-2.0）适合地形与区块，不含最终人物关节。[MC World Exporter](https://github.com/Igrium/mc-world-export)（GPL-3.0）有 Java 录像到 Blender 的参考方案，未验证其可直接读取 Horizon 存档。不能把 `.mcpr` 改名成 `.replay` 当作转换。

## 4. 交付边界与下一步

本次落地的是选择器、绑定、同步时钟、原生动作插值与 Blender 导出回归。没有新增游戏运行时依赖。参考模型、第三方动作源和实验录像不进公开仓库。

后续如果要把调试实验做成正式录制功能，优先在现有 Studio 起停事件上同时记录一个带版本的本地姿势文件。保存与录像共用的时间原点、骨架指纹、采样时刻、根轨及关节局部变换；暂停、变速、跳转都用同一时钟，缺样本明确标记。先验收 60 秒往返、暂停与跳转误差不超过一个游戏刻，再考虑世界同步。不要默认采集或上传用户录像。
