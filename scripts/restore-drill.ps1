# Drill restore Windows — ukur masa, log CSV + evidence md.
#   $env:DATABASE_URL = "postgres://…staging…"
#   .\scripts\restore-drill.ps1 backups\samara-….dump
param(
  [Parameter(Mandatory = $true)][string]$Dump,
  [string]$DatabaseUrl = $env:DATABASE_URL,
  [string]$OutDir = $(if ($env:BACKUP_DIR) { $env:BACKUP_DIR } else { "backups" }),
  [string]$PgBin = $(if ($env:PGBIN) { $env:PGBIN } else { "C:\Program Files\PostgreSQL\17\bin" })
)
$ErrorActionPreference = "Stop"
if (-not $DatabaseUrl) { throw "DATABASE_URL wajib" }
if ($DatabaseUrl -match 'prod|production') { throw "REFUSE: nampak prod dalam DATABASE_URL" }
if ($DatabaseUrl -match 'samara_test_') { throw "REFUSE: DB ujian" }
if (-not (Test-Path $Dump)) { throw "Dump tidak wujud: $Dump" }

New-Item -ItemType Directory -Force $OutDir | Out-Null
$csv = Join-Path $OutDir "drill-log.csv"
if (-not (Test-Path $csv)) {
  "tarikh,dump,saiz_bait,saat,status,nota" | Set-Content -Encoding ascii $csv
}

$pgRestore = Join-Path $PgBin "pg_restore.exe"
if (-not (Test-Path $pgRestore)) { throw "pg_restore tidak jumpa: $pgRestore" }

$size = (Get-Item $Dump).Length
$sw = [Diagnostics.Stopwatch]::StartNew()
$status = "OK"
$nota = ""
try {
  # restore.sh setara: pg_restore --clean --if-exists
  & $pgRestore --dbname=$DatabaseUrl --clean --if-exists --no-owner --no-acl $Dump
  if ($LASTEXITCODE -ne 0) { throw "pg_restore exit $LASTEXITCODE" }
} catch {
  $status = "FAIL"
  $nota = $_.Exception.Message.Replace(',', ';')
}
$sw.Stop()
$secs = [int]$sw.Elapsed.TotalSeconds
$stamp = Get-Date -Format "yyyy-MM-ddTHH:mm:ssK"
Add-Content -Encoding ascii $csv "$stamp,$(Split-Path $Dump -Leaf),$size,$secs,$status,$nota"

$md = Join-Path $OutDir ("evidence-drill-{0}.md" -f (Get-Date -Format "yyyyMMdd-HHmmss"))
@"
# Evidence DR restore-drill — $stamp

- Dump: ``$Dump`` ($size bait)
- Tempoh: ${secs}s
- Status: **$status**
- DATABASE_URL host: ``$($DatabaseUrl -replace ':[^:@/]+@', ':***@')``
- Log CSV: ``$csv``
- Nota: $nota

Selepas drill: boot app → ``/health`` + ``/health/ready`` + login Super + 1 modul.
"@ | Set-Content -Encoding utf8 $md

Write-Host "Drill: ${secs}s status=$status (csv=$csv md=$md)"
if ($status -ne "OK") { exit 1 }
exit 0
