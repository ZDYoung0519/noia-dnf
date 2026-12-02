# 图集引用诊断页

本地浏览本次从内置预设筛出的 9 组搭配。诊断枚举各部位的全部图层引用，核对 `patch_main/dnfatlasbin_header.bytes`，输出 11 个未找到的逻辑地址及同编号已存在的图集。不是全客户端时装普查，也不把“索引未命中”视为“客户端绝对没有贴图”。

在仓库根目录运行：

```powershell
cargo run --locked -p noia-dnf-resources --example diagnose_presets -- 'E:/游戏客户端目录' tools/wardrobe-diagnostics/presets.json target/wardrobe-ui-investigation/missing-atlases
node tools/wardrobe-diagnostics/serve.cjs target/wardrobe-ui-investigation/missing-atlases
```

服务只监听 `127.0.0.1`，打印实际地址；可加第三个命令行参数指定端口。PNG 与报告仅输出到 `target`，不写入游戏目录。网页只读取导出结果，不触发整库资源解码。

部分预览使用 `rest` 第一帧，并卸下有失败引用的整个部位。详情同时显示两种预览、原始物品图标、物品 ID、脚本路径、全部图层地址及同编号图集；这些对照地址不自动作为替代关系使用。

进一步复查增加“保留可读取图层”的实验预览：仍使用原始图层顺序、裁剪与坐标，只忽略未命中的图层。网页可切换两种模式，并在详情中左右对比。此策略仅在诊断示例中实现，正式 app 仍严格报错；不能据首帧合成成功认定所有动作正确。检索边界和结论见 [FINDINGS.md](FINDINGS.md)。

`Wardrobe::appearance_references` 用于保留诊断所需的缺失引用；正常 `appearance` / `prepare_preview` 仍严格报错。后续需要核实客户端对可选图层、城镇图层及这些命名的处理，才能决定是否恢复相关预设。
