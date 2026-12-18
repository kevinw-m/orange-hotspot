param(
    [string]$IsccPath = "",
    [switch]$Rebuild
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Resolve-Iscc {
    param([string]$Requested)

    $candidates = @()
    if ($Requested) { $candidates += $Requested }
    $command = Get-Command iscc.exe -ErrorAction SilentlyContinue
    if ($command) { $candidates += $command.Source }
    $candidates += @(
        "${env:LOCALAPPDATA}\Programs\Inno Setup 6\ISCC.exe",
        "${env:LOCALAPPDATA}\Programs\Inno\ISCC.exe",
        "${env:ProgramFiles}\Inno Setup 6\ISCC.exe",
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
    )
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            return (Resolve-Path -LiteralPath $candidate).Path
        }
    }
    throw "未找到 Inno Setup 6 编译器 ISCC.exe。请安装 JRSoftware.InnoSetup 6，或传入 -IsccPath。"
}

function Assert-X64Pe {
    param([string]$Path)

    $bytes = [System.IO.File]::ReadAllBytes($Path)
    if ($bytes.Length -lt 64 -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) {
        throw "应用程序不是有效的 Windows PE 文件：$Path"
    }
    $peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
    if ($peOffset -lt 0 -or $peOffset + 6 -ge $bytes.Length) {
        throw "应用程序 PE 头无效：$Path"
    }
    if ($bytes[$peOffset] -ne 0x50 -or $bytes[$peOffset + 1] -ne 0x45) {
        throw "应用程序缺少 PE 签名：$Path"
    }
    $machine = [BitConverter]::ToUInt16($bytes, $peOffset + 4)
    if ($machine -ne 0x8664) {
        throw ("应用程序不是 x64 PE，Machine=0x{0:X4}" -f $machine)
    }
}

$projectRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$appExe = Join-Path $projectRoot "target\release\orange-hotspot.exe"
$issFile = Join-Path $PSScriptRoot "HotOrange.iss"
$distDir = Join-Path $projectRoot "dist"

if ($Rebuild -or -not (Test-Path -LiteralPath $appExe -PathType Leaf)) {
    Push-Location $projectRoot
    try {
        & cargo build --release
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release 失败，退出码 $LASTEXITCODE"
        }
    }
    finally {
        Pop-Location
    }
}

Assert-X64Pe $appExe
$iscc = Resolve-Iscc $IsccPath
New-Item -ItemType Directory -Path $distDir -Force | Out-Null

Write-Host "使用编译器：$iscc"
Write-Host "打包程序：$appExe"
& $iscc $issFile
if ($LASTEXITCODE -ne 0) {
    throw "Inno Setup 编译失败，退出码 $LASTEXITCODE"
}

$installer = Get-ChildItem -LiteralPath $distDir -Filter "HotOrange-Setup-x64-*.exe" |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1
if (-not $installer) {
    throw "安装包编译成功但未找到输出文件。"
}
$hash = (Get-FileHash -LiteralPath $installer.FullName -Algorithm SHA256).Hash
Write-Host ("安装包：{0}" -f $installer.FullName)
Write-Host ("大小：{0} 字节" -f $installer.Length)
Write-Host ("SHA-256：{0}" -f $hash)
