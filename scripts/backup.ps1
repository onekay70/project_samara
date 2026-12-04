# Backup DB (pg_dump custom) + folder upload.
# Contoh:
#   .\scripts\backup.ps1
#   .\scripts\backup.ps1 -Keep 14
param(
    [string]$DatabaseUrl = $env:DATABASE_URL,
    [string]$UploadDir = $(if ($env:UPLOAD_DIR) { $env:UPLOAD_DIR } else { "data/uploads" }),
    [string]$OutDir = "backups",
    [string]$PgBin = $(if ($env:PGBIN) { $env:PGBIN } else { "C:\Program Files\PostgreSQL\17\bin" }),
    [int]$Keep = 14
)

$ErrorActionPreference = "Stop"
if (-not $DatabaseUrl) { throw "DATABASE_URL kosong — tetapkan env atau -DatabaseUrl." }
if ($DatabaseUrl -match 'samara_test_') { throw "REFUSE: jangan dump DB ujian ($DatabaseUrl)." }

New-Item -ItemType Directory -Force $OutDir | Out-Null
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$dump = Join-Path $OutDir "samara-$stamp.dump"
$pgDump = Join-Path $PgBin "pg_dump.exe"
if (-not (Test-Path $pgDump)) { throw "pg_dump tidak jumpa: $pgDump (tetapkan -PgBin / PGBIN)." }

Write-Host "Dump → $dump"
& $pgDump --dbname=$DatabaseUrl --format=custom --file=$dump
if ($LASTEXITCODE -ne 0) { throw "pg_dump gagal ($LASTEXITCODE)" }

if (Test-Path $UploadDir) {
    $upZip = Join-Path $OutDir "samara-uploads-$stamp.zip"
    Write-Host "Upload → $upZip"
    Compress-Archive -Path (Join-Path $UploadDir '*') -DestinationPath $upZip -Force
} else {
    Write-Host "UPLOAD_DIR tiada ($UploadDir) — skip."
}

# Putar fail lama
Get-ChildItem $OutDir -Filter "samara-*.dump" |
    Sort-Object LastWriteTime -Descending |
    Select-Object -Skip $Keep |
    Remove-Item -Force -ErrorAction SilentlyContinue
Get-ChildItem $OutDir -Filter "samara-uploads-*.zip" |
    Sort-Object LastWriteTime -Descending |
    Select-Object -Skip $Keep |
    Remove-Item -Force -ErrorAction SilentlyContinue

Write-Host "OK backup $stamp (keep=$Keep)"
