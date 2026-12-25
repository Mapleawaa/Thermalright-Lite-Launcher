param(
    [string]$Python = "python",
    [string]$MakeNSIS = "makensis.exe"
)
$ErrorActionPreference = "Stop"
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $buildRoot = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    cargo build --workspace --release --locked --target-dir $buildRoot
    if ($LASTEXITCODE) { throw "Cargo build failed" }
    New-Item -ItemType Directory -Force target/bundle,target/dist | Out-Null
    $files = @("LICENSE")
    foreach ($suffix in @("", "-Tray", "-CLI")) {
        $files += "$buildRoot/release/Thermalright-Lite-Launcher$suffix.exe"
    }
    Copy-Item -LiteralPath $files -Destination target/bundle/ -Force
    & $Python packaging/notices.py
    if ($LASTEXITCODE) { throw "Missing licenses" }
    $paths = @($files | ForEach-Object { Join-Path "target/bundle" (Split-Path $_ -Leaf) })
    $paths += "target/bundle/THIRD-PARTY-NOTICES.txt"
    $prefix = "target/dist/Thermalright-Lite-Launcher-0.2.1-x64"
    Compress-Archive -LiteralPath $paths -DestinationPath "$prefix-Portable.zip" -Force
    & $MakeNSIS /V2 packaging/installer.nsi
    if ($LASTEXITCODE) { throw "NSIS build failed" }
    Get-FileHash -Algorithm SHA256 -LiteralPath "$prefix-Setup.exe","$prefix-Portable.zip" |
        ForEach-Object { "$($_.Hash.ToLowerInvariant())  $(Split-Path $_.Path -Leaf)" } |
        Set-Content -Encoding ascii target/dist/SHA256SUMS.txt
} finally {
    Pop-Location
}
