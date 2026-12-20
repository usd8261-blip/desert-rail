# Only use game-client credentials. Android settings become part of the private test APK.
param(
    [string]$GameRoot = (Join-Path $PSScriptRoot '..\Builds\EOS\WindowsNoEditor'),
    [switch]$Android,
    [hashtable]$LocalFields,
    [switch]$Disable,
    [switch]$CheckOnly
)
$ErrorActionPreference = 'Stop'
if (!$Android -and !(Test-Path -LiteralPath (Join-Path $GameRoot 'DesertRail\Binaries\Win64\EOSSDK-Win64-Shipping.dll'))) {
    throw 'Expected an unpacked Windows Development build with EOS SDK.'
}
$dir = Join-Path $GameRoot 'DesertRail\Saved\Config\WindowsNoEditor'
$file = Join-Path $dir 'Engine.ini'
if ($Android) {
    $dir = Join-Path $PSScriptRoot '..\Config\Android'
    $file = Join-Path $dir 'AndroidEngine.ini'
}
$original = if (Test-Path -LiteralPath $file) { [IO.File]::ReadAllText($file) } else { '' }
$pattern = '(?ms)^; RailEOS begin\r?\n.*?^; RailEOS end\r?\n?'
$base = $original -replace $pattern,''
if ($Disable) {
    if ($base -eq $original) { throw 'No local RailEOS block found. No changes written.' }
    $output = $base
} else {
    if ($base -match '(?im)^\s*\[(OnlineSubsystem|OnlineSubsystemEOS|/Script/OnlineSubsystemEOS.EOSSettings|/Script/Engine.GameEngine)\]') {
        throw 'Pre-existing service configuration. No changes written.'
    }
    $fields = @('ClientId','ClientSecret','ProductId','SandboxId','DeploymentId','EncryptionKey')
    $values = foreach ($key in $fields) {
        if ($null -ne $LocalFields) {
            $value = $LocalFields[$key]
        } elseif ($key -in @('ClientSecret','EncryptionKey')) {
            $inputValue = Read-Host $key -AsSecureString
            $value = [Net.NetworkCredential]::new('', $inputValue).Password
        } else {
            $value = Read-Host $key
        }
        if (!$value -or $value -notmatch '^[A-Za-z0-9._+/~-]+\z' -or ($key -eq 'EncryptionKey' -and $value -notmatch '^[A-Fa-f0-9]{64}$')) {
            throw "Invalid $key. No changes written."
        }
        if ($Android -and $key -eq 'ClientId') {
            if ($value -notmatch '^[a-zA-Z0-9.-]+$') { throw 'Invalid Android client ID' }
            $scheme = 'eos.' + $value.ToLowerInvariant()
        }
        '{0}="{1}"' -f $key,$value
    }
    $output = $base.TrimEnd() + [Environment]::NewLine + @"
; RailEOS begin
[OnlineSubsystem]
DefaultPlatformService=EOS

[OnlineSubsystemEOS]
bEnabled=true

[/Script/OnlineSubsystemEOS.EOSSettings]
CacheDir=RailEOS
DefaultArtifactName=DesertRail
bUseEAS=false
bUseEOSConnect=true
bUseEOSSessions=true
bEnableOverlay=false
bEnableSocialOverlay=false
bShouldEnforceBeingLaunchedByEGS=false
Artifacts=(ArtifactName="DesertRail",$($values -join ','))

[/Script/Engine.GameEngine]
NetDriverDefinitions=(DefName="GameNetDriver",DriverClassName="/Script/OnlineSubsystemEOS.NetDriverEOS",DriverClassNameFallback="/Script/OnlineSubsystemUtils.IpNetDriver")
; RailEOS end
"@
    if ($Android) {
        $output = $output.Replace('bEnableOverlay=true','bEnableOverlay=false').Replace('bEnableSocialOverlay=true','bEnableSocialOverlay=false')
        $output = $output.Replace('bEnabled=true',"bEnabled=true`nRailLoginScheme=$scheme")
        $output = $output.Replace('NetDriverDefinitions=(', "!NetDriverDefinitions=ClearArray`n+NetDriverDefinitions=(")
    }
}
if ($CheckOnly) { Write-Output 'Settings validated locally. No online check or file changes.'; return }
[void][IO.Directory]::CreateDirectory($dir)
[IO.File]::WriteAllText($file,$output,[Text.UTF8Encoding]::new($false))
if ($Android) { Write-Output 'Rebuild the Android APK. Keep the local config and test APK private.' }
else { Write-Output 'Local settings updated. Restart the game. Do not share the Saved directory.' }
