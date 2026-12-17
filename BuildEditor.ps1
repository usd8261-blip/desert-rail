$ErrorActionPreference = 'Stop'
$engine = Join-Path $env:USERPROFILE 'Epic Games\UE_4.27\Engine'
$sdk = Join-Path $PSScriptRoot 'Intermediate\SDKs'
$oldRoot = $env:UE_SDKS_ROOT
try {
    if (Test-Path "$sdk\HostWin64\Win64\Windows Kits\NETFXSDK\4.6.1\Include\um\mscoree.h") {
        $env:UE_SDKS_ROOT = $sdk
    }
    & "$engine\Binaries\DotNET\UnrealBuildTool.exe" DesertRailEditor Win64 Development "-Project=$PSScriptRoot\DesertRail.uproject" -NoHotReload -MaxParallelActions=3 -WaitMutex -2022
    if ($LASTEXITCODE) {throw "UE4 build failed ($LASTEXITCODE)"}
} finally {
    $env:UE_SDKS_ROOT = $oldRoot
}
