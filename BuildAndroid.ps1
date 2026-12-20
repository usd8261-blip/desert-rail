param([switch]$ReuseCook,[switch]$SkipCook,[switch]$Shipping)
$ErrorActionPreference = 'Stop'
$engine = "$env:USERPROFILE\Epic Games\UE_4.27\Engine"
$mobile = "$PSScriptRoot\Intermediate\Mobile"
$env:ANDROID_HOME = "$mobile\sdk"
$env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
$env:NDKROOT = "$mobile\android-ndk-r21e"
$env:NDK_ROOT = $env:NDKROOT
$env:JAVA_HOME = if (Test-Path "$mobile\eos-sdk.aar") { "$mobile\jdk11" } else { "$mobile\jdk8u514-b01" }
$env:GRADLE_USER_HOME = "$mobile\gradle-cache"
$env:Path = "$env:JAVA_HOME\bin;$env:ANDROID_HOME\platform-tools;$env:Path"
$env:UE_SDKS_ROOT = "$PSScriptRoot\Intermediate\SDKs"
$project = "$PSScriptRoot\DesertRail.uproject"
$configuration = if ($Shipping) {'Shipping'} else {'Development'}
$stem = if ($Shipping) {'DesertRail-Android-Shipping'} else {'DesertRail'}
$task = if ($Shipping) {':app:assembleRelease'} else {':app:assembleDebug'}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$profile = "$PSScriptRoot\Config\Android\AndroidEngine.ini"
$library = "$engine\Source\ThirdParty\EOSSDK\SDK\Bin\Android\libs\arm64-v8a\libEOSSDK.so"
$aar = "$mobile\eos-sdk.aar"
$hasAar = Test-Path -LiteralPath $aar
$portal = (Test-Path -LiteralPath $profile) -and ([IO.File]::ReadAllText($profile) -match '(?im)^DefaultPlatformService=EOS\s*$')
if ($portal) {
    $ini = [IO.File]::ReadAllText($profile)
    if ($ini -notmatch 'ClientId="([A-Za-z0-9.-]+)"') { throw 'Android EOS ClientId missing' }
    $scheme = 'eos.' + $Matches[1].ToLowerInvariant()
    if (($ini -split '\r?\n') -cnotcontains "RailLoginScheme=$scheme") {throw 'Invalid Android EOS return scheme'}
    if (!$hasAar) {throw 'Place the compatible Epic Android SDK in Intermediate/Mobile/eos-sdk.aar before enabling Account Portal.'}
}
if ($hasAar) {
    $archive = [IO.Compression.ZipFile]::OpenRead($aar)
    try {
        if (!$archive.GetEntry('classes.jar') -or !$archive.GetEntry('AndroidManifest.xml')) {throw 'Invalid Android EOS AAR'}
        $native = $archive.GetEntry('jni/arm64-v8a/libEOSSDK.so')
        if ($native) {
            $stream = $native.Open()
            try { $nativeHash = (Get-FileHash -InputStream $stream -Algorithm SHA256).Hash }
            finally { $stream.Dispose() }
            # Use both the Java and ARM64 halves of the downloaded SDK. UE4 still links
            # against the compatible 1.13.1 ABI. Never mix the Java and native runtimes.
            if ($nativeHash -ne (Get-FileHash -LiteralPath $library).Hash -and
                (Get-FileHash -LiteralPath $aar).Hash -ne 'A590286C47AC820086A94A680325955C4AEAF972DF7B1DFCD40EDD9E219AA883') {
                throw 'Unverified EOS AAR. Check ARM64 ABI compatibility before updating.'
            }
            $library = "$mobile\libEOSSDK.so"
            [IO.Compression.ZipFileExtensions]::ExtractToFile($native,$library,$true)
        } else {
            throw 'EOS AAR must contain the matching ARM64 library'
        }
    } finally { $archive.Dispose() }
}
foreach ($file in @("$env:ANDROID_HOME\licenses\android-sdk-license",
                    "$env:JAVA_HOME\bin\javac.exe","$env:NDKROOT\source.properties")) {
    if (!(Test-Path -LiteralPath $file)) { throw "Missing $file" }
}
$steps = @('-skipbuild','-skipcook')
if (!$ReuseCook) {
    & "$engine\Binaries\DotNET\UnrealBuildTool.exe" DesertRail Android $configuration "-Project=$project" -MaxParallelActions=3 -WaitMutex -2022 -skipdeploy
    if ($LASTEXITCODE) { throw 'ARM64 compilation failed' }
    if (!$SkipCook) { $steps = @('-skipbuild','-cook') }
}
# UE 4.27 installed builds may contain the SDK binaries without their Android packaging XML.
# Redirect only the missing entry in the generated Android receipt. Leave the engine untouched.
$receipt = "$PSScriptRoot\Binaries\Android\$stem.target"
$xml = "Source\ThirdParty\EOSSDK\EOSSDK_UPL.xml"
if ($hasAar -or !(Test-Path -LiteralPath "$engine\$xml")) {
    $local = "$PSScriptRoot\Tools\Android\EOSSDK_UPL.xml"
    foreach ($path in @($library,$local)) {
        if (!(Test-Path -LiteralPath $path)) { throw "Missing $path" }
    }
    $target = [IO.File]::ReadAllText($receipt) | ConvertFrom-Json
    $entry = @($target.AdditionalProperties | Where-Object {
        $_.Name -eq 'AndroidPlugin' -and ($_.Value -replace '/','\') -in @($xml,$local)
    })
    if ($entry.Count -ne 1) {throw 'Expected one EOS Android plugin in the build receipt. Recompile Android first.'}
    $entry[0].Value = $local
    [IO.File]::WriteAllText($receipt,($target | ConvertTo-Json -Depth 20),[Text.UTF8Encoding]::new($false))
}
$apk = "$PSScriptRoot\Builds\Android\Android_ETC2\$stem-arm64.apk"
if ($Shipping) { $steps += '-distribution' }
$uatLog = "$PSScriptRoot\Intermediate\AndroidPackage.log"
& "$engine\Build\BatchFiles\RunUAT.bat" BuildCookRun "-project=$project" -noP4 -nocompileeditor -installed -unattended -platform=Android -cookflavor=ETC2 "-clientconfig=$configuration" @steps -stage -pak -package -archive "-archivedirectory=$PSScriptRoot\Builds\Android" 2>&1 | Tee-Object -FilePath $uatLog
if ($LASTEXITCODE) {
    # UE4's subst drive can confuse Gradle incremental resource paths. Retry only
    # this known failure, using the same staged assets and the real project path.
    if (!(Select-String -LiteralPath $uatLog -SimpleMatch '!directory.isDirectory' -Quiet)) {
        throw "Android packaging failed ($LASTEXITCODE)"
    }
    Push-Location "$PSScriptRoot\Intermediate\Android\arm64\gradle"
    try {
        & "$mobile\gradle-6.1.1\bin\gradle.bat" --max-workers=3 -PCOMPILE_SDK_VERSION=30 $task
        if ($LASTEXITCODE) { throw 'Android Gradle retry failed' }
    } finally { Pop-Location }
    $apk = "$PSScriptRoot\Binaries\Android\$stem-arm64.apk"
}

# A missing native dependency makes the process exit before UE can display an error.
$package = [IO.Compression.ZipFile]::OpenRead($apk)
try {
    foreach ($so in @('libUE4.so','libEOSSDK.so','libc++_shared.so')) {
        $entry = $package.GetEntry("lib/arm64-v8a/$so")
        if (!$entry -or !$entry.Length) {throw "APK missing Android ARM64 dependency: $so"}
        if ($hasAar -and $so -eq 'libEOSSDK.so') {
            $stream = $entry.Open()
            try { $packagedHash = (Get-FileHash -InputStream $stream).Hash }
            finally { $stream.Dispose() }
            if ($packagedHash -ne $nativeHash) {throw 'APK has an unexpected EOS native runtime'}
        }
    }
} finally { $package.Dispose() }
& "$env:JAVA_HOME\bin\java.exe" -jar "$env:ANDROID_HOME\build-tools\29.0.2\lib\apksigner.jar" verify --verbose $apk
if ($LASTEXITCODE) {throw 'APK signature verification failed'}
if ($portal) {
    $aapt = "$env:ANDROID_HOME\build-tools\29.0.2\aapt.exe"
    $manifest = & $aapt dump xmltree $apk AndroidManifest.xml
    if (!($manifest -match 'com\.epicgames\.mobile\.eossdk\.EOSAuthHandlerActivity')) {throw 'Epic Android callback activity missing'}
    $resource = & $aapt dump --values resources $apk
    if (!($resource -cmatch [regex]::Escape($scheme))) {throw 'Epic Android login scheme missing in APK'}
    $privateApk = "$PSScriptRoot\Builds\Android\$stem-Private-EOS-arm64.apk"
    Copy-Item -LiteralPath $apk -Destination $privateApk
    $apk = $privateApk
}
Write-Output "Verified Android EOS package: $apk"
