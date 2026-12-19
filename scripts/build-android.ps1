param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]] $CargoArgs
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } elseif ($env:ANDROID_SDK_ROOT) { $env:ANDROID_SDK_ROOT } else { throw 'ANDROID_HOME is required' }
$env:ANDROID_HOME = $sdk
$manifest = Join-Path $root 'Cargo.toml'
$lock = Join-Path $root 'Cargo.lock'
$manifestBackup = "$manifest.android-backup"
$lockBackup = "$lock.android-backup"
$code = 1
Copy-Item -LiteralPath $manifest -Destination $manifestBackup -Force
Copy-Item -LiteralPath $lock -Destination $lockBackup -Force
$text = [System.IO.File]::ReadAllText($manifest)
$versionMatch = [regex]::Match($text, '(?m)^version\s*=\s*"([^"]+)"')
if (!$versionMatch.Success) { throw 'version not found in Cargo.toml' }
$version = $versionMatch.Groups[1].Value
foreach ($patch in @(
    'winit = { path = "vendor/winit" }',
    'android-activity = { path = "vendor/android-activity" }',
    'egui-winit = { path = "vendor/egui-winit" }'
)) {
    $name = ($patch -split ' = ')[0]
    if ($text -notmatch ("(?m)^\s*" + [regex]::Escape($name) + "\s*=")) {
        $text = $text -replace '(?m)^(\[patch\.crates-io\][ \t]*\r?\n)', ("`$1" + $patch + "`r`n")
        [System.IO.File]::WriteAllText($manifest, $text, (New-Object System.Text.UTF8Encoding($false)))
    }
}
Push-Location $root
try {
    # 1. Native library: eframe/winit Android GameActivity backend.
    & cargo ndk -t arm64-v8a build -p paint-app --lib @CargoArgs
    if ($LASTEXITCODE -ne 0) { throw 'cargo ndk build failed' }
    $jni = Join-Path $root 'android/app/src/main/jniLibs/arm64-v8a'
    New-Item -ItemType Directory -Force $jni | Out-Null
    $profile = if ($CargoArgs -contains '--release') { 'release' } else { 'debug' }
    Copy-Item -Force (Join-Path $root "target/aarch64-linux-android/$profile/libgrazysai.so") $jni
    $cxx = Get-ChildItem (Join-Path $env:ANDROID_NDK_HOME 'toolchains/llvm/prebuilt') -Recurse -Filter 'libc++_shared.so' |
        Where-Object FullName -match 'aarch64-linux-android' | Select-Object -First 1
    if (!$cxx) { throw 'libc++_shared.so for aarch64 not found' }
    Copy-Item -Force $cxx.FullName $jni
    $strip = Get-ChildItem (Join-Path $env:ANDROID_NDK_HOME 'toolchains/llvm/prebuilt') -Recurse -Filter 'llvm-strip.exe' |
        Select-Object -First 1
    if ($strip) { & $strip.FullName --strip-debug (Join-Path $jni 'libgrazysai.so') }

    # 2. GameActivity APK (Java class + resources + GameActivity AAR).
    $env:ANDROID_SDK_ROOT = $sdk
    Push-Location (Join-Path $root 'android')
    try {
        & .\gradlew.bat clean assembleDebug --no-daemon
        if ($LASTEXITCODE -ne 0) { throw 'Gradle GameActivity build failed' }
    } finally {
        Pop-Location
    }
    $apk = Join-Path $root 'android/app/build/outputs/apk/debug/app-debug.apk'
    if (!(Test-Path -LiteralPath $apk)) { throw 'GameActivity APK not found' }
    New-Item -ItemType Directory -Force (Join-Path $root 'dist/android') | Out-Null
    Copy-Item -Force $apk (Join-Path $root "dist/android/GrazySAI-$version-android-arm64-debug.apk")
    $code = 0
} finally {
    Pop-Location
    if (Test-Path -LiteralPath $manifestBackup) { Move-Item -Force $manifestBackup $manifest }
    if (Test-Path -LiteralPath $lockBackup) { Move-Item -Force $lockBackup $lock }
}
exit $code
