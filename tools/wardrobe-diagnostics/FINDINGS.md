# 图集引用复查（2026-12-02）

## 已确认的资源事实

- 当前图集索引含 50214 条记录；14 个 dnfatlasbin 数据文件从起始到结尾均被索引记录连续覆盖，无重叠、无空隙。
- 从当前 catalog.bundle 解码并搜索 209806 个字符串键；11 个缺失名称的文件名主干均无命中。图集全目录同文件名搜索也无命中。
- 当前解压后的图集索引、脚本索引与之前保存的副本逐字节一致；物品脚本中的 hair_b / neck_a 声明确实存在，未将单纯的拼接猜测当成脚本证据。
- 本次搜索范围为当前安装目录、图集索引和 Addressables 目录。没有搜索未下载资源、其他机器或服务端；没有证明其他名称的纹理像素中不存在相同图案。

## 不能一概判为空图层

黄金魔界郡主的 mg_neck3701a.img 有 155 个帧记录，其中 65 个裁剪矩形超过 1×1；因此即使某层在休息时不可见，也不能推断所有动作都可以省略。同编号其他图集不能自动当作缺失层的替代。

## 可复查实验

9 组搭配均成功生成两种休息首帧：卸下整个问题部位；保留问题部位中可读取的 20 个图层、只跳过 11 个未命中图层。没有替换任何地址，也没有改变 app 的严格加载规则。实验成功只说明当前这些绘制指令可以合成，不证明客户端真实处理策略或全动作视觉完整性。

## 加载代码边界

磁盘 global-metadata.dat 仅有 8 字节，内容为 `T_T  T_T`。普通静态调查未恢复 DNF 图集加载函数；Unity SpriteAtlasManager 接口字符串不构成业务逻辑证据。没有启动游戏或附加进程。

## 文件身份与证据

- dnfatlasbin_header.bytes SHA256: `4f50d26d4c370cbd2c0a68e9cef027c1c7ef84b26bcbed15806a23db41fef147`
- catalog.bundle SHA256: `18567a71282e7a2ce985217601aa73ff6ddaac5359b636477dcc37c2ebc804a8`
- sh.bytes SHA256: `cb2b9fddad47597b885e3ca7eff879fb33ad979104f7af129827d42846c9dd13`

详细机器可读结果：

- `target/wardrobe-ui-investigation/missing-atlases/index-audit.json`
- `target/wardrobe-ui-investigation/missing-atlases/raw-layer-evidence.json`
- `target/wardrobe-ui-investigation/missing-atlases/report.json`
- `target/wardrobe-ui-investigation/loader-evidence/findings.md`

以上均为本地文件解析与静态检查结果，不是 REA 工具输出或运行观察。
