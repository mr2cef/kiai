# Downloads KataGo + a neural net for development on Windows, verifies SHA-256
# checksums from scripts/katago.lock and places them where the app expects them:
#   src-tauri\binaries\katago-<target-triple>.exe   (Tauri sidecar naming)
#   katago\<backend>\                                (full release incl. DLLs)
#   katago\models\<net>.bin.gz
#   katago\extras\<human net>.bin.gz            (-Human: for human-like opponents)
#   katago\cpu\katago.exe + DLLs               (-Cpu: CPU build for the backend choice, and its net b10)
#
# Usage: scripts\fetch-katago.ps1 [-Backend opencl|eigen|eigenavx2|cuda] [-Model b18] [-NoModel] [-Cpu] [-Human]
param(
  [ValidateSet("opencl", "eigen", "eigenavx2", "cuda")] [string]$Backend = "opencl",
  [string]$Model = "b18",
  [switch]$NoModel,
  [switch]$Cpu,
  [switch]$Human
)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$Root = Split-Path -Parent $PSScriptRoot
$Lock = Join-Path $Root "scripts\katago.lock"

function Get-LockEntry([string]$Key) {
  foreach ($line in Get-Content $Lock) {
    $parts = $line -split "\s+"
    if ($parts[0] -eq $Key) { return @{ Sha = $parts[1]; Url = $parts[2] } }
  }
  throw "no entry '$Key' in $Lock"
}

function Get-Verified([string]$Url, [string]$Sha, [string]$Dest) {
  if ((Test-Path $Dest) -and ((Get-FileHash $Dest -Algorithm SHA256).Hash.ToLower() -eq $Sha)) {
    Write-Host "ok (cached): $(Split-Path -Leaf $Dest)"; return
  }
  Write-Host "downloading: $Url"
  Invoke-WebRequest -Uri $Url -OutFile "$Dest.part"
  $got = (Get-FileHash "$Dest.part" -Algorithm SHA256).Hash.ToLower()
  if ($got -ne $Sha) {
    Remove-Item "$Dest.part"
    throw "checksum mismatch for $(Split-Path -Leaf $Dest): expected $Sha, got $got"
  }
  Move-Item -Force "$Dest.part" $Dest
  Write-Host "ok (verified): $(Split-Path -Leaf $Dest)"
}

$Triple = (rustc -vV | Select-String "^host: (.+)$").Matches[0].Groups[1].Value
if (-not $Triple) { throw "could not determine target triple (is rustc installed?)" }

$BinDir = Join-Path $Root "src-tauri\binaries"
$KgDir = Join-Path $Root "katago"
New-Item -ItemType Directory -Force -Path $BinDir, "$KgDir\downloads", "$KgDir\models" | Out-Null

$e = Get-LockEntry "windows-$Backend"
$zip = Join-Path "$KgDir\downloads" (Split-Path -Leaf $e.Url)
Get-Verified $e.Url $e.Sha $zip
$target = Join-Path $KgDir $Backend
if (Test-Path $target) { Remove-Item -Recurse -Force $target }
Expand-Archive -Path $zip -DestinationPath $target
Copy-Item (Join-Path $target "katago.exe") (Join-Path $BinDir "katago-$Triple.exe") -Force
Write-Host "ok: $BinDir\katago-$Triple.exe ($Backend)"

if ($Cpu) {
  $c = Get-LockEntry "windows-eigen"
  $czip = Join-Path "$KgDir\downloads" (Split-Path -Leaf $c.Url)
  Get-Verified $c.Url $c.Sha $czip
  $eigen = Join-Path $KgDir "eigen"
  $cpuDir = Join-Path $KgDir "cpu"
  foreach ($d in $eigen, $cpuDir) { if (Test-Path $d) { Remove-Item -Recurse -Force $d } }
  Expand-Archive -Path $czip -DestinationPath $eigen
  New-Item -ItemType Directory -Force -Path $cpuDir | Out-Null
  Copy-Item (Join-Path $eigen "katago.exe") $cpuDir
  Copy-Item (Join-Path $eigen "*.dll") $cpuDir
  Write-Host "ok: $cpuDir\katago.exe (eigen)"
}

if (-not $NoModel) {
  if ($Cpu) { # the bigger nets are too slow there
    $l = Get-LockEntry "model-b10"
    Get-Verified $l.Url $l.Sha (Join-Path "$KgDir\models" (Split-Path -Leaf $l.Url))
  }
  $m = Get-LockEntry "model-$Model"
  Get-Verified $m.Url $m.Sha (Join-Path "$KgDir\models" (Split-Path -Leaf $m.Url))
}
if ($Human) {
  New-Item -ItemType Directory -Force -Path "$KgDir\extras" | Out-Null
  $h = Get-LockEntry "model-human"
  Get-Verified $h.Url $h.Sha (Join-Path "$KgDir\extras" (Split-Path -Leaf $h.Url))
}
Write-Host "done."
