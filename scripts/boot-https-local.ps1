# Boot app + proxy HTTPS lokal untuk bukti Gov.
#   powershell -ExecutionPolicy Bypass -File scripts/boot-https-local.ps1
# Henti: tutup window / Stop-Process samara + node
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

# Baca .env asas
Get-Content (Join-Path $root ".env") | ForEach-Object {
  if ($_ -match '^\s*([A-Za-z_][A-Za-z0-9_]*)=(.*)$') {
    $k = $matches[1]; $v = $matches[2].Trim().Trim('"')
    Set-Item -Path "env:$k" -Value $v
  }
}

powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "prep-local-https.ps1") | Out-Null

$env:ALLOWED_ORIGIN = "https://127.0.0.1:3443"
$env:SESSION_SECURE = "true"
$env:TRUST_PROXY = "true"
$env:DUAL_CONTROL = "true"
$env:BIND_ADDR = "127.0.0.1:3500"
if (-not $env:INTEGRATION_SECRET_KEY -or $env:INTEGRATION_SECRET_KEY.Length -lt 32) {
  $env:INTEGRATION_SECRET_KEY = "uat-local-integration-secret-key-32b"
}
if (-not $env:CAPTCHA_SECRET -or $env:CAPTCHA_SECRET.Length -lt 16) {
  $env:CAPTCHA_SECRET = "uat-local-captcha-16"
}

Write-Host "Starting HTTPS proxy :3443 → :3500"
$proxy = Start-Process -FilePath "node" -ArgumentList "scripts/local-https-proxy.mjs" -WorkingDirectory $root -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 1
Write-Host "Starting samara (SESSION_SECURE)…"
Write-Host "Proxy PID=$($proxy.Id) — evidence: https-evidence.ps1 -BaseUrl https://127.0.0.1:3443 -SkipCertCheck"
& cargo run -p samara
