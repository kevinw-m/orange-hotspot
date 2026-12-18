# 热橙（Orange Hotspot）

一个使用 Rust 编写的 Windows 10/11 桌面工具：把电脑网络通过系统移动热点分享给手机，并在本机管理连接设备、文件互传和无线配置。

项目仓库：[kevinw-m/orange-hotspot](https://github.com/kevinw-m/orange-hotspot)

本程序调用 Windows 官方 `NetworkOperatorTetheringManager`，不安装虚拟网卡驱动，不复制第三方产品代码或商标，也不提供校园网认证绕过、共享检测规避或套餐限制突破。

## 已实现功能

- **一键热点**：使用 Windows 移动热点启动、关闭和重启热点。
- **中文 WiFi 名与密码**：支持 1～32 字节 SSID、8～63 个 ASCII 字符的 WPA2 密码。
- **无线频段**：自动、2.4 GHz、5 GHz；仅当网卡与系统报告支持时才能选择。
- **连接设备**：显示 Windows 返回的设备 MAC、IPv4 和主机名，并支持本地备注。
- **防蹭网与智能限速**：为热点内私有 IPv4 设备写入当前会话的 Windows 防火墙、QoS 规则，需要逐次 UAC 授权。
- **文件互传**：手机浏览器扫码后上传、下载共享目录中的文件；支持多选上传、同名保留、大小限制和流式读写。
- **自动关闭开关**：可选择连续指定分钟没有设备连接时关闭热点；默认关闭。热点运行期间会暂时停用 Windows 自身的无连接自动关闭计时器，停止热点或退出应用时恢复，避免默认约 5 分钟的系统计时早于应用设置触发。
- **设置自动生效**：开关、主题和单选立即保存并应用，文本与数值修改停止输入约 450ms 后自动应用；设置页提供“恢复默认设置”，不再需要手动保存。

## 界面

原生 `egui/eframe` 界面包含五个工作区：

1. 热点概览：启停、SSID、密码显示/复制、连接数、上游网络。
2. 连接设备：设备备注、QoS 限速、禁止/允许联网。
3. 文件互传：随机令牌地址、二维码、共享目录、上传统计。
4. 功能设置：无线名称、密码、频段、自动关闭开关、热点自动开启和 Windows 登录后自启动。
5. 关于：项目地址、版本检查、Apache 2.0 许可证、第三方组件许可、日志目录和“退出应用”。

## 构建与运行

环境要求：

- Windows 10 2004 或更高版本、Windows 11
- 支持“移动热点”的无线网卡及较新驱动
- Rust stable 与 MSVC 或 MinGW-w64 链接器
- 本机实测工具链：`rustc 1.100.1`、GNU 工具链、MinGW-w64 GCC 16.2

```powershell
cargo build --release
.\target\release\orange-hotspot.exe
```

首次启动会由 Windows 防火墙说明热点/互传的网络访问权限。仅在“文件互传”页点击“开启互传”后，程序才会开始监听互传端口并请求添加精确到程序路径和 TCP 端口的入站规则。

调试与诊断：

```powershell
# 只读查询 WinRT 热点能力、运行状态和当前连接
cargo run -- --diagnose-hotspot

# 不访问 WinRT 的本地界面预览
cargo run -- --ui-preview

# 验证原生剪贴板写入（会临时覆盖剪贴板文本）
cargo run -- --clipboard-check

# 运行单元测试与 HTTP 路由测试
cargo test
```

### 自行打包 Windows 安装包

安装包使用 Inno Setup 6 构建。准备 Rust 工具链并安装 [Inno Setup 6](https://jrsoftware.org/isdl.php) 后，在项目根目录执行：

```powershell
cd E:\WIFI
.\installer\build-installer.ps1 -Rebuild
```

脚本会依次执行以下步骤：

1. 运行 `cargo build --release` 编译主程序。
2. 校验 `target\release\orange-hotspot.exe` 是 Windows x64 PE。
3. 自动查找 Inno Setup 的 `ISCC.exe`，调用 `installer\HotOrange.iss` 打包。
4. 输出安装包路径、文件大小和 SHA-256。

成品默认位于 `dist\HotOrange-Setup-x64-<版本号>.exe`。如果 PowerShell 执行策略阻止运行脚本，可以使用：

```powershell
powershell -ExecutionPolicy Bypass -File .\installer\build-installer.ps1 -Rebuild
```

如果主程序已经是最新 release，只需重新生成安装包，可以省略 `-Rebuild`：

```powershell
.\installer\build-installer.ps1
```

自动查找 `ISCC.exe` 失败时，可以显式指定 Inno Setup 编译器路径：

```powershell
.\installer\build-installer.ps1 -Rebuild `
  -IsccPath "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

发布新版本时，需要同时修改以下两处版本号：

- `Cargo.toml` 中的 `[package] version`，例如 `0.1.1`。
- `installer\HotOrange.iss` 中的 `#define MyAppVersion "0.1.1"`。

重新打包后，输出文件名会自动变为 `dist\HotOrange-Setup-x64-0.1.1.exe`。升级安装依赖 [HotOrange.iss](installer/HotOrange.iss) 中的 `AppId`，发布新版本时必须保持原值：

```ini
AppId={{D9AE9EF0-B373-4B4D-9615-B760A7F99534}
```

安装脚本会记录实际安装目录；后续覆盖升级或二次安装时自动沿用该目录并跳过目录选择页。首次安装仍可自定义目录。

查看安装包校验值：

```powershell
Get-FileHash .\dist\HotOrange-Setup-x64-0.1.0.exe -Algorithm SHA256
```

[build-installer.ps1](installer/build-installer.ps1) 只生成安装版。如需同时发布便携版，将 release 程序复制为对应文件名并同步更新 `dist\SHA256SUMS.txt` 与 `dist\README.md`：

```powershell
Copy-Item .\target\release\orange-hotspot.exe `
  .\dist\HotOrange-Portable-x64-0.1.0.exe -Force
Copy-Item .\LICENSE .\dist\LICENSE -Force
```

当前项目未配置代码签名证书；自行对外发布时，Windows 可能显示 SmartScreen 提示。

## 设计与代码结构

| 文件 | 职责 |
|---|---|
| `src/hotspot.rs` | 独立 MTA 线程、WinRT 移动热点启停与配置、设备快照 |
| `src/autostart.rs` | 当前用户 `HKCU\...\Run` 启动项写入与清理 |
| `src/tray.rs` | 系统托盘图标、单击恢复、退出菜单和托盘图标绘制 |
| `src/clipboard.rs` | Windows Unicode 剪贴板直接写入与诊断 |
| `src/updater.rs` | GitHub 最新 Release 重定向查询、版本比较和错误说明 |
| `src/guard.rs` | 同程序提权助手、参数白名单、防火墙与 QoS 当前会话规则 |
| `src/share.rs` | Axum 局域网服务、令牌校验、流式上传下载、文件名净化 |
| `src/web/share.html` | 手机端单页界面，无外部 CDN 或在线资源 |
| `src/platform.rs` | 通过 IP Helper 选择可用的 Wi-Fi Direct 私有 IPv4 |
| `src/storage.rs` | 原子配置写入、DPAPI 密码保护、设备备注 |
| `src/app.rs` | 原生桌面界面、后台事件聚合、状态保存 |

热点操作在专用 WinRT 线程执行；HTTP 服务使用独立 Tokio 运行时；UAC 策略操作串行执行。界面线程只读取事件通道，不阻塞于网络或管理员授权。

## 安全设计

- 互传页面只接受每次开启时生成的 28 字符随机令牌；关闭或刷新后旧地址立即失效。
- 上传文件名会移除路径分隔符、非法字符和 Windows 保留设备名，禁止通过下载路由访问目录外文件。
- 单个文件先流式写入隐藏临时文件，再重命名为最终名称；同名文件不会静默覆盖。
- 手机页面使用 DOM `textContent` 渲染文件名，不把文件名拼入 HTML；响应带 CSP、`nosniff`、`no-referrer` 与 `no-store`。
- 设备策略仅接受热点局域网私有 IPv4，速率限制为 64 kbps～1 Gbps，操作只写入 Windows `ActiveStore`，重启后自动清除。
- 密码使用 Windows DPAPI 的当前用户范围加密，不写入日志；日志只记录操作结果和错误。
- 开机启动只写当前用户的 `Run` 注册表项，不创建计划任务、不修改系统级启动项或注册表其他位置。
- `settings.json` 不序列化热点密码；旧版本遗留的明文字段会在新版本启动加载并保存设置时移除，密码继续由 DPAPI 密文文件提供。

## 已知边界

- **隐藏 SSID 不提供**：当前公开的 Windows 移动热点 WinRT 配置接口没有隐藏 SSID 属性，不能通过未公开注册表或驱动私有接口伪装支持。
- **设备禁止与限速是尽力而为**：Windows 官方移动热点通过系统网络转发，不同 Windows 版本、防火墙配置和网卡驱动对转发流量的 WFP/QoS 生效方式可能不同。需要确定性隔离时，请关闭热点、更换密码，或在系统中停止共享。
- **校园网共享限制**：电脑能打开认证页面不代表手机也能直接上网。802.1X、Portal、每终端认证、TTL/代理检测或运营商策略仍可能限制共享；程序不会绕过。
- **单物理无线网卡**：Windows 能否同时连接上游 WiFi 并发起热点取决于网卡驱动；使用有线或可用的第二无线网卡通常更稳定。
- **文件互传只在互传开启后监听**：关闭热点或互传后，手机端页面不可用。更改目录不会搬动已有文件。

## 验证状态

- 已通过 `cargo check`、`cargo test` 和 Windows debug/release 构建。
- 19 项单元测试通过，1 项会覆盖剪贴板的测试按设计忽略并由独立 `--clipboard-check` 验证；覆盖范围包括主题持久化、版本比较、浏览器地址白名单、DPAPI、配置不落盘明文、托盘图标、QoS 缺失策略、令牌鉴权与多文件上传。
- 本机只读 WinRT 诊断已识别当前移动热点、上游以太网、最大 8 台客户端和双频支持。
- 自动 UI 预览已检查热点概览、连接设备、文件互传、功能设置、关于五个页面的 1120×760 布局，并检查浅色与深色渲染。
- 更新检查通过请求公开仓库的 `releases/latest` 重定向完成；仓库需公开且至少发布一个正式 Release。当前 `kevinw-m/orange-hotspot` 地址若仍返回 404，界面会提示仓库不可访问或尚未发布 Release。
- 真实手机扫码、打印机/扫描器、实际 UAC 策略与真实设备限速仍需在目标环境验收。

## 许可

Apache License 2.0，详见 [LICENSE](LICENSE)。
