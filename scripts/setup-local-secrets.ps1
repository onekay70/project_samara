# Hardened local secrets (Windows) — migrasi .env → secrets/* + ACL.
#   powershell -ExecutionPolicy Bypass -File scripts/setup-local-secrets.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

$secretsDir = Join-Path $root "secrets"
$envPath = Join-Path $root ".env"
New-Item -ItemType Directory -Force -Path $secretsDir | Out-Null

$map = [ordered]@{
  DATABASE_URL           = "database_url"
  CAPTCHA_SECRET         = "captcha_secret"
  INTEGRATION_SECRET_KEY = "integration_secret_key"
  ADMIN_PASSWORD         = "admin_password"
  SMTP_PASS              = "smtp_pass"
}

$vals = @{}
if (Test-Path $envPath) {
  Get-Content $envPath | ForEach-Object {
    if ($_ -match '^\s*([A-Za-z_][A-Za-z0-9_]*)=(.*)$') {
      $k = $matches[1]; $v = $matches[2].Trim().Trim('"')
      if ($map.Contains($k) -and $v -and $v -notmatch '_FILE$') {
        $vals[$k] = $v
      }
    }
  }
}

foreach ($k in $map.Keys) {
  $file = Join-Path $secretsDir $map[$k]
  if (-not (Test-Path $file)) {
    if (-not $vals.ContainsKey($k)) {
      Write-Warning "Tiada $k dalam .env dan fail belum wujud — cipta manual: secrets/$($map[$k])"
      continue
    }
    [System.IO.File]::WriteAllText($file, $vals[$k])
    Write-Host "Cipta secrets/$($map[$k]) (len=$($vals[$k].Length))"
  } else {
    Write-Host "SKIP secrets/$($map[$k]) (wujud)"
  }
}

$user = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
icacls $secretsDir /inheritance:r | Out-Null
icacls $secretsDir /grant:r "${user}:(OI)(CI)F" | Out-Null
Get-ChildItem $secretsDir -File -ErrorAction SilentlyContinue | ForEach-Object {
  icacls $_.FullName /inheritance:r | Out-Null
  icacls $_.FullName /grant:r "${user}:F" | Out-Null
}
Write-Host "ACL diketatkan untuk $user"

# Tulis semula .env: buang nilai rahsia inline, pastikan *_FILE
$keep = New-Object System.Collections.Generic.List[string]
$keep.Add("# Config awam / path — nilai rahsia dalam secrets/ (docs/SECRETS_LOCAL.md)")
foreach ($k in $map.Keys) {
  $keep.Add("${k}_FILE=secrets/$($map[$k])")
}
$keep.Add("")

$preserveKeys = @(
  "BIND_ADDR", "ALLOWED_ORIGIN", "SESSION_SECURE", "TRUST_PROXY", "DUAL_CONTROL",
  "ADMIN_EMEL", "SMTP_HOST", "SMTP_PORT", "SMTP_USER", "SMTP_FROM",
  "MFA_ENFORCE_ROLES", "LOG_JSON", "RUST_LOG", "UPLOAD_DIR"
)
$seen = @{}
if (Test-Path $envPath) {
  Get-Content $envPath | ForEach-Object {
    if ($_ -match '^\s*([A-Za-z_][A-Za-z0-9_]*)=(.*)$') {
      $k = $matches[1]
      if ($preserveKeys -contains $k -and -not $seen.ContainsKey($k)) {
        $keep.Add($_)
        $seen[$k] = $true
      }
    }
  }
}

$bak = "$envPath.bak-secrets-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
if (Test-Path $envPath) { Copy-Item $envPath $bak; Write-Host "Backup .env → $bak" }
$keep | Set-Content -Encoding utf8 $envPath
Write-Host "Kemas .env (*_FILE). Restart Samara."
Write-Host "Panduan: docs/SECRETS_LOCAL.md"
