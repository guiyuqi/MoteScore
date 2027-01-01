# Isolated Windows client. HMCL libraries and assets are read-only inputs.
param([Parameter(Mandatory=$true)][string]$Source)
$ErrorActionPreference = 'Stop'
$spec = Get-Content -LiteralPath "$Source\launch.json" -Encoding UTF8 -Raw | ConvertFrom-Json
$game = Join-Path $env:LOCALAPPDATA "MCFX-Observer\$($spec.version)"
$ordinary = $game
if ($spec.isolated) {
    if (!$spec.experiment) { throw 'Missing isolated experiment' }
    $game = "$ordinary-isolate"
}
$other = "$game-complementary"
$credentials = $Source
if ($spec.shaders) {
    $other, $game = $game, $other
    $credentials = Join-Path $Source 'complementary'
}
function Test-ObserverProfileActive([string]$ProfileDirectory) {
    $marker = Join-Path $ProfileDirectory 'observer.pid'
    if (!(Test-Path -LiteralPath $marker -PathType Leaf)) { return $false }
    $written = (Get-Item -LiteralPath $marker).LastWriteTimeUtc
    $owner = Get-Process -Id ([int](Get-Content -LiteralPath $marker)) -ErrorAction SilentlyContinue
    if (!$owner) { return $false }
    # A new process can inherit the PID long after this profile closed.
    # Never signal it or remove its files. Fail closed for uncertain ownership.
    if ($owner.ProcessName -ne 'javaw' -and $owner.StartTime -and $owner.StartTime.ToUniversalTime() -gt $written) {
        return $false
    }
    return $true
}

foreach ($profileDir in @($ordinary,"$ordinary-complementary","$ordinary-isolate","$ordinary-isolate-complementary")) {
    if (!(Test-ObserverProfileActive $profileDir)) { continue }
    if ($profileDir -eq $game) { throw "Observer is already running. See $game\logs\latest.log" }
    throw 'Close the other Observer profile before switching renderers'
}
$java = (Get-Command javaw.exe).Source
if ($spec.isolated) {
    foreach ($folder in @($game,"$game\mods","$game\config","$game\shaderpacks","$game\options.txt")) {
        if ((Test-Path -LiteralPath $folder) -and ((Get-Item -LiteralPath $folder).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Isolated Observer does not use linked inputs'
        }
    }
    $allowed = @($spec.mods | ForEach-Object { $_.name }) + @($spec.shaders | Where-Object { $_ } | ForEach-Object { $_.name })
    foreach ($sub in @('mods','config','shaderpacks')) {
        if (Test-Path -LiteralPath "$game\$sub") {
            foreach ($item in Get-ChildItem -Force -LiteralPath "$game\$sub") {
                if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
                    ($sub -eq 'mods' -and $allowed -cnotcontains $item.Name)) {
                    throw 'Unexpected mod or link in isolated Observer'
                }
            }
        }
    }
}
New-Item -ItemType Directory -Force -Path "$game\mods","$game\config" | Out-Null
foreach ($file in $spec.mods) {
    $src = "$Source\mods\$($file.name)"
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $src).Hash -ne $file.hash) { throw "Bad hash: $src" }
    Copy-Item -LiteralPath $src -Destination "$game\mods"
}
if ($spec.shaders) {
    New-Item -ItemType Directory -Force -Path "$game\shaderpacks" | Out-Null
    $pack = $null
    foreach ($file in $spec.shaders) {
        $src = "$Source\complementary\$($file.name)"
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $src).Hash -ne $file.hash) { throw "Shader hash mismatch: $src" }
        if ($file.name.EndsWith('.zip')) {
            Copy-Item -LiteralPath $src -Destination "$game\shaderpacks"
            $pack = $file.name
        } else {
            Copy-Item -LiteralPath $src -Destination "$game\mods"
        }
    }
    if (!$pack) { throw "Missing shader pack" }
    [IO.File]::WriteAllLines("$game\config\iris.properties", @('enableShaders=true',"shaderPack=$pack",'allowUnknownShaders=false'))
}
Copy-Item -LiteralPath "$credentials\mcinspector.json" -Destination "$game\config"
Copy-Item -LiteralPath "$credentials\mcfx-observer.token" -Destination "$game\config"
if ($spec.isolated -or !(Test-Path "$game\options.txt")) { Copy-Item -Force -LiteralPath "$Source\options.txt" -Destination $game }
# Keep the dedicated observer at the same frame cap during unattended runs.
$options = [IO.File]::ReadAllLines("$game\options.txt") | Where-Object { $_ -notmatch '^(inactivityFpsLimit|maxFps):' }
[IO.File]::WriteAllLines("$game\options.txt", ($options + @('inactivityFpsLimit:"minimized"','maxFps:120')))
if ($spec.pacing) {
    $cfg = $spec.pacing
    if (!$spec.isolated -or !$spec.experiment -or $cfg.fps -notin @(60,120) -or
        $cfg.sync -isnot [bool] -or $cfg.fullscreen -isnot [bool]) { throw 'Invalid frame study profile' }
    $options = [IO.File]::ReadAllLines("$game\options.txt") |
        Where-Object { $_ -notmatch '^(enableVsync|fullscreen|maxFps):' }
    [IO.File]::WriteAllLines("$game\options.txt", ($options + @("maxFps:$($cfg.fps)",
        "enableVsync:$($cfg.sync.ToString().ToLowerInvariant())","fullscreen:$($cfg.fullscreen.ToString().ToLowerInvariant())")))
}
$cp = $spec.classpath -join ';'
# On this Windows JDK, AF_UNIX binds but fails to connect. Let PipeImpl
# fall back to TCP loopback by using an absent socket directory.
$floor = if ($spec.steady) { '-Xms1024M' } else { '-Xms512M' }
$vm = @($floor,'-Xmx2560M','-Xlog:gc,safepoint:file=mcfx-gc.log:time,uptimenanos:filesize=4M,filecount=2')
if ($spec.experiment) {
    $trial = $spec.experiment
    if ($trial.generation -cnotmatch '^[a-f0-9]{32}$') { throw 'Invalid client generation' }
    $folder = "diagnostics/$($trial.generation)"
    $gc = @('-XX:+UseG1GC')
    $selectors = 'gc,safepoint'
    $floor = '-Xms512M'
    $ceiling = '-Xmx2560M'
    switch -CaseSensitive ($trial.preset) {
        'default' {}
        'lean' {
            $floor = '-Xms384M'
            $ceiling = '-Xmx1536M'
            $gc += @('-XX:MinHeapFreeRatio=20','-XX:MaxHeapFreeRatio=40')
        }
        'warm' { $floor = '-Xms1024M' }
        'fixed' { $floor = '-Xms2560M' }
        'latency' { $gc += '-XX:MaxGCPauseMillis=40' }
        'defer' { $gc += '-XX:-ClassUnloadingWithConcurrentMark' }
        'generational' {
            $floor = '-Xms1024M'
            $gc = @('-XX:+UseZGC','-XX:+ZGenerational')
            # ZGC writes stop-the-world intervals under gc+phases even
            # when the separate, verbose stream is disabled.
            if (!$trial.detailed) { $selectors += ',gc+phases=info' }
        }
        default { throw 'Invalid client preset' }
    }
    if ($trial.playback) {
        if ($trial.jfr -or $trial.detailed) { throw 'Playback cannot start a diagnostic recording' }
        # Use the bounded log already read by ordinary capture sessions.
        $folder = '.'
    } else {
        New-Item -ItemType Directory -Path "$game\$folder" | Out-Null
    }
    $vm = @($floor,$ceiling,"-Dmcfx.observer.generation=$($trial.generation)",
            "-Dmcfx.observer.preset=$($trial.preset)",
            "-Xlog:${selectors}:file=$folder/mcfx-gc.log:time,uptimenanos:filesize=4M,filecount=4") + $gc
    if ($trial.detailed) {
        $vm += "-Xlog:gc*=info,gc+phases=debug:file=$folder/mcfx-detail.log:time,uptimenanos,tags:filesize=16M,filecount=4"
    }
    if ($trial.jfr) {
        $vm += "-XX:StartFlightRecording=name=mcfx_client,settings=profile,disk=true,maxage=3h,maxsize=256m,dumponexit=true,filename=$folder/exit.jfr,jdk.ClassUnload#enabled=true,jdk.GCPhasePauseLevel3#enabled=true,jdk.GCPhasePauseLevel4#enabled=true"
    }
}
if ($spec.pacing) { $vm += '-Dmcfx.pacing=true' }
$arguments = $vm + @('-Dfile.encoding=UTF-8','-Djava.net.preferIPv4Stack=true',
    ('"-Djdk.net.unixdomain.tmpdir=' + $game + '\no-sockets"'),
    '-cp',('"' + $cp + '"'),'net.fabricmc.loader.impl.launch.knot.KnotClient',
    '--version',$spec.version,'--gameDir','.', '--assetsDir',('"' + $spec.assets + '"'),
    '--assetIndex',$spec.index,'--username',$spec.player,'--uuid',$spec.uuid,
    '--accessToken','0','--userType','legacy','--width','1280','--height','720')
$p = Start-Process -FilePath $java -WorkingDirectory $game -ArgumentList $arguments -PassThru
$p.Id | Set-Content "$game\observer.pid"
Write-Output "MCFX Observer PID $($p.Id) in $game"
# Independent monotonic heartbeat, restricted to the lifetime of this observer.
# Record coverage once per second and intervals above 30 ms. Keep two bounded files.
$monitor = @'
$proc = Get-Process -Id OBSERVER_ID -ErrorAction Stop
$samplePower = 'SAMPLE_POWER' -eq 'True'
$dense = 'CLIENT_CLOCK' -eq 'True'
$batch = [Text.StringBuilder]::new()
if ($samplePower) {
    try {
        Add-Type -AssemblyName System.Windows.Forms -ErrorAction Stop
        $powerFile = Join-Path (Get-Location) 'observer-power.tsv'
        [IO.File]::WriteAllText($powerFile,'')
        $powerLast = -1000L
    } catch { $samplePower = $false }
}
$clock = [Diagnostics.Stopwatch]::StartNew()
$prev = $last = 0L
$file = Join-Path (Get-Location) 'observer-heartbeat.tsv'
[IO.File]::WriteAllText($file,'')
while (!$proc.HasExited) {
    [Threading.Thread]::Sleep(10)
    $now = $clock.ElapsedMilliseconds
    $gap = $now - $prev
    $prev = $now
    if ($samplePower -and ($now - $powerLast -ge 1000)) {
        $powerLast = $now
        try {
            $epoch = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
            $ac = [int][Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus
            if ((Get-Item $powerFile).Length -gt 92160) { Move-Item -Force $powerFile "$powerFile.1" }
            [IO.File]::AppendAllText($powerFile,"$epoch $ac`n")
        } catch { $samplePower = $false }
    }
    # Opt-in exact intervals use the same process-lifetime clock. Batch
    # writes to avoid unbuffered disk I/O on every wake-up.
    if ($dense) {
        $epoch = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        [void]$batch.Append("$epoch $gap`n")
    }
    if ($gap -gt 30 -or $now - $last -ge 1000 -or ($dense -and $now - $last -ge 200)) {
        $epoch = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        $last = $now
        try {
            if ((Get-Item $file).Length -gt 1048576) { Move-Item -Force $file "$file.1" }
            if ($dense) { [IO.File]::AppendAllText($file,$batch.ToString()) }
            else { [IO.File]::AppendAllText($file,"$epoch $gap`n") }
        } catch {}
        if ($dense) { [void]$batch.Clear() }
    }
}
'@
$watchArgs = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($monitor.Replace('OBSERVER_ID',[string]$p.Id).Replace('SAMPLE_POWER',[string]([bool]$spec.transport)).Replace('CLIENT_CLOCK',[string]([bool]$spec.clientClock))))
Start-Process -FilePath powershell.exe -WorkingDirectory $game -WindowStyle Hidden -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand',$watchArgs)
