# 猫补灯 (CatLight)

一个开源的**补光相机** Android App：全屏或分屏补光色打亮面部 + 相机预览 + 拍照保存。
相机与 UI 由 Android 原生层实现，补光色板 / 渐变渲染 / 亮度曲线 / 延时与连拍状态机由
**零依赖 Rust 核心**（`catlight-core`）通过 JNI 提供。

- 最低支持 Android 10 (API 29)，目前构建目标 arm64-v8a
- 无第三方依赖：Rust 侧零 crate，Java 侧只用 Android SDK
- Clean-room 重实现：不包含任何原 App 的代码、图片、图标或资源

## 功能

- 11 个内置补光色卡 + 自定义 HSV 取色 + 收藏（去重，最多 12 个）
- 全屏 / 上下渐变 / 上下硬分屏三种补光模式（Rust 核心逐列渲染）
- 屏幕亮度跟随补光强度（`windowBrightness` 曲线）
- 前后摄切换、比例切换（1:1 / 4:3 / 16:9 / 全屏）、HD/SD、快门声开关
- 3/5/8 秒延时自拍 + 三连拍（Rust `shutter` 状态机驱动，600ms 间隔）
- 拍照方向所见即所得：JPEG 按 `cameraInfo.orientation` 旋转，前摄再做系统镜像补偿
- 可拖动预览卡（宽度 = 屏宽一半，对齐原版 ZoomManager 默认）
- 关于页：版本号、自动检查更新（拉取仓库根目录 `latest.json`）、GitHub 点赞、反馈问题

## 仓库结构

```
├── android-app/                 # Android 壳工程（纯 Java，无 Gradle）
│   ├── AndroidManifest.xml
│   ├── build.sh                 # 一键构建脚本（详见下文）
│   ├── res/                     # 资源
│   └── src/.../core/            # MainActivity + JNI 声明
├── rust-core/
│   ├── catlight-core/           # 零依赖 Rust 核心 crate（色板/补光/快门/滤镜/配置/FFI）
│   └── android-bridge/          # C JNI 胶水 + Kotlin 声明参考
└── tools/
    ├── ndk_extract.py           # 用 HTTP Range 从 NDK r27c zip 只抽取 ~70MB 最小子集
    ├── android_linker.py        # 过滤 cdylib 默认 version-script（否则隐藏 Java_* 符号）
    └── apk_add.py               # 向 aapt2 产物追加 classes.dex 与 .so
```

## 构建环境（Windows）

| 组件 | 说明 |
|---|---|
| JDK 25 | 修改 `build.sh` 里的 `JAVA_HOME` 即可用其它版本 |
| Android SDK | `cmdline-tools` + `platforms;android-35` + `build-tools;35.0.0`，放在 `tools/android-sdk/` |
| NDK r27c 子集 | `python tools/ndk_extract.py --extract`，从官方 zip 用 HTTP Range 只下载 ~70MB 到 `tools/ndk-sysroot/` |
| Rust | `rustup target add aarch64-linux-android`；链接器使用 Zig 0.13 cc（`tools/zig-windows-x86_64-0.13.0`） |
| Zig 0.13 | 解压到 `tools/zig-windows-x86_64-0.13.0`（或改 `build.sh` 的 `ZIG_DIR`） |

`jni.h` 不入库，构建时若缺失会自动从抽取好的 NDK sysroot 复制。

## 一键构建

```bash
cd android-app
bash build.sh          # 产出 CatLightCore-arm64.apk
adb install -r CatLightCore-arm64.apk
```

## Rust 核心单独测试

```bash
cd rust-core/catlight-core
cargo test
```

## 检查更新协议

仓库根目录放一个 `latest.json`：

```json
{ "latest": "0.2.2", "apk": "https://github.com/G291131988/catlight/releases/latest" }
```

App 内“检查更新”会拉取该文件做语义化版本比较（`1.2.10 > 1.2.9`），发现新版后跳转下载。

## Clean-room 说明

本项目在 clean-room 边界内重实现了一个补光相机类 App 的**观测行为**：
色值、默认尺寸、交互参数等作为功能性事实记录在 `rust-core/catlight-core/src/palette.rs` 等文件中。
仓库不含任何第三方 App 的代码、反编译产物、图片、图标、商标或 DRM/付费逻辑。

## License

[MIT](LICENSE)
