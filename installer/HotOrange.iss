#define MyAppName "热橙"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "kevinw-m"
#define MyAppURL "https://github.com/kevinw-m/orange-hotspot"
#define MyAppExeName "HotOrange.exe"

[Setup]
AppId={{D9AE9EF0-B373-4B4D-9615-B760A7F99534}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={localappdata}\Programs\HotOrange
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
DisableDirPage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=HotOrange-Setup-x64-{#MyAppVersion}
SetupIconFile=..\assets\app.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
LicenseFile=..\LICENSE
InfoBeforeFile=..\installer\INSTALL-NOTICE.txt
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
ChangesAssociations=no
UsePreviousAppDir=yes
SetupLogging=yes
VersionInfoVersion={#MyAppVersion}.0
VersionInfoProductName={#MyAppName}
VersionInfoDescription={#MyAppName} Windows x64 安装程序
VersionInfoCompany={#MyAppPublisher}

[Languages]
Name: "chinesesimp"; MessagesFile: "ChineseSimplified.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加任务："; Flags: unchecked

[Files]
Source: "..\target\release\orange-hotspot.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\kevinw-m\HotOrange"; ValueType: string; ValueName: "InstallDir"; ValueData: "{app}"; Flags: uninsdeletevalue uninsdeletekeyifempty

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "启动 {#MyAppName}"; Flags: nowait postinstall skipifsilent

[Code]
const
  AppRegistryKey = 'Software\kevinw-m\HotOrange';
  UninstallRegistryKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{D9AE9EF0-B373-4B4D-9615-B760A7F99534}_is1';
  // 必须与 src/platform.rs 中的单实例互斥量保持一致，托盘驻留时也会持有。
  AppInstanceMutex = 'Local\HotOrange.SingleInstance.D9AE9EF0-B373-4B4D-9615-B760A7F99534';
  DebugInstanceMutex = 'Local\HotOrange.SingleInstance.Debug.D9AE9EF0-B373-4B4D-9615-B760A7F99534';

var
  PreviousInstallDir: String;

/// 判断命令行是否显式指定了新的安装目录，显式参数优先于历史目录。
function HasExplicitDirParameter: Boolean;
var
  I: Integer;
  Parameter: String;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    Parameter := Uppercase(ParamStr(I));
    if Copy(Parameter, 1, 5) = '/DIR=' then
      Result := True;
  end;
end;

/// 校验记录中的目录仍是有效安装，避免已删除目录导致升级失败。
function IsExistingInstallDir(const Directory: String): Boolean;
var
  Normalized: String;
begin
  Normalized := RemoveBackslashUnlessRoot(Trim(Directory));
  Result := (Normalized <> '') and DirExists(Normalized) and
    FileExists(AddBackslash(Normalized) + '{#MyAppExeName}');
end;

/// 从当前应用记录或旧版 Inno 卸载记录读取有效安装目录。
function ReadRegistryInstallDir(const SubKey, ValueName: String): String;
var
  Value: String;
begin
  Result := '';
  if RegQueryStringValue(HKCU, SubKey, ValueName, Value) then
  begin
    Value := RemoveBackslashUnlessRoot(Trim(Value));
    if IsExistingInstallDir(Value) then
      Result := Value;
  end
  else if RegQueryStringValue(HKLM, SubKey, ValueName, Value) then
  begin
    Value := RemoveBackslashUnlessRoot(Trim(Value));
    if IsExistingInstallDir(Value) then
      Result := Value;
  end;
end;

/// 兼容没有卸载记录的旧版安装：从现存的桌面或开始菜单快捷方式反查目录。
function ReadShortcutInstallDir(const ShortcutPath: String): String;
var
  Shell: Variant;
  Shortcut: Variant;
  TargetDirectory: String;
begin
  Result := '';
  if not FileExists(ShortcutPath) then
    Exit;
  try
    Shell := CreateOleObject('WScript.Shell');
    Shortcut := Shell.CreateShortcut(ShortcutPath);
    TargetDirectory := ExtractFileDir(Shortcut.TargetPath);
    if IsExistingInstallDir(TargetDirectory) then
      Result := RemoveBackslashUnlessRoot(TargetDirectory);
  except
    Log('读取快捷方式目录失败：' + ShortcutPath);
  end;
end;

/// 按持久化记录、标准卸载记录、快捷方式的顺序寻找上次安装目录。
function DetectPreviousInstallDir: String;
begin
  Result := ReadRegistryInstallDir(AppRegistryKey, 'InstallDir');
  if Result <> '' then
    Exit;

  Result := ReadRegistryInstallDir(UninstallRegistryKey, 'InstallLocation');
  if Result <> '' then
    Exit;

  Result := ReadShortcutInstallDir(ExpandConstant('{userdesktop}\热橙.lnk'));
  if Result <> '' then
    Exit;
  Result := ReadShortcutInstallDir(ExpandConstant('{userprograms}\热橙.lnk'));
  if Result <> '' then
    Exit;
  Result := ReadShortcutInstallDir(ExpandConstant('{commondesktop}\热橙.lnk'));
  if Result <> '' then
    Exit;
  Result := ReadShortcutInstallDir(ExpandConstant('{commonprograms}\热橙.lnk'));
end;

/// 在向导创建前确定是否已有安装目录；有值时不再让用户重复选择。
function InitializeSetup: Boolean;
begin
  PreviousInstallDir := '';
  if not HasExplicitDirParameter then
    PreviousInstallDir := DetectPreviousInstallDir;

  if PreviousInstallDir <> '' then
    Log('检测到已有安装目录，将原目录升级：' + PreviousInstallDir)
  else
    Log('未检测到可沿用的安装目录。');
  Result := True;
end;

/// 将历史目录写入目标目录控件，确保实际文件与卸载信息都指向同一目录。
procedure InitializeWizard;
begin
  if PreviousInstallDir <> '' then
    WizardForm.DirEdit.Text := PreviousInstallDir;
end;

/// 已识别历史目录时隐藏目录选择页，仅首次安装或显式 /DIR= 时显示。
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpSelectDir) and (PreviousInstallDir <> '');
  if Result then
    Log('已沿用上次安装目录并跳过目录选择页：' + PreviousInstallDir);
end;

/// 检查发布版或调试版热橙是否仍在运行；互斥量在窗口隐藏到托盘时同样存在。
function IsHotOrangeRunning: Boolean;
begin
  Result := CheckForMutexes(AppInstanceMutex + ',' + DebugInstanceMutex);
end;

/// 卸载开始前要求用户完全退出热橙，关闭应用后可点击“重试”继续。
function InitializeUninstall: Boolean;
begin
  Result := True;
  if UninstallSilent and IsHotOrangeRunning then
  begin
    Log('静默卸载检测到热橙仍在运行，已中止卸载。');
    Result := False;
    Exit;
  end;
  while IsHotOrangeRunning do
  begin
    Log('卸载前检测到热橙仍在运行，等待用户关闭应用。');
    if MsgBox(
      '热橙正在运行，无法卸载。' + #13#10#13#10 +
      '请先完全退出热橙（包括系统托盘中的图标），然后点击“重试”继续卸载，或点击“取消”退出。',
      mbInformation,
      MB_RETRYCANCEL or MB_DEFBUTTON1 or MB_SETFOREGROUND
    ) <> IDRETRY then
    begin
      Log('用户取消卸载：热橙仍在运行。');
      Result := False;
      Exit;
    end;
  end;
  Log('卸载前应用运行检查通过。');
end;
