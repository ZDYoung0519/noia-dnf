# noia-dnf-resources

只读解析本地 DNF 经典版 Unity 客户端，为 Noia 试衣间和资源查询功能提供原生 Rust API。无需启动游戏、Node.js、Python、实验 JSON 或外部解码器进程。当前不支持传统 NPK 客户端，也不修改游戏资源。

## 已实现的流程

1. 从安装根目录、`DNFC_Data` 或 `aa` 目录打开资源集。
2. 解压 `sh.bytes` 和 `dnfatlasbin_header.bytes`，建立记录索引。脚本查找使用 UTF-16 路径哈希、长度和显式冲突表。
3. 按文件偏移读取 `*_u_p.bytes` 的单条 LZ4 记录；读取物品字典、本地化文本、职业定义和绘制规则。
4. 查询六个基础职业的时装、武器和图标，按职业、部位、名称或 ID 筛选。
5. 将时装和武器展开成完整绘制层。区分默认部位、明确空部位和指定物品；男女枪共享武器 ID 时使用各自绘制组。
6. 解析已支持的基础动作，将动作帧号关联到图集切片和角色偏移，输出 `PreparedAnimation`。
7. 直接读取 `catalog.bundle` 中的 Addressables 目录，解析 UnityFS / SerializedFile / Sprite / Texture2D，输出左上角原点、非预乘透明度的 RGBA8 像素。
8. 使用 `render_animation` 在后台合成整个动作，输出固定画布尺寸和逐帧 RGBA，供原生试衣间直接播放。

`PreparedAnimation` 包含帧时长、纹理地址、裁剪矩形、角色相对位置、图层顺序、混合模式和独立图层透明度。app 负责播放时钟、界面缩放、翻转和纹理上传。帧选择不执行磁盘读取。共享武器通过 `Item.supported_characters` 列出适用的职业外观组。

## 使用

在 app 中添加路径依赖：

```toml
noia-dnf-resources = { path = "crates/noia-dnf-resources" }
```

```rust,no_run
use noia_dnf_resources::{
    AvatarSlot, CharacterId, DnfResources, ItemId, ItemQuery,
    Outfit, SlotSelection,
};

fn load(client_root: &std::path::Path) -> noia_dnf_resources::Result<()> {
    let resources = DnfResources::open(client_root)?;
    let coats = resources.query_items(&ItemQuery {
        character: Some(CharacterId::Fighter),
        slot: Some(AvatarSlot::Coat),
        ..Default::default()
    });
    println!("{} 件上衣", coats.len());

    let mut outfit = Outfit::defaults(CharacterId::Fighter);
    outfit.set(AvatarSlot::Face, SlotSelection::Item(ItemId(1010020000)));
    outfit.set_weapon(Some(ItemId(1011110000)));

    let animation = resources.prepare_preview(&outfit, "stay")?;
    for command in &animation.frames[0].commands {
        let pixels = resources.decode_texture(&command.texture)?;
        // 在 app 中按 source_rect / destination / order / blend / opacity 绘制 pixels。
        println!("{}: {}×{}", command.layer, pixels.width, pixels.height);
    }
    // 或直接使用内置 CPU 合成，避免在各个 app 中重复实现图层混合。
    let rendered = resources.render_animation(&animation)?;
    println!("{} 帧，{}×{}", rendered.frames.len(), rendered.width, rendered.height);
    Ok(())
}
```

`DnfResources` 支持 `Send + Sync`，可通过 `Arc` 共享。打开数据集、准备动作和纹理解码是同步工作，应放在 app 后台任务中执行。UI 绘制回调只使用已准备好的数据。

当前物品目录在打开时解析一次；记录数据采用按偏移读取，不整体载入全部自定义资源块。Unity 层最多缓存一个压缩 Bundle 及其对象元数据，纹理流只解压所需范围覆盖的数据块；公共接口另外提供默认 64 MiB 的 RGBA LRU 缓存，可通过 `OpenOptions` 调整。调用者持有的 `Arc<Texture>` 不计入缓存容量。单压缩 Bundle、单数据块和单次读取上限 512 MiB，整包解压后可超过此大小，单自定义记录 64 MiB，单纹理上限 16M 像素。

缓存只属于当前打开的数据集，没有跨进程持久化索引。客户端更新后应销毁句柄并重新打开；不承诺在游戏更新器同时替换文件时维持一致快照。

## 可运行示例

从仓库根目录执行：

```powershell
cargo run -p noia-dnf-resources --example inspect_archive -- 'E:/游戏目录'

cargo run -p noia-dnf-resources --example export_preview -- `
  'E:/游戏目录' 'target/resources-preview' fighter stay '1010020000' 1011110000
```

导出目录包含：

- `animation.json`：来源、穿戴、全部帧绘制指令、纹理映射和动作检查结果。
- `textures/*.png`：这个动作实际引用的贴图。
- `first-frame.png`：示例 CPU 合成器绘制的首帧。

第二个示例的可选参数依次为职业、动作、逗号分隔的时装 ID、武器 ID。职业使用 `swordman`、`fighter`、`gunner`、`mage`、`priest`、`atgunner`。PNG 编码仅用于导出检查，原生 app 直接使用 `render_animation` 返回的内存像素，不需要先生成 PNG。

内置 CPU 合成器支持整数裁剪与位移、普通透明混合和加算混合，保留例如半透明脸饰的图层透明度。整个动作使用统一边界以免播放时跳动；当前拒绝缩放或小数矩形，限制画布到 8192 像素、输出帧总量到 128 MiB。

## 当前格式范围与诊断

- 当前客户端的 Unity 2022.3 布局、UnityFS 7/8、SerializedFile 22；RGBA32 / BC7。部分包将引擎版本字符串清为 `0.0.0`，此时仍检查容器与对象格式版本。支持 Bundle 的原始块、LZ4 和 LZMA。
- 图集版本 1。试衣间当前接受单页、比例 1 的图集；其他布局明确拒绝，不猜测页面。
- Sprite 图标支持本包内纹理引用以及已验证的 SpriteAtlas 矩形切片，通过 render-data key 定位原图并转换上下原点；外部纹理、旋转、裁边偏移或缩放仍返回不支持。目录同时索引 `sprite/` 和 UI PNG 地址，`UnityAssets::addresses()` 只遍历地址，不解码贴图。
- ANI 读取 IMAGE、IMAGE POS、DELAY，并支持当前样本中 PLAY SOUND、ADDITIONAL TAG 的变长字段及 SET FLAG。只还原视觉帧，不执行声音和游戏状态事件；其他视觉属性仍明确返回不支持。`prepare_preview` 的 `attack` / `damage` 可按编号拼接攻击／受击分段。
- 动作时长照读。男枪攻击为 3 + 7 = 10 帧，第 3、10 帧原始时长都是 10,000 ms；女枪为 3 + 6 = 9 帧，也有长停留。app 的自动预览将 ≥10,000 ms 的停留按 150 ms 播放，逐帧索引、资源层时长及导出数据不变；不模拟战斗状态机。
- 物品名称、图标和外观字段已支持；不是完整装备属性/技能数据库。名称缺失保留 `None`。
- 启动时使用三个已识别的脚本哈希键读取物品字典、本地化和绘制规则，且检查记录结构。尚未恢复这些键的所有原始逻辑路径；其他版本可能需要新适配器。
- 基础装扮由当前客户端的基础名称/编号规则推断，`Character.default_policy` 明确说明。女魔法师默认只穿头发、上衣、下装、鞋子、皮肤，其余饰品由用户选择；缺失的鬼剑士基础帽子不猜测替换为其他帽子。
- 身体在预览中先绘制（order 0），这是显式预览策略。`AppearanceLayer.raw_priority` 对身体为 `None`，对其他物品保留原始值。它不宣称恢复了游戏完整的排序算法。
- `Item.icon` 保留物品原始图标字段。`icon_reference` / `decode_icon` 为已识别的基础发型、上衣、下装、鞋子、皮肤补查对应的 `…0001` 初始装扮记录，要求职业、部位及基础外观图集交集匹配，并返回 `IconReference.source_item` 标明来源。男枪基础记录本身已有图标；女枪不套用这条规则。未知图标仍返回 `None`，例如圣职者基础脸部不会误用相邻耳饰的图标。克隆等未知外观结构明确返回不支持。
- `validate_outfit` 检查已支持动作的索引、矩形及纹理地址，并单独列出不支持动作；不等于所有贴图均已解码，也不代表视觉已与游戏逐帧一致。

## 验证

```powershell
cargo test -p noia-dnf-resources --locked

# 需要本机安装客户端，默认不会在普通测试或 CI 中读取游戏文件。
$env:DNFC_CLIENT = 'E:/游戏目录'
cargo test -p noia-dnf-resources --locked -- --ignored --nocapture
```

单元测试使用合成数据检查截断、非法长度、越界、压缩错误和不支持格式。真实客户端测试验证目录、图标/纹理、六职业基础动作及脸部/武器组合。测试不包含或上传客户端资源。

app 使用显式的 `prepare_available_preview` 预览策略：仅跳过索引未命中的图集，保留同物品其他可读取图层，未命中地址保留在 `PreparedAnimation.diagnostics`；损坏图集、缺少动作帧或贴图仍返回错误。原有 `prepare_preview` 与 `validate_outfit` 保持严格校验。画廊只绘制 `rest` 首帧，每页 8 套，app 层提供有界内存和 PNG 缓存。85 组预设包含此前未命中的 9 组，不代表已恢复官方套装关系或客户端的容错逻辑；商城搭配及命名证据仍保存在 `src/features/wardrobe/presets.json`。

## 模块边界

| 模块 | 职责 |
| --- | --- |
| `binary` / `compression` | 有边界检查的读取和解压 |
| `archive` | 自定义脚本与图集索引、记录读取 |
| `unity` | Addressables、Bundle、Unity 对象及纹理解码 |
| `wardrobe` | 物品、职业、部位、外观、动作和绘制指令 |
| `client` | 公共入口、查询、预览校验和纹理缓存 |
| `render` | 稳定画布、RGBA 动作合成和透明度混合 |

后续优先补充完整 ANI 结构解析、可靠的基础装扮配置来源、更多图集/Sprite 变体，以及 app 的 GPU 渲染适配。补丁写回不属于当前 crate 的实现范围。
