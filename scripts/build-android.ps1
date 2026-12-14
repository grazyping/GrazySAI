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
