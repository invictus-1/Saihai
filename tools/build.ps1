# Builds dist\Saihai-Setup-<version>.exe. The setup and Saihai are the same program.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $root
try {
    # Keeps the name of whoever built it out of the exe, and builds in the C runtime a fresh Windows doesn't have.
    $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~", "--remap-path-prefix=$root=.", '-Ctarget-feature=+crt-static' -join [char]0x1f
    cargo build --release
    if ($LASTEXITCODE) { throw 'Saihai did not build.' }
    $exe = "$root\target\release\saihai.exe"
    $text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($exe))
    if ($text -match '(?i)vcruntime140|api-ms-win-crt') { throw 'saihai.exe needs the Visual C++ runtime.' }
    if ($text.Contains($env:USERPROFILE)) { throw "saihai.exe contains $env:USERPROFILE." }
    $version = (Select-String Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    New-Item -ItemType Directory -Force dist | Out-Null
    Copy-Item $exe "dist\Saihai-Setup-$version.exe"
    "Now sign dist\Saihai-Setup-$version.exe with the suite's key. Without that, Seikatsu refuses it."
    Get-Item "dist\Saihai-Setup-$version*"
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $null
    Pop-Location
}
