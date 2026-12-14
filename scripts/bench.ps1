#requires -Version 5.1

<#
.SYNOPSIS
Moonshine benchmark helper: set up a run, then summarise the per-frame CSV
the layer writes when LARP_BENCH_LOG is set.

.DESCRIPTION
Two modes.

  -Run <moonshine.exe>   Launches the game with LARP_BENCH_LOG pointing at a
                         fresh CSV, waits for it to exit (or -Seconds), then
                         analyses the CSV. You run this; nothing else here
                         starts the game.
  -Csv <file>            Analyses an existing CSV (columns t_ms, frame_ms,
                         vram_used_mb, ram_private_mb).

-Log <file> optionally adds the layer's own log: the "hitch:" lines it prints
for frames over its threshold are counted next to the CSV's own stalls.

-Skip <seconds> drops the first seconds (loading, shader preparation) so the
numbers describe steady play; default 20.

.EXAMPLE
.\scripts\bench.ps1 -Run C:\Games\moonshine\moonshine.exe -Seconds 180
.EXAMPLE
.\scripts\bench.ps1 -Csv .\bench-20260101-120000.csv -Log .\moonshine.log -Skip 30
#>
[CmdletBinding(DefaultParameterSetName = 'Csv')]
param(
    [Parameter(ParameterSetName = 'Run', Mandatory)][string]$Run,
    [Parameter(ParameterSetName = 'Run')][string[]]$GameArgs = @(),
    [Parameter(ParameterSetName = 'Run')][int]$Seconds = 0,
    [Parameter(ParameterSetName = 'Csv', Mandatory)][string]$Csv,
    [string]$Log,
    [int]$Skip = 20,
    [double]$StallMs = 100,
    [string]$Label = ''
)

$ErrorActionPreference = 'Stop'

if ($PSCmdlet.ParameterSetName -eq 'Run') {
    $Csv = Join-Path (Get-Location) ("bench-{0}.csv" -f (Get-Date -Format 'yyyyMMdd-HHmmss'))
    $env:LARP_BENCH_LOG = $Csv
    Write-Host "Running $Run, per-frame log: $Csv"
    $p = Start-Process -FilePath $Run -ArgumentList $GameArgs -PassThru
    try {
        if ($Seconds -gt 0) {
            if (-not $p.WaitForExit($Seconds * 1000)) { Write-Host "Time is up, closing the game."; $null = $p.CloseMainWindow(); Start-Sleep 5; if (-not $p.HasExited) { $p.Kill() } }
        } else { $p.WaitForExit() }
    } finally { Remove-Item Env:\LARP_BENCH_LOG -ErrorAction SilentlyContinue }
}

if (-not (Test-Path $Csv)) { throw "No CSV at $Csv (was LARP_BENCH_LOG set for the run, and did a frame present?)" }

$rows = Import-Csv $Csv
if ($rows.Count -lt 2) { throw "Too few frames in $Csv" }
$skipMs = $Skip * 1000.0
$kept = @($rows | Where-Object { [double]$_.t_ms -ge $skipMs })
if ($kept.Count -lt 10) { Write-Warning "Fewer than 10 frames after skipping $Skip s; using all frames."; $kept = @($rows) }

$ft = [double[]]($kept | ForEach-Object { [double]$_.frame_ms })
$sorted = $ft | Sort-Object
function Pct([double[]]$s, [double]$p) { $s[[int][math]::Min($s.Count - 1, [math]::Floor(($s.Count - 1) * $p))] }

$spanMs = ([double]$kept[-1].t_ms) - ([double]$kept[0].t_ms)
$spanMin = [math]::Max($spanMs / 60000.0, 1e-9)
$avgFps = 1000.0 / (($ft | Measure-Object -Average).Average)
$sorted1pct = $sorted[[int][math]::Floor($sorted.Count * 0.99)..($sorted.Count - 1)]
$low1 = 1000.0 / (($sorted1pct | Measure-Object -Average).Average)
$stalls = @($ft | Where-Object { $_ -gt $StallMs }).Count

$vram = [double[]]($kept | ForEach-Object { [double]$_.vram_used_mb })
$ram = [double[]]($kept | ForEach-Object { [double]$_.ram_private_mb })
# One value per second is real; compare the first and last thirds to expose growth.
function Trend([double[]]$v) {
    $n = [math]::Floor($v.Count / 3)
    if ($n -lt 1) { return 'n/a' }
    $a = ($v[0..($n - 1)] | Measure-Object -Average).Average
    $b = ($v[($v.Count - $n)..($v.Count - 1)] | Measure-Object -Average).Average
    '{0:N0} -> {1:N0} MB ({2:+0;-0;0} MB)' -f $a, $b, ($b - $a)
}

$result = [ordered]@{
    label         = $Label
    csv           = (Resolve-Path $Csv).Path
    frames        = $kept.Count
    seconds       = [math]::Round($spanMs / 1000.0, 1)
    avg_fps       = [math]::Round($avgFps, 1)
    p50_ms        = [math]::Round((Pct $sorted 0.50), 2)
    p95_ms        = [math]::Round((Pct $sorted 0.95), 2)
    p99_ms        = [math]::Round((Pct $sorted 0.99), 2)
    worst_ms      = [math]::Round($sorted[-1], 2)
    low1pct_fps   = [math]::Round($low1, 1)
    stall_ms      = $StallMs
    stalls        = $stalls
    stalls_per_min = [math]::Round($stalls / $spanMin, 2)
    vram_mb_trend = Trend $vram
    ram_mb_trend  = Trend $ram
    vram_mb_max   = ($vram | Measure-Object -Maximum).Maximum
    ram_mb_max    = ($ram | Measure-Object -Maximum).Maximum
}

if ($kept[0].PSObject.Properties.Name -contains 'rt_tlas') {
    $withRt = @($kept | Where-Object { [int]$_.rt_tlas -gt 0 -or [int]$_.rt_blas -gt 0 -or [int]$_.rt_upd -gt 0 })
    $result['rt_frames_with_builds_pct'] = [math]::Round(100.0 * $withRt.Count / $kept.Count, 1)
    $result['rt_tlas_per_frame'] = [math]::Round((($kept | ForEach-Object { [double]$_.rt_tlas } | Measure-Object -Sum).Sum) / $kept.Count, 3)
    $result['rt_record_ms_per_frame'] = [math]::Round((($kept | ForEach-Object { [double]$_.rt_us } | Measure-Object -Sum).Sum) / 1000.0 / $kept.Count, 3)
    if ($withRt.Count -gt 0 -and $withRt.Count -lt $kept.Count) {
        $a = ($withRt | ForEach-Object { [double]$_.frame_ms } | Measure-Object -Average).Average
        $none = @($kept | Where-Object { $withRt -notcontains $_ })
        $b = ($none | ForEach-Object { [double]$_.frame_ms } | Measure-Object -Average).Average
        $result['frame_ms_with_rt_builds'] = [math]::Round($a, 2)
        $result['frame_ms_without_rt_builds'] = [math]::Round($b, 2)
    }
}

if ($Log -and (Test-Path $Log)) {
    $hitches = @(Select-String -Path $Log -Pattern 'hitch: frame interval exceeded threshold' -SimpleMatch).Count
    $result['log_hitch_lines'] = $hitches
    $top = Select-String -Path $Log -Pattern 'long frame|stall' | Select-Object -First 5 | ForEach-Object { $_.Line.Trim() }
    if ($top) { $result['log_first_stall_lines'] = $top }
}

Write-Host ''
Write-Host ('Moonshine bench{0}' -f $(if ($Label) { " [$Label]" } else { '' }))
$result.GetEnumerator() | ForEach-Object { Write-Host ('  {0,-22} {1}' -f $_.Key, ($_.Value -join "`n" + (' ' * 25))) }
$jsonPath = [System.IO.Path]::ChangeExtension($Csv, '.summary.json')
$result | ConvertTo-Json | Set-Content -Encoding utf8 $jsonPath
Write-Host "Summary written to $jsonPath"
