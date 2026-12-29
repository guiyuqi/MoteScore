# Windows PowerShell 5.1+; no elevated rights, no background download.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true,Position=0)][ValidatePattern('^[a-z0-9]+$')][string]$Id,
    [string]$Source,
    [ValidatePattern('^[a-fA-F0-9]{64}$')][string]$Sha256
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$catalog = Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'galleries.json') -Encoding UTF8 | ConvertFrom-Json
if ($catalog.format -ne 'mcfx-gallery-v1' -or $catalog.offline) {
    throw 'Use this installer only in a portable (non-offline) Studio folder.'
}
if ($Id -cnotin $catalog.groups.psobject.Properties.Name) { throw 'Unknown gallery. Open gallery.html first.' }
$group = $catalog.groups.$Id
if ($group.psobject.Properties['sha256']) {
    if ($Sha256 -and $group.sha256 -ne $Sha256) { throw 'Checksum conflicts with the bundled catalog.' }
    $Sha256 = $group.sha256
}
if (!$Sha256) { throw 'Provide -Sha256 from the trusted release notes before installing.' }
if (!$Source) { $Source = Join-Path $PSScriptRoot "MCFX-Gallery-$Id.zip" }
$root = Join-Path $PSScriptRoot 'gallery'
$target = Join-Path $root $Id
$null = [IO.Directory]::CreateDirectory($root)
if ((Get-Item -LiteralPath $root -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
    throw 'Gallery root cannot be a junction or a symbolic link.'
}
if (Test-Path -LiteralPath $target) { throw "Already present. Existing files are untouched: $target" }
$stage = Join-Path $root ([guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $stage
try {
    if ($Source -match '^https://') {
        $zip = Join-Path $stage 'download.tmp'
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest -UseBasicParsing -Uri $Source -OutFile $zip
    } else {
        if ($Source -match '^\w+://' -or $Source -match '^[\\/]{2}') { throw 'Use a local path or an HTTPS URL.' }
        $zip = (Get-Item -LiteralPath $Source).FullName
    }
    Add-Type -AssemblyName System.IO.Compression
    $stream = [IO.File]::OpenRead($zip)
    try {
        if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ne $Sha256) {
            throw 'Gallery checksum mismatch. Nothing installed.'
        }
        $stream.Position = 0
        $archive = [IO.Compression.ZipArchive]::new($stream, [IO.Compression.ZipArchiveMode]::Read)
        try {
            $output = Join-Path $stage 'verified'
            $total = 0L
            if ($archive.Entries.Count -gt 20000) { throw 'Unexpected file count.' }
            $manifest = $archive.GetEntry('mcfx-gallery.json')
            if (!$manifest -or $manifest.Length -gt 1024) { throw 'Missing gallery identity.' }
            $reader = [IO.StreamReader]::new($manifest.Open())
            try { $identity = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
            if ($identity.format -ne 'mcfx-gallery-pack-v1' -or $identity.id -cne $Id -or
                $identity.files -ne ($archive.Entries.Count - 1)) { throw 'Wrong gallery package.' }
            foreach ($entry in $archive.Entries) {
                $name = $entry.FullName
                $total += $entry.Length
                if ($total -gt 2GB -or $name -cnotmatch '^([a-zA-Z0-9_-]+/)*[a-zA-Z0-9_-]+(\.[a-zA-Z0-9_-]+)*$' -or
                    $name -match '(^|/)(con|nul|aux|prn|com[0-9]|lpt[0-9])([./]|$)' -or
                    $name -notmatch '(\.(html|json|png|mp4|csv|gz|zip)$|/SHA256SUMS$)') {
                    throw "Unexpected gallery entry: $name"
                }
                $file = Join-Path $output $name
                $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
                $inputStream = $entry.Open()
                try {
                    $out = [IO.File]::Open($file, [IO.FileMode]::CreateNew)
                    try { $inputStream.CopyTo($out) } finally { $out.Dispose() }
                } finally { $inputStream.Dispose() }
            }
        } finally { $archive.Dispose() }
    } finally { $stream.Dispose() }
    if (!(Test-Path -LiteralPath (Join-Path $output 'index.html') -PathType Leaf)) { throw 'Missing gallery index.' }
    [IO.Directory]::Move($output, $target)
    Write-Output "Gallery installed. Open $target\index.html"
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
