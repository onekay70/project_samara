# UAT smoke lokal (API) — jangan commit rahsia sebenar; guna .env / arg.
param(
  [string]$Base = "http://127.0.0.1:3500",
  [string]$AdminEmel = $env:ADMIN_EMEL,
  [string]$AdminPw = $env:ADMIN_PASSWORD,
  [string]$EnvFile = ""
)
# Baca .env workspace jika admin pw tidak diberi (jangan echo nilai).
if (-not $EnvFile) {
  $cand = Join-Path (Split-Path $PSScriptRoot -Parent) ".env"
  if (Test-Path $cand) { $EnvFile = $cand }
}
if ((-not $AdminPw -or -not $AdminEmel) -and $EnvFile -and (Test-Path $EnvFile)) {
  Get-Content $EnvFile | ForEach-Object {
    if ($_ -match '^\s*ADMIN_EMEL=(.*)$' -and -not $AdminEmel) { $AdminEmel = $matches[1].Trim().Trim('"') }
    if ($_ -match '^\s*ADMIN_PASSWORD=(.*)$' -and -not $AdminPw) { $AdminPw = $matches[1].Trim().Trim('"') }
  }
}
if (-not $AdminEmel) { $AdminEmel = "samara.webapps@gmail.com" }
if (-not $AdminPw) { Write-Error "ADMIN_PASSWORD / -AdminPw / .env wajib"; exit 1 }

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Net.Http
$seedPw = "UatPegawai2026!x"
$nextPw = "UatPegawai2026!y"

function New-Session { New-Object Microsoft.PowerShell.Commands.WebRequestSession }

function Get-CaptchaAnswer([string]$question) {
  $nums = [regex]::Matches($question, '\d+') | ForEach-Object { [int]$_.Value }
  if ($nums.Count -lt 2) { throw "CAPTCHA rosak: $question" }
  # Operator: '+' = tambah; selain itu (ASCII '-' / Unicode U+2212 '−') = tolak
  if ($question.Contains('+')) {
    return $nums[0] + $nums[1]
  }
  return [Math]::Max(0, $nums[0] - $nums[1])
}

function Invoke-JsonPost($session, $url, $obj) {
  $headers = @{ Origin = $Base; Referer = "$Base/login" }
  $json = $obj | ConvertTo-Json -Compress -Depth 5
  $bytes = [System.Text.Encoding]::UTF8.GetBytes($json)
  Invoke-RestMethod -Uri $url -Method POST -WebSession $session -Headers $headers -ContentType "application/json; charset=utf-8" -Body $bytes
}

function Invoke-Login($session, $emel, $pw) {
  $headers = @{ Origin = $Base; Referer = "$Base/login" }
  $cap = Invoke-RestMethod -Uri "$Base/api/auth/captcha" -WebSession $session -Headers $headers
  $ans = Get-CaptchaAnswer ([string]$cap.question)
  try {
    Invoke-JsonPost $session "$Base/api/auth/login" ([ordered]@{
      emel = $emel.Trim().ToLowerInvariant()
      kata_laluan = $pw
      captcha_token = [string]$cap.token
      captcha_answer = [int]$ans
    })
  } catch {
    $resp = $_.ErrorDetails.Message
    throw "Login gagal $emel (Q=$($cap.question) ans=$ans): $resp"
  }
}

function Find-UserId($adminSession, $emel) {
  $list = Invoke-RestMethod -Uri "$Base/api/admin/pengguna?q=$([uri]::EscapeDataString($emel))&per_page=20" -WebSession $adminSession
  $hit = $list.data | Where-Object { $_.emel -eq $emel } | Select-Object -First 1
  if (-not $hit) { $hit = $list.items | Where-Object { $_.emel -eq $emel } | Select-Object -First 1 }
  if (-not $hit) { $hit = $list.users | Where-Object { $_.emel -eq $emel } | Select-Object -First 1 }
  return $hit
}

function Ensure-Pegawai($adminSession, $emel, $jabatan) {
  $u = Find-UserId $adminSession $emel
  if (-not $u) {
    $null = Invoke-JsonPost $adminSession "$Base/api/admin/pengguna" ([ordered]@{
      nama_penuh = "UAT $jabatan"; emel = $emel; jabatan = $jabatan; kata_laluan = $seedPw; roles = @("PEGAWAI")
    })
    Write-Host "OK cipta $emel ($jabatan)"
    $u = Find-UserId $adminSession $emel
  } else {
    Write-Host "SKIP cipta $emel (wujud id=$($u.id))"
  }
  if (-not $u) { throw "Pengguna $emel tidak dijumpai" }
  # Jangan reset pw setiap run (elak rate-limit) — hanya pastikan jabatan/status
  $headers = @{ Origin = $Base }
  $json = ([ordered]@{
    nama_penuh = "UAT $jabatan"
    jabatan = $jabatan
    roles = @("PEGAWAI")
    status = "AKTIF"
  }) | ConvertTo-Json -Compress -Depth 5
  $bytes = [System.Text.Encoding]::UTF8.GetBytes($json)
  $null = Invoke-RestMethod -Uri "$Base/api/admin/pengguna/$($u.id)" -Method PATCH -WebSession $adminSession -Headers $headers -ContentType "application/json; charset=utf-8" -Body $bytes
  Write-Host "OK jabatan/status $emel"
}

function Activate-Pegawai($emel) {
  $used = $seedPw
  $login = $null
  $s = $null
  $lastErr = $null
  # Cuba kata laluan aktif dulu (elak rate-limit login)
  foreach ($pwTry in @($nextPw, $seedPw)) {
    $s = New-Session
    try {
      $login = Invoke-Login $s $emel $pwTry
      $used = $pwTry
      $lastErr = $null
      break
    } catch {
      $lastErr = $_
      Start-Sleep -Milliseconds 400
    }
  }
  if ($lastErr) { throw $lastErr }
  if ($login.must_change_password) {
    $null = Invoke-JsonPost $s "$Base/api/auth/change-password" ([ordered]@{
      kata_laluan_lama = $used; kata_laluan_baharu = $nextPw
    })
    $used = $nextPw
  }
  return @{ Session = $s; Password = $used }
}

Write-Host "== UAT smoke @ $Base =="
$admin = New-Session
$null = Invoke-Login $admin $AdminEmel $AdminPw
Write-Host "OK login Super"

$jab = Invoke-RestMethod -Uri "$Base/api/jabatan" -WebSession $admin
Write-Host ("OK jabatan master: {0}" -f (($jab.items | ForEach-Object { $_.nama }) -join ", "))

$lh = Invoke-RestMethod -Uri "$Base/api/admin/letterhead" -Method PATCH -WebSession $admin -ContentType "application/json" -Body (@{
  org_name = "SAMARA UAT"; jabatan = "Ibu Pejabat"; alamat = "Putrajaya"; rujukan_prefix = "UAT"; sign_label = "Disahkan oleh"
} | ConvertTo-Json)
Write-Host "OK letterhead lalai prefix=$($lh.default.rujukan_prefix)"

$lhu = Invoke-RestMethod -Uri "$Base/api/admin/letterhead" -Method PATCH -WebSession $admin -ContentType "application/json" -Body (@{
  untuk_jabatan = "Unit A"; org_name = "SAMARA UAT"; jabatan = "Unit A"; alamat = "Blok A"; rujukan_prefix = "UATA"; sign_label = "Disahkan oleh"
} | ConvertTo-Json)
Write-Host "OK letterhead unit=$($lhu.unit)"

Ensure-Pegawai $admin "uat.a@samara.test" "Unit A"
Ensure-Pegawai $admin "uat.b@samara.test" "Unit B"

# Clear require_password_change via SQL-less path: login + change-password
$a = Activate-Pegawai "uat.a@samara.test"
$b = Activate-Pegawai "uat.b@samara.test"
Write-Host "OK aktif pegawai A/B"

$kodA = "UAT-A-{0}" -f (Get-Random -Maximum 99999)
$kodB = "UAT-B-{0}" -f (Get-Random -Maximum 99999)
$ca = Invoke-RestMethod -Uri "$Base/api/inventori/aset" -Method POST -WebSession $a.Session -ContentType "application/json" -Body (@{
  kod = $kodA; nama = "Aset UAT A"; status = "AKTIF"
} | ConvertTo-Json)
$cb = Invoke-RestMethod -Uri "$Base/api/inventori/aset" -Method POST -WebSession $b.Session -ContentType "application/json" -Body (@{
  kod = $kodB; nama = "Aset UAT B"; status = "AKTIF"
} | ConvertTo-Json)
Write-Host "OK cipta aset $kodA / $kodB"

$own = Invoke-RestMethod -Uri "$Base/api/inventori/aset?q=$([uri]::EscapeDataString($kodA))" -WebSession $a.Session
$cross = Invoke-RestMethod -Uri "$Base/api/inventori/aset?q=$([uri]::EscapeDataString($kodB))" -WebSession $a.Session
$passScope = ($own.total -eq 1 -and $cross.total -eq 0)
Write-Host "SCOPE own=$($own.total) crossB=$($cross.total) PASS=$passScope"
if (-not $passScope) { throw "Skop jabatan GAGAL" }

# Multipart via .NET HttpClient (Invoke-WebRequest multipart sering NRE pada PS 5.1)
$handler = New-Object System.Net.Http.HttpClientHandler
$handler.CookieContainer = New-Object System.Net.CookieContainer
# Salin cookie sesi A
$a.Session.Cookies.GetCookies([uri]$Base) | ForEach-Object {
  $handler.CookieContainer.Add([uri]$Base, (New-Object System.Net.Cookie($_.Name, $_.Value)))
}
$client = New-Object System.Net.Http.HttpClient($handler)
$multipart = New-Object System.Net.Http.MultipartFormDataContent
$pdfBytes = [Text.Encoding]::ASCII.GetBytes("%PDF-1.4 uat staging")
# PS 5.1: hantar byte[] sebagai satu argumen konstruktor
$byteContent = New-Object System.Net.Http.ByteArrayContent -ArgumentList @(, $pdfBytes)
$byteContent.Headers.ContentType = [System.Net.Http.Headers.MediaTypeHeaderValue]::Parse("application/pdf")
$multipart.Add($byteContent, "file", "uat.pdf")
$upResp = $client.PostAsync("$Base/api/dokumen/upload", $multipart).Result
$upText = $upResp.Content.ReadAsStringAsync().Result
if (-not $upResp.IsSuccessStatusCode) { throw "Upload gagal $($upResp.StatusCode): $upText" }
$upj = $upText | ConvertFrom-Json
$doc = Invoke-JsonPost $a.Session "$Base/api/dokumen" ([ordered]@{
  tajuk = "Panduan UAT"; skop = "AWAM"; status = "AKTIF"; fail_nama = $upj.value; fail_url = $upj.url
})
$dlResp = $client.GetAsync($Base + $doc.fail_url).Result
if (-not $dlResp.IsSuccessStatusCode) {
  throw "Download gagal $($dlResp.StatusCode)"
}
Write-Host "OK dokumen upload+download status=$([int]$dlResp.StatusCode)"
$client.Dispose()

$pub = Invoke-RestMethod -Uri "$Base/api/letterhead?jabatan=Unit%20A" -WebSession $a.Session -Headers @{ Origin = $Base }
Write-Host "OK letterhead Unit A prefix=$($pub.rujukan_prefix)"
if ($pub.rujukan_prefix -ne "UATA") { throw "Override letterhead Unit A tidak dipakai" }

# ---- Bahagian B lanjutan (dahulu "manual") ----
$tajukAduan = "UAT-ADUAN-A-{0}" -f (Get-Random -Maximum 99999)
$adA = Invoke-JsonPost $a.Session "$Base/api/aduan" ([ordered]@{
  tajuk = $tajukAduan; perihal = "Skop unit A"; kategori = "LAIN"
})
Write-Host "OK aduan A id=$($adA.id)"
$listB = Invoke-RestMethod -Uri "$Base/api/aduan?q=$([uri]::EscapeDataString($tajukAduan))" -WebSession $b.Session -Headers @{ Origin = $Base }
$passAduan = ($listB.total -eq 0)
Write-Host "ADUAN crossB total=$($listB.total) PASS=$passAduan"
if (-not $passAduan) { throw "Skop aduan GAGAL — B nampak aduan A" }

# Dokumen DALAMAN: B tidak boleh muat turun
$multipart2 = New-Object System.Net.Http.MultipartFormDataContent
$pdf2 = [Text.Encoding]::ASCII.GetBytes("%PDF-1.4 dalaman uat")
$bc2 = New-Object System.Net.Http.ByteArrayContent -ArgumentList @(, $pdf2)
$bc2.Headers.ContentType = [System.Net.Http.Headers.MediaTypeHeaderValue]::Parse("application/pdf")
$multipart2.Add($bc2, "file", "dalam.pdf")
$handler2 = New-Object System.Net.Http.HttpClientHandler
$handler2.CookieContainer = New-Object System.Net.CookieContainer
$a.Session.Cookies.GetCookies([uri]$Base) | ForEach-Object {
  $handler2.CookieContainer.Add([uri]$Base, (New-Object System.Net.Cookie($_.Name, $_.Value)))
}
$clientA = New-Object System.Net.Http.HttpClient($handler2)
$up2 = $clientA.PostAsync("$Base/api/dokumen/upload", $multipart2).Result
$up2j = ($up2.Content.ReadAsStringAsync().Result) | ConvertFrom-Json
$dokDalam = Invoke-JsonPost $a.Session "$Base/api/dokumen" ([ordered]@{
  tajuk = "Memo Dalaman UAT"; skop = "DALAMAN"; status = "AKTIF"; fail_nama = $up2j.value; fail_url = $up2j.url
})
$clientA.Dispose()
$handlerB = New-Object System.Net.Http.HttpClientHandler
$handlerB.CookieContainer = New-Object System.Net.CookieContainer
$b.Session.Cookies.GetCookies([uri]$Base) | ForEach-Object {
  $handlerB.CookieContainer.Add([uri]$Base, (New-Object System.Net.Cookie($_.Name, $_.Value)))
}
$clientB = New-Object System.Net.Http.HttpClient($handlerB)
$deny = $clientB.GetAsync($Base + $dokDalam.fail_url).Result
$clientB.Dispose()
$passDalam = -not $deny.IsSuccessStatusCode
Write-Host "DOKUMEN DALAMAN B status=$([int]$deny.StatusCode) PASS=$passDalam"
if (-not $passDalam) { throw "Dokumen DALAMAN Unit A patut ditolak untuk Unit B" }

# Dual-control + Insiden (Super)
$dcPage = Invoke-WebRequest -Uri "$Base/admin/dual-control" -WebSession $admin -Headers @{ Origin = $Base } -UseBasicParsing
$insPage = Invoke-WebRequest -Uri "$Base/admin/insiden" -WebSession $admin -Headers @{ Origin = $Base } -UseBasicParsing
$dcApi = Invoke-RestMethod -Uri "$Base/api/admin/dual-control" -WebSession $admin -Headers @{ Origin = $Base }
$insCreate = Invoke-JsonPost $admin "$Base/api/admin/incidents" ([ordered]@{
  tajuk = "UAT Insiden drift"
  keterangan = "Rekod bukti UAT lokal"
  kategori = "LAIN"
  tahap = "RENDAH"
})
$null = Invoke-RestMethod -Uri "$Base/api/admin/incidents" -WebSession $admin -Headers @{ Origin = $Base }
$passUi = ($dcPage.StatusCode -eq 200 -and $insPage.StatusCode -eq 200 -and $null -ne $dcApi -and $null -ne $insCreate.id)
Write-Host "DUAL+INSIDEN pages/api PASS=$passUi insiden=$($insCreate.id) dual_count=$(@($dcApi.items).Count)"
if (-not $passUi) { throw "Dual-control / Insiden UI-API gagal" }

Write-Host ""
Write-Host "HASIL: SMOKE UAT LOKAL LULUS (termasuk aduan/dokumen DALAMAN/dual/insiden)"
Write-Host "Akaun: uat.a@samara.test / uat.b@samara.test (kata laluan aktif: $nextPw jika ditukar, else $seedPw)"
Write-Host "Seterusnya: tandatangan docs/UAT_GOV.md; HTTPS/DR bila staging sebenar (EVIDENCE_PACK.md)."
