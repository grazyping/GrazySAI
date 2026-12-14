param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]] $CargoArgs
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
# vendor/winit нужен только Android: на время сборки добавляем patch в манифест,
# затем возвращаем Cargo.toml и Cargo.lock в исходное состояние.
$manifest = Join-Path $root 'Cargo.toml'
$lock = Join-Path $root 'Cargo.lock'
$manifestBackup = "$manifest.android-backup"
$backup = "$lock.android-backup"
$code = 1
Copy-Item -LiteralPath $manifest -Destination $manifestBackup -Force
Copy-Item -LiteralPath $lock -Destination $backup -Force
$text = [System.IO.File]::ReadAllText($manifest)
if ($text -notmatch 'winit\s*=\s*\{\s*path\s*=\s*"vendor/winit"') {
    $text = $text -replace '(?m)^(\[patch\.crates-io\][ \t]*\r?\n)', "`$1winit = { path = `"vendor/winit`" }`r`n"
    [System.IO.File]::WriteAllText($manifest, $text, (New-Object System.Text.UTF8Encoding($false)))
}
Push-Location $root
try {
    & cargo apk build -p paint-app --lib @CargoArgs
    $code = $LASTEXITCODE
    if ($code -eq 0) {
        # cargo-apk не компилирует Java. SafActivity нужен для результата SAF,
        # поэтому собираем его в classes.dex и добавляем в уже собранный APK.
        $sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } elseif ($env:ANDROID_SDK_ROOT) { $env:ANDROID_SDK_ROOT } else { throw 'ANDROID_HOME is required' }
        $platform = Get-ChildItem (Join-Path $sdk 'platforms') -Directory |
            Sort-Object Name | Select-Object -Last 1
        $androidJar = Join-Path $platform.FullName 'android.jar'
        $tools = Get-ChildItem (Join-Path $sdk 'build-tools') -Directory |
            Sort-Object Name | Select-Object -Last 1
        $javac = (Get-Command javac -ErrorAction Stop).Source
        $d8 = Join-Path $tools.FullName 'd8.bat'
        $zipalign = Join-Path $tools.FullName 'zipalign.exe'
        $apksigner = Join-Path $tools.FullName 'apksigner.bat'
        $javaSrc = Join-Path $root 'android/java/io/github/grazyping/grazysai/SafActivity.java'
        $javaOut = Join-Path $root 'target/saf-java'
        $dexDir = Join-Path $root 'target/saf-dex'
        Remove-Item -Recurse -Force $javaOut, $dexDir -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Force $javaOut, $dexDir | Out-Null
        & $javac -encoding UTF-8 -source 8 -target 8 -Xlint:-options -classpath $androidJar -d $javaOut $javaSrc
        if ($LASTEXITCODE -ne 0) { throw 'javac SafActivity failed' }
        & $d8 --release --lib $androidJar --output $dexDir (Join-Path $javaOut 'io/github/grazyping/grazysai/SafActivity.class')
        if ($LASTEXITCODE -ne 0) { throw 'd8 SafActivity failed' }
        $dex = Join-Path $dexDir 'classes.dex'
        if (!(Test-Path -LiteralPath $dex)) { throw 'classes.dex was not created' }

        $apk = Get-ChildItem (Join-Path $root 'target') -Recurse -Filter 'GrazySAI.apk' |
            Sort-Object LastWriteTime | Select-Object -Last 1 -ExpandProperty FullName
        if (!$apk) { throw 'GrazySAI.apk not found' }
        $work = Join-Path $root 'target/saf-apk'
        Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Force $work | Out-Null
        $unsigned = Join-Path $work 'unsigned.apk'
        $aligned = Join-Path $work 'aligned.apk'
        $signed = Join-Path $work 'signed.apk'
        Copy-Item -LiteralPath $apk -Destination $unsigned -Force
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = [System.IO.Compression.ZipFile]::Open($unsigned, 'Update')
        $old = $zip.GetEntry('classes.dex')
        if ($old) { $old.Delete() }
        $entry = $zip.CreateEntry('classes.dex', [System.IO.Compression.CompressionLevel]::Optimal)
        $out = $entry.Open()
        $bytes = [System.IO.File]::ReadAllBytes($dex)
        $out.Write($bytes, 0, $bytes.Length)
        $out.Dispose()
        $zip.Dispose()

        & $zipalign -f 4 $unsigned $aligned
        if ($LASTEXITCODE -ne 0) { throw 'zipalign failed' }
        $ks = Join-Path $sdk '.android-home/debug.keystore'
        & $apksigner sign --ks $ks --ks-pass pass:android --key-pass pass:android `
            --ks-key-alias androiddebugkey --out $signed $aligned
        if ($LASTEXITCODE -ne 0) { throw 'apksigner failed' }
        Copy-Item -LiteralPath $signed -Destination $apk -Force
    }
} finally {
    Pop-Location
    if (Test-Path -LiteralPath $manifestBackup) {
        Move-Item -LiteralPath $manifestBackup -Destination $manifest -Force
    }
    if (Test-Path -LiteralPath $backup) {
        Move-Item -LiteralPath $backup -Destination $lock -Force
    }
}
exit $code
