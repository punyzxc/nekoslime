# Builds the game for players: a folder with NekoSlime.exe and everything it needs, and a zip next to it.
param(
    [string]$Out = (Join-Path $PSScriptRoot '../dist'),
    # Take the program that is already built.
    [switch]$NoBuild
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $root

$meta = cargo metadata --format-version 1 --no-deps | ConvertFrom-Json
$version = ($meta.packages | Where-Object name -EQ 'neko_app').version
if (-not $NoBuild) {
    # paths of this computer must not end up inside the program
    $home_ = $env:USERPROFILE
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        "--remap-path-prefix=$root=game"
        "--remap-path-prefix=$home_=home"
        '-Ctarget-feature=+crt-static'
    ) -join [char]0x1f
    # the library for safe connections is written in C and notes its own paths, the compiler cuts them off
    $sources = Join-Path ($env:CARGO_HOME ?? (Join-Path $home_ '.cargo')) 'registry\src\'
    $env:AWS_LC_SYS_CFLAGS = "/d1trimfile:$sources"
    try { cargo build --release --locked -p neko_app } finally { Remove-Item Env:CARGO_ENCODED_RUSTFLAGS, Env:AWS_LC_SYS_CFLAGS }
    if ($LASTEXITCODE) { throw 'The build failed' }
}

$exe = Join-Path $meta.target_directory 'release/NekoSlime.exe'
& (Join-Path $PSScriptRoot 'private.ps1') -Also $exe

$folder = Join-Path $Out 'NekoSlime'
if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
New-Item -ItemType Directory -Force $folder | Out-Null
Copy-Item $exe $folder
# the shader compiler for DirectX, a part of the Windows SDK that may be given on: the one inside Windows thinks for minutes
Copy-Item (Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/Redist/D3D/x64/dxcompiler.dll') $folder
Copy-Item (Join-Path $root 'assets') $folder -Recurse
& (Join-Path $PSScriptRoot 'licenses.ps1') -Out (Join-Path (Resolve-Path $folder) 'LICENSES.txt')
$zip = Join-Path $Out "NekoSlime-$version-windows.zip"
Compress-Archive $folder $zip -Force
$size = (Get-ChildItem $folder -Recurse -File | Measure-Object Length -Sum).Sum
'{0}: {1:N1} MB, zip {2:N1} MB' -f $folder, ($size / 1MB), ((Get-Item $zip).Length / 1MB)
