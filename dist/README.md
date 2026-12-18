# 热橙 0.1.0 · Windows x64

本目录提供两个版本，功能完全相同：

| 文件 | 类型 | 适用场景 |
|---|---|---|
| `HotOrange-Setup-x64-0.1.0.exe` | Windows x64 安装版 | 日常使用，提供开始菜单快捷方式、可选桌面快捷方式和标准卸载 |
| `HotOrange-Portable-x64-0.1.0.exe` | Windows x64 便携版 | 直接运行，不写入 Program Files 或 LocalAppData 程序目录 |

## 安装版

- 默认安装到 `%LOCALAPPDATA%\Programs\HotOrange`，当前用户安装，不需要管理员权限。
- 自动创建开始菜单快捷方式；桌面快捷方式为可选项。
- 可在 Windows“设置 → 应用”或“控制面板 → 程序和功能”中卸载。
- 卸载默认保留 `%APPDATA%\OrangeHotspot` 中的用户设置、加密密码、设备备注和共享文件，避免误删文件。
- 升级或二次安装会自动沿用已有安装目录，用户无需重新选择目录；已有用户数据保持不变。

## 便携版

- 下载后可直接运行。
- 配置与数据同样保存在 `%APPDATA%\OrangeHotspot`，与安装版共用。
- 便携版不会自动创建开始菜单、桌面快捷方式或卸载项。

## 系统要求

- 64 位 Windows 10 2004 或更高版本 / Windows 11
- 支持 Windows 移动热点的无线网卡及驱动

## 许可证

热橙项目采用 Apache License 2.0。完整文本见本目录的 `LICENSE`，也可在应用“关于 → 许可证”和安装向导许可页中查看。

## SHA-256

```text
74A8E0A682B842012A1A72B6F20638411F0DD0320E3DFB727F9705A0FB1F0219  HotOrange-Setup-x64-0.1.0.exe
5C5CBDF5855AB353418AB2DB613326FDA8680DECE11F95B52D33AC32BC21A263  HotOrange-Portable-x64-0.1.0.exe
```
