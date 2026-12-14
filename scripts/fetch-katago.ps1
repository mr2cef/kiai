# Downloads KataGo + a neural net for development on Windows, verifies SHA-256
# checksums from scripts/katago.lock and places them where the app expects them:
#   src-tauri\binaries\katago-<target-triple>.exe   (Tauri sidecar naming)
#   katago\<backend>\                                (full release incl. DLLs)
#   katago\models\<net>.bin.gz
#
# Usage: scripts\fetch-katago.ps1 [-Backend opencl|eigen|eigenavx2|cuda] [-Model b18] [-NoModel]
param(
  [ValidateSet("opencl", "eigen", "eigenavx2", "cuda")] [string]$Backend = "opencl",
  [string]$Model = "b18",
  [switch]$NoModel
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
Write-Host "note: the DLLs next to katago.exe in $target are needed at runtime (wired up in WP 1.5)."

if (-not $NoModel) {
  $m = Get-LockEntry "model-$Model"
  Get-Verified $m.Url $m.Sha (Join-Path "$KgDir\models" (Split-Path -Leaf $m.Url))
}
Write-Host "done."
