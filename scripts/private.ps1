# Looks for private words in everything git would publish, and in the files given as arguments (a built program).
# The words themselves stay on this computer: the account name, and one word per line in .git/info/private-words.
param([string[]]$Also = @())
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

$words = @($env:USERNAME, $env:USERPROFILE)
$list = '.git/info/private-words'
if (Test-Path $list) { $words += Get-Content -Encoding utf8 $list }
$words = $words | Where-Object { $_ -and $_.Trim().Length -gt 2 } | ForEach-Object Trim | Sort-Object -Unique
$pattern = [regex]::new((($words | ForEach-Object { [regex]::Escape($_) }) -join '|'), 'IgnoreCase, CultureInvariant')

# libraries written in C keep names in the old alphabet of this Windows
$old = [Text.Encoding]::GetEncoding([Globalization.CultureInfo]::CurrentCulture.TextInfo.ANSICodePage)
$files = @(git -c core.quotePath=false ls-files --cached --others --exclude-standard) + $Also | Where-Object { Test-Path $_ -PathType Leaf }
$found = foreach ($file in $files) {
    if ($pattern.IsMatch($file) -and $file -notin $Also) { "name of $file" }
    $bytes = [IO.File]::ReadAllBytes((Resolve-Path $file))
    foreach ($encoding in [Text.Encoding]::UTF8, [Text.Encoding]::Unicode, $old) {
        if ($pattern.IsMatch($encoding.GetString($bytes))) { $file; break }
    }
}
if ($found) { throw "Private words found in:`n$($found -join "`n")" }
"$($files.Count) files are clean"
