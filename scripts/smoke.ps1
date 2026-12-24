# Plays the packaged game the way a person would, twice: the second start must remember the first one.
# The folder is copied to a path with spaces and Cyrillic letters, because people unpack games into such places.
param([string]$Folder = (Join-Path $PSScriptRoot '../dist/NekoSlime'))
$ErrorActionPreference = 'Stop'
if (-not (Test-Path (Join-Path $Folder 'NekoSlime.exe'))) { throw "There is no game in $Folder, run scripts/package.ps1 first" }

$work = Join-Path ([IO.Path]::GetTempPath()) "Проверка игры $PID"
$game = Join-Path $work 'Мои игры/NekoSlime'
$saves = Join-Path $work 'Мои сохранения'
New-Item -ItemType Directory -Force (Split-Path $game), $saves | Out-Null
Copy-Item $Folder $game -Recurse

function Invoke-Game([string]$Name, [string]$Play) {
    $log = Join-Path $work "$Name.txt"
    $run = Start-Process (Join-Path $game 'NekoSlime.exe') -PassThru -WorkingDirectory $work -RedirectStandardOutput $log -ArgumentList @(
        '--data', "`"$saves`"", '--size', '1280x720', '--play', "`"$Play`"")
    if (-not $run.WaitForExit(60000)) { $run.Kill(); throw "${Name}: the game did not finish in a minute" }
    $bad = Select-String -Path $log -Pattern 'ERROR|FAIL|panicked' | ForEach-Object Line
    if ($run.ExitCode -or $bad) { throw "${Name}: exit code $($run.ExitCode)`n$($bad -join "`n")" }
    "$Name ok"
}

try {
    Invoke-Game 'first start' ('wait:1.5; expect:screen=Home; click:Котики; wait:1.2; expect:screen=Cats; key:F2; wait:0.4; type:Нот; click:Поле имени; wait:0.3; key:End; type:ка; key:Enter;' +
        'wait:0.4; expect:name.lavender=Нотка; key:Esc; wait:1.2; click:Острова; wait:2.6; expect:screen=Map; expect:isle=home;' +
        'key:0; wait:2.4; expect:isle=none; isle:2; down; wait:0.05; up; wait:0.2; expect:isle=beacon; key:1; wait:2.6; expect:isle=home; key:Enter; wait:2.4; expect:heard=rain;' +
        'expect:screen=Play; key:H; wait:2; expect:placed=1; key:Z; wait:1; expect:placed=0;' +
        'over:1; down; at:-4,0.5; up; over:3; down; at:0.5,-0.5; key:R; up; over:2; down; at:4,2; up; wait:1.5; expect:flying=0;' +
        'key:H; wait:2; quit')
    if (-not (Test-Path (Join-Path $saves 'profile.json'))) { throw 'The game was not saved' }
    Invoke-Game 'second start' 'wait:1.5; expect:screen=Home; expect:name.lavender=Нотка; key:Enter; wait:2; expect:screen=Play; expect:flying=0; quit'
    # somebody without any sense presses everything there is
    Invoke-Game 'monkey' 'wait:1.5; monkey:7.90; wait:0.5; quit'
    # the other way to draw has to come to life as well
    Set-Content (Join-Path $saves 'settings.json') '{"schema": 1, "app": "smoke", "data": {"video": {"api": "direct_x"}}}'
    Invoke-Game 'DirectX' 'wait:1; expect:screen=Home; key:Enter; wait:2; expect:screen=Play; quit'
    if (-not (Select-String -Path (Join-Path $saves 'game.log') -Pattern 'backend: Dx12' -Quiet)) { throw 'DirectX was chosen, but something else has drawn' }
}
finally { Remove-Item $work -Recurse -Force }
