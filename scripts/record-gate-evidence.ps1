# Orkestrasi ringkas: UAT smoke (+ pilihan backup) → tulis ringkasan gate.
#   powershell -ExecutionPolicy Bypass -File scripts/record-gate-evidence.ps1
#   powershell -ExecutionPolicy Bypass -File scripts/record-gate-evidence.ps1 -SkipBackup -HttpsUrl https://staging…
param(
  [string]$Base = "http://127.0.0.1:3500",
  [string]$HttpsUrl = "",
  [switch]$SkipBackup,
  [switch]$SkipUatSmoke,
  [string]$OutDir = $(if ($env:BACKUP_DIR) { $env:BACKUP_DIR } else { "backups" })
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
New-Item -ItemType Directory -Force $OutDir | Out-Null
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$summary = Join-Path $OutDir "evidence-gate-$stamp.md"

$lines = New-Object System.Collections.Generic.List[string]
$lines.Add("# Gate evidence — $stamp")
$lines.Add("")
$lines.Add("- Base (app): ``$Base``")
$lines.Add("- Tarikh: $(Get-Date -Format o)")
$lines.Add("")

function Add-Result($name, $ok, $detail) {
  $lines.Add("| $name | $(if ($ok) { 'PASS' } else { 'FAIL' }) | $detail |")
  Write-Host ("{0}: {1} — {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail)
}

$lines.Add("| Semakan | Keputusan | Nota |")
$lines.Add("|---|---|---|")

# Health
try {
  $h = Invoke-WebRequest -Uri "$Base/health" -UseBasicParsing -TimeoutSec 10
  $r = Invoke-WebRequest -Uri "$Base/health/ready" -UseBasicParsing -TimeoutSec 10
  Add-Result "Health" ($h.StatusCode -eq 200 -and $r.StatusCode -eq 200) "health=$($h.StatusCode) ready=$($r.StatusCode)"
} catch {
  Add-Result "Health" $false $_.Exception.Message
}

# UAT smoke
if (-not $SkipUatSmoke) {
  $log = Join-Path $OutDir "uat-smoke-$stamp.log"
  $p = Start-Process -FilePath "powershell" -ArgumentList @(
    "-NoProfile", "-ExecutionPolicy", "Bypass",
    "-File", (Join-Path $PSScriptRoot "uat-smoke-local.ps1"),
    "-Base", $Base
  ) -Wait -PassThru -NoNewWindow -RedirectStandardOutput $log -RedirectStandardError $log
  $ok = ($p.ExitCode -eq 0)
  Add-Result "UAT smoke lokal" $ok "log=$log exit=$($p.ExitCode)"
} else {
  Add-Result "UAT smoke lokal" $true "SKIP"
}

# Backup
if (-not $SkipBackup) {
  try {
    & (Join-Path $PSScriptRoot "backup.ps1") -Keep 14
    Add-Result "Backup pg_dump" ($LASTEXITCODE -eq 0 -or $?) "lihat $OutDir/samara-*.dump"
  } catch {
    Add-Result "Backup pg_dump" $false $_.Exception.Message
  }
} else {
  Add-Result "Backup pg_dump" $true "SKIP"
}

# HTTPS
if ($HttpsUrl) {
  $hp = Start-Process -FilePath "powershell" -ArgumentList @(
    "-NoProfile", "-ExecutionPolicy", "Bypass",
    "-File", (Join-Path $PSScriptRoot "https-evidence.ps1"),
    "-BaseUrl", $HttpsUrl, "-OutDir", $OutDir
  ) -Wait -PassThru -NoNewWindow
  Add-Result "HTTPS evidence" ($hp.ExitCode -eq 0) "url=$HttpsUrl exit=$($hp.ExitCode)"
} else {
  Add-Result "HTTPS evidence" $false "Tiada -HttpsUrl — wajib untuk promote staging HTTPS"
}

$lines.Add("")
$lines.Add("## Tindakan manusia")
$lines.Add("- [ ] Tandatangan ``docs/UAT_GOV.md``")
$lines.Add("- [ ] Tick ``docs/RELEASE.md`` Fasa Q + Smoke HTTPS")
$lines.Add("- [ ] Restore-drill pada DB salinan: ``.\scripts\restore-drill.ps1 backups\samara-….dump``")
$lines.Add("- [ ] Baca skor: ``docs/EVIDENCE_PACK.md``")
$lines.Add("")

$lines | Set-Content -Encoding utf8 $summary
Write-Host ""
Write-Host "Ringkasan → $summary"
