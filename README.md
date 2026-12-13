# 链在一起 · 双人回顶助手

[下载 Windows x64 版 v1.1.0](https://github.com/Annnayaya/chainedtogether_plugin/releases/download/v1.1.0/ChainedReturn-1.1.0-win64.zip) · [发行说明与校验值](https://github.com/Annnayaya/chainedtogether_plugin/releases/tag/v1.1.0) · [使用说明](使用说明.md)

适用于 Steam 版《Chained Together》的本地双人新手模式。**任意一人长按手柄视图键 0.5 秒**，助手就会打开暂停菜单并选择「最高解锁点」。也可以改用同一只手柄的 **LB + RB**，或按键盘 **F8**。

解压后运行 `链在一起回顶助手.exe`，确认助手识别到两只手柄，再点「打开游戏」。在「本地多人游戏」中选择 **Beginner Mode**、**2** 名玩家，把第一玩家控制器设为 **Gamepad**。

![1.1.0 的峡谷背景和液态玻璃面板](assets/preview.png)

助手使用游戏自带的传送功能。只有游戏在前台且触发快捷键时，才会通过 Windows 本地文字识别查找菜单按钮。助手不保存或上传画面，不修改游戏文件、内存或存档。建议使用简体中文界面和无边框窗口。

## 构建

在本目录使用支持 Rust 2024 Edition 的近期稳定版 Rust 和 Windows x64 工具链。编译图标资源需要 Windows SDK 的 rc.exe 或 MinGW 的 windres 和 ar。应用使用 Windows 自带的 XInput、GDI 和 Windows.Media.Ocr。

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

默认输出为 `target/release/chained-return.exe`。发布版将这个单文件重命名为 `链在一起回顶助手.exe`。无需其他运行库文件或额外的 OCR 模型文件。

## 实现

- `src/input.rs` 读取四个 XInput 槽位。每个手柄独立判断长按，F8 在游戏处于前台时注册。切换窗口、断开、重连、长按和共享冷却由同一组状态处理。
- `src/game.rs` 检查前台窗口对应的游戏进程、客户区和鼠标位置，负责 Esc 和鼠标输入。
- `src/vision.rs` 只在触发时读取菜单所在区域，通过 Windows 本地 OCR 获取文字和边界。
- `src/action.rs` 核对按钮全文、邻近条目和相对位置，再次识别后才点击。已打开传送菜单时可直接查找目标。
- `src/ui.rs` 使用 eframe 和 egui 绘制中文窗口、快捷键选择和 Steam 启动入口。`src/main.rs` 协调单实例、界面和后台轮询。
- `src/glass.rs` 参考同一工作区「星空修改器」的玻璃材质，用同一张峡谷插画创建清晰和模糊两层纹理，在圆角边缘折射、叠加高光。`assets/canyon.png` 和构建时生成的锁链图标随 EXE 发布。

## 本机验证

在 Steam 游戏版本 1.11.5、简体中文、1920 × 1080、第一玩家 Gamepad、本地双人 Beginner Mode 独立测试局中，1.0 版经 F8 触发后识别并点击了「最高解锁点」，游戏关闭菜单并恢复分屏。1.1 沿用该回顶逻辑，另行验证了按键切换、帮助页、拖动、最小化和单实例恢复。测试从起点附近执行，未验证高空坠落后的实际高度变化。两只实体手柄未连接，手柄输入部分通过模拟按键状态测试。

单元测试覆盖两只手柄的独立计时、同按去重、冷却与松开、重连和焦点切换、肩键组合、F8、中文菜单实测位置、缩放布局及误识别拒绝。测试不启动游戏，不发送键盘或鼠标输入。
