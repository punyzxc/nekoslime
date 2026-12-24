# Makes everything a new version needs: the installer, the packages the game updates itself from, and the page on GitHub.
#   scripts/release.ps1             only builds, nothing leaves this computer
#   scripts/release.ps1 -Publish    also puts the version on GitHub; everybody who has the game gets it by the next evening
# The version is the one in Cargo.toml. The installer is made by Velopack: dotnet tool install -g vpk --version 1.2.161
param(
    [string]$Out = (Join-Path $PSScriptRoot '../dist'),
    # What is new, in the language of the players.
    [string]$Notes = (Join-Path $PSScriptRoot '../packaging/news.md'),
    # How to call Velopack, if it is not installed for everybody.
    [string[]]$Vpk = @('vpk'),
    [switch]$NoBuild,
    [switch]$Publish
)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$repo = 'https://github.com/punyzxc/nekoslime'
# the folder of the program has this name; the saves live in another one, `NekoSlime`, and survive when the game is removed
$id = 'Caliginous.NekoSlime'
$version = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).packages.Where({ $_.name -eq 'neko_app' })[0].version
$tag = "v$version"

function Invoke-Vpk { $all = $Vpk + $args; & $all[0] @($all | Select-Object -Skip 1); if ($LASTEXITCODE) { throw "vpk $($args[0]) failed" } }

if ($Publish) {
    if (git status --porcelain) { throw 'Commit everything first: a version must be made of what is in the repository' }
    git fetch -q origin main
    if ((git rev-parse HEAD) -ne (git rev-parse origin/main)) { throw 'Push first: this commit is not on GitHub' }
    if (gh release view $tag --json tagName 2>$null) { throw "$tag is published already, raise the version in Cargo.toml" }
}
if (-not $NoBuild) { & (Join-Path $PSScriptRoot 'package.ps1') -Out $Out }

$releases = Join-Path $Out 'releases'
New-Item -ItemType Directory -Force $releases | Out-Null
# with the previous version at hand the next one is a small download
if (gh release list --limit 1 --json tagName --jq '.[0].tagName') { Invoke-Vpk download github --repoUrl $repo --outputDir $releases }
Invoke-Vpk pack --runtime win-x64 --packId $id --packVersion $version --packDir (Join-Path $Out 'NekoSlime') --mainExe NekoSlime.exe `
    --packTitle NekoSlime --packAuthors Caliginous --icon packaging/icon.ico --splashImage packaging/splash.png --splashProgressColor '#FFC63F' `
    --releaseNotes $Notes --noPortable --outputDir $releases

# only the files of this version, and a list that knows only them
$new = Join-Path $Out "publish-$version"
if (Test-Path $new) { Remove-Item $new -Recurse -Force }
New-Item -ItemType Directory $new | Out-Null
$feed = Get-Content -Raw (Join-Path $releases 'releases.win.json') | ConvertFrom-Json
$feed.Assets = @($feed.Assets | Where-Object Version -EQ $version)
if (-not $feed.Assets) { throw "There is nothing about $version in the list" }
[IO.File]::WriteAllText((Join-Path (Resolve-Path $new) 'releases.win.json'), ($feed | ConvertTo-Json -Depth 9))
$feed.Assets | ForEach-Object { Copy-Item (Join-Path $releases $_.FileName) $new }
Copy-Item (Join-Path $releases "$id-win-Setup.exe") (Join-Path $new 'NekoSlime-Setup.exe')
$files = Get-ChildItem $new -File
& (Join-Path $PSScriptRoot 'private.ps1') -Also $files.FullName
$files | ForEach-Object { '{0,-46} {1,6:N1} MB' -f $_.Name, ($_.Length / 1MB) }

if ($Publish) {
    gh release create $tag $files.FullName --title "NekoSlime $version" --notes-file $Notes --target (git rev-parse HEAD)
    if ($LASTEXITCODE) { throw 'GitHub did not take the version' }
}
