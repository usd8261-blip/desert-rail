param(
    [string]$Source = "$PSScriptRoot\Builds\EOS\WindowsNoEditor",
    [string]$Engine = "$env:USERPROFILE\Epic Games\UE_4.27\Engine",
    [string]$VC = "$env:ProgramFiles\Microsoft Visual Studio\2022\Community\VC",
    [string]$VCSetup = "$env:ProgramFiles\Microsoft Visual Studio\2022\Community\VC\Redist\MSVC\14.44.35112\vc_redist.x64.exe"
)
$ErrorActionPreference = 'Stop'
$Source = (Resolve-Path -LiteralPath $Source).Path.TrimEnd('\')
$epicSetup = "$Engine\Extras\Redist\en-us\UE4PrereqSetup_x64.exe"
foreach ($setup in @($epicSetup, $VCSetup)) {
    $signature = Get-AuthenticodeSignature -LiteralPath $setup
    if ($signature.Status -ne 'Valid') {throw "Invalid signature on $setup"}
}
if (!(Test-Path -LiteralPath "$Source\DesertRail\Binaries\Win64\DesertRail.exe") -and
    !(Test-Path -LiteralPath "$Source\DesertRail\Binaries\Win64\DesertRail-Win64-Shipping.exe")) {throw 'Expected Win64 packaged game'}
$build = "$PSScriptRoot\Intermediate\FirstRun"
[void][IO.Directory]::CreateDirectory($build)
$icon = "$Engine\Build\Windows\Resources\Default.ico"
Copy-Item -LiteralPath $icon -Destination "$build\Launcher.ico"
Set-Content -LiteralPath "$build\FirstRun.rc" -Encoding ASCII -Value '101 ICON "Launcher.ico"'
& "$PSScriptRoot\Tools\Windows\CompileLauncher.cmd" $VC $build
if ($LASTEXITCODE) {throw 'Launcher build failed'}
# Fresh staging directory for every archive. Never copy player data or past logs.
$dest = "$PSScriptRoot\Builds\FirstRun\" + (Get-Date -Format 'yyyyMMdd-HHmmss')
$redist = "$dest\Engine\Extras\Redist\en-us"
[void][IO.Directory]::CreateDirectory($redist)
foreach ($subdir in @('Engine\Binaries','Engine\Content','DesertRail\Binaries','DesertRail\Content')) {
    $base = Join-Path $Source $subdir
    if (!(Test-Path -LiteralPath $base)) {continue}
    foreach ($file in Get-ChildItem -LiteralPath $base -File -Recurse) {
        if ($file.Extension -in @('.pdb','.log')) {continue}
        $target = Join-Path $dest $file.FullName.Substring($Source.Length+1)
        [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target))
        Copy-Item -LiteralPath $file.FullName -Destination $target
    }
}
Copy-Item -LiteralPath $VCSetup,$epicSetup -Destination $redist
Copy-Item -LiteralPath "$build\DesertRail.exe" -Destination $dest
$check = Start-Process -FilePath "$dest\DesertRail.exe" -ArgumentList '--rail-check-packages' -PassThru -Wait -WindowStyle Hidden
if ($check.ExitCode -ne 0) {throw "Launcher package verification failed ($($check.ExitCode)). Check the launcher and the pinned installers."}
$archive = "$PSScriptRoot\Builds\FirstRun\DesertRail-Win64.zip"
& tar.exe -a -cf $archive -C $dest DesertRail.exe DesertRail Engine
if ($LASTEXITCODE) {throw 'Archive creation failed'}
Write-Output $dest
Get-Item -LiteralPath $archive | Select-Object FullName,Length
