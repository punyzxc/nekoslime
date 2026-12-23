# Everything that must be true before a push: format, lints, tests, nothing private in the files.
# -Pure leaves out the game itself and checks only the crates without the engine (fast).
param([switch]$Pure)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

function Invoke-Step([string]$Name, [scriptblock]$Run) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    & $Run
    if ($LASTEXITCODE) { throw "$Name failed" }
    '{0,-8} ok  {1:N1} s' -f $Name, $watch.Elapsed.TotalSeconds
}

$scope = @(if ($Pure) { '--workspace', '--exclude', 'neko_app' } else { '--workspace' })
Invoke-Step 'format' { cargo fmt --all --check }
Invoke-Step 'clippy' { cargo clippy --quiet @scope --all-targets -- -D warnings }
Invoke-Step 'tests' { cargo test --quiet @scope }
Invoke-Step 'private' { & (Join-Path $PSScriptRoot 'private.ps1'); $global:LASTEXITCODE = 0 }
