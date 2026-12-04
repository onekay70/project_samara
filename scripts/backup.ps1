# Backup DB (pg_dump custom) + folder upload.
# Contoh:
#   .\scripts\backup.ps1
#   .\scripts\backup.ps1 -Keep 14
param(
    [string]$DatabaseUrl = $env:DATABASE_URL,
    [string]$UploadDir = $(if ($env:UPLOAD_DIR) { $env:UPLOAD_DIR } else { "data/uploads" }),
    [string]$OutDir = $(if ($env:BACKUP_DIR) { $env:BACKUP_DIR } else { "backups" }),
    [string]$PgBin = $(if ($env:PGBIN) { $env:PGBIN } else { "C:\Program Files\PostgreSQL\17\bin" }),
    [string]$Offsite = $(if ($env:BACKUP_OFFSITE_REMOTE) { $env:BACKUP_OFFSITE_REMOTE } else { "" }),
    [int]$Keep = $(if ($env:BACKUP_KEEP) { [int]$env:BACKUP_KEEP } else { 14 })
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

# Checksum
Get-FileHash -Algorithm SHA256 $dump |
    ForEach-Object { "$($_.Hash.ToLower())  $(Split-Path $dump -Leaf)" } |
    Set-Content -Encoding ascii "$dump.sha256"

# Offsite (rclone / aws) jika ditetapkan
if ($Offsite) {
    $tool = if ($env:BACKUP_OFFSITE_TOOL) { $env:BACKUP_OFFSITE_TOOL } else { "auto" }
    $require = ($env:BACKUP_REQUIRE_OFFSITE -match '^(1|true|yes|on)$')
    $ok = $false
    if ($tool -eq "auto" -or $tool -eq "rclone") {
        if (Get-Command rclone -ErrorAction SilentlyContinue) {
            rclone copy $dump "$Offsite/"
            if ($LASTEXITCODE -eq 0) { rclone copy "$dump.sha256" "$Offsite/"; $ok = $true }
        }
    }
    if (-not $ok -and ($tool -eq "auto" -or $tool -eq "aws")) {
        if (Get-Command aws -ErrorAction SilentlyContinue) {
            aws s3 cp $dump ("{0}/{1}" -f $Offsite.TrimEnd('/'), (Split-Path $dump -Leaf))
            if ($LASTEXITCODE -eq 0) { $ok = $true }
        }
    }
    if (-not $ok) {
        $msg = "Offsite gagal (remote=$Offsite)"
        if ($require) { throw $msg } else { Write-Warning $msg }
    } else {
        Write-Host "Offsite → $Offsite"
    }
}

# Putar fail lama
Get-ChildItem $OutDir -Filter "samara-*.dump" |
    Sort-Object LastWriteTime -Descending |
    Select-Object -Skip $Keep |
    Remove-Item -Force -ErrorAction SilentlyContinue
Get-ChildItem $OutDir -Filter "samara-*.dump.sha256" |
    Sort-Object LastWriteTime -Descending |
    Select-Object -Skip $Keep |
    Remove-Item -Force -ErrorAction SilentlyContinue
Get-ChildItem $OutDir -Filter "samara-uploads-*.zip" |
    Sort-Object LastWriteTime -Descending |
    Select-Object -Skip $Keep |
    Remove-Item -Force -ErrorAction SilentlyContinue

Write-Host "OK backup $stamp (keep=$Keep)"
