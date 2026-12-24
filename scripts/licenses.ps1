# Writes down whose work is inside the program: every library with its licence, and every licence text once.
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

# cargo speaks UTF-8, and folders of people have names in every alphabet
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$meta = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json -AsHashtable
$used = $meta.resolve.nodes.id
$crates = $meta.packages | Where-Object { $_.source -and $_.id -in $used } | Sort-Object name, version
$texts = [ordered]@{}
$list = foreach ($crate in $crates) {
    $files = Get-ChildItem (Split-Path $crate.manifest_path) -File | Where-Object Name -Match '^(LICEN[SC]E|COPYING|NOTICE|UNLICENSE)'
    foreach ($file in $files) {
        $text = (Get-Content -Raw -Encoding utf8 $file).Trim()
        if (-not $texts.Contains($text)) { $texts[$text] = [Collections.Generic.List[string]]::new() }
        $texts[$text].Add("$($crate.name) $($crate.version)")
    }
    '{0} {1}: {2}' -f $crate.name, $crate.version, $crate.license
}
$body = @(
    'NekoSlime is built with these libraries. Thank you to everybody who made them!'
    'The font Neko Maru comes from Onest, see assets/fonts/neko-maru/OFL.txt. The installer and the updates are Velopack, MIT.'
    ''
    $list
    foreach ($text in $texts.Keys) { '', ('=' * 80), ($texts[$text] -join ', '), ('-' * 80), $text }
)
[IO.File]::WriteAllLines([IO.Path]::GetFullPath($Out, $PWD), [string[]]$body)
'{0} libraries, {1} texts' -f $crates.Count, $texts.Count
