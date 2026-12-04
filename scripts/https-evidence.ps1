# Rekod bukti HTTPS staging (header + health).
#   powershell -ExecutionPolicy Bypass -File scripts/https-evidence.ps1 -BaseUrl https://staging.example
param(
  [Parameter(Mandatory = $true)][string]$BaseUrl,
  [string]$OutDir = $(if ($env:BACKUP_DIR) { $env:BACKUP_DIR } else { "backups" }),
  [switch]$SkipCertCheck
)
$ErrorActionPreference = "Stop"
$BaseUrl = $BaseUrl.TrimEnd('/')
New-Item -ItemType Directory -Force $OutDir | Out-Null
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$out = Join-Path $OutDir "evidence-https-$stamp.md"

if ($SkipCertCheck) {
  # PS 5.1 / Core: abaikan ralat sijil self-signed untuk bukti lokal
  add-type @"
using System.Net;
using System.Security.Cryptography.X509Certificates;
public class TrustAll : ICertificatePolicy {
  public bool CheckValidationResult(ServicePoint s, X509Certificate c, WebRequest r, int p) { return true; }
}
"@ -ErrorAction SilentlyContinue
  [System.Net.ServicePointManager]::CertificatePolicy = New-Object TrustAll
  [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.SecurityProtocolType]::Tls12
}

$isHttps = $BaseUrl -match '^https://'
$health = Invoke-WebRequest -Uri "$BaseUrl/health" -UseBasicParsing -TimeoutSec 20
$ready = Invoke-WebRequest -Uri "$BaseUrl/health/ready" -UseBasicParsing -TimeoutSec 20
$login = Invoke-WebRequest -Uri "$BaseUrl/login" -UseBasicParsing -TimeoutSec 20

$hsts = $login.Headers['Strict-Transport-Security']
$csp = $login.Headers['Content-Security-Policy']
$setCookie = @($login.Headers['Set-Cookie']) -join "`n"
if (-not $setCookie) { $setCookie = (@($login.Headers['Set-Cookie']) | Out-String) }

$checks = [ordered]@{
  "URL HTTPS" = $isHttps
  "/health 200" = ($health.StatusCode -eq 200)
  "/health/ready 200" = ($ready.StatusCode -eq 200)
  "HSTS ada" = [bool]$hsts
  "CSP ada" = [bool]$csp
  "CSP upgrade-insecure-requests ATAU nonce" = ($csp -match 'upgrade-insecure-requests' -or $csp -match 'nonce-')
  "Cookie Secure (jika Set-Cookie pada GET login)" = (-not $setCookie -or $setCookie -match '(?i)secure')
}

$fail = @($checks.GetEnumerator() | Where-Object { -not $_.Value })
$pass = $fail.Count -eq 0

@"
# Evidence HTTPS — $stamp

- BaseUrl: ``$BaseUrl``
- Tarikh: $(Get-Date -Format o)
- Keputusan: $(if ($pass) { 'PASS' } else { 'FAIL / SEMAK' })

## Semakan

| Semakan | Lulus |
|---------|-------|
$(($checks.GetEnumerator() | ForEach-Object { "| $($_.Key) | $(if ($_.Value) { 'YA' } else { 'TIDAK' }) |" }) -join "`n")

## Header (petikan)

- Strict-Transport-Security: ``$hsts``
- Content-Security-Policy (200 aksara pertama): ``$($csp.Substring(0, [Math]::Min(200, $csp.Length)))``

## Nota

- Jika URL ``http://`` (dev lokal): HSTS/Secure dijangka TIDAK — guna staging HTTPS untuk evidence promote.
- Fail ini dijana dalam ``$OutDir`` (biasanya di-gitignore).

"@ | Set-Content -Encoding utf8 $out

Write-Host "Tulis → $out"
$checks.GetEnumerator() | ForEach-Object { Write-Host ("{0}: {1}" -f $_.Key, $_.Value) }
if (-not $pass) { exit 2 }
exit 0
