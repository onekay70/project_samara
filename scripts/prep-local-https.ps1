# Jana sijil self-signed PEM untuk proxy HTTPS lokal.
#   powershell -ExecutionPolicy Bypass -File scripts/prep-local-https.ps1
param(
  [string]$CertDir = "backups/certs",
  [string]$DnsName = "127.0.0.1"
)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $CertDir | Out-Null
$certPath = (Resolve-Path .).Path + "\" + ($CertDir -replace '/', '\') + "\cert.pem"
$keyPath = (Resolve-Path .).Path + "\" + ($CertDir -replace '/', '\') + "\key.pem"
$certPath = Join-Path (Join-Path (Get-Location) $CertDir) "cert.pem"
$keyPath = Join-Path (Join-Path (Get-Location) $CertDir) "key.pem"

$py = @"
from pathlib import Path
import datetime, ipaddress, subprocess, sys
try:
    from cryptography import x509
    from cryptography.hazmat.primitives import hashes, serialization
    from cryptography.hazmat.primitives.asymmetric import rsa
    from cryptography.x509.oid import NameOID
except ImportError:
    subprocess.check_call([sys.executable, '-m', 'pip', 'install', 'cryptography', '-q'])
    from cryptography import x509
    from cryptography.hazmat.primitives import hashes, serialization
    from cryptography.hazmat.primitives.asymmetric import rsa
    from cryptography.x509.oid import NameOID

key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
subject = issuer = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, '$DnsName')])
sans = [x509.DNSName('localhost'), x509.IPAddress(ipaddress.IPv4Address('$DnsName'))]
cert = (
    x509.CertificateBuilder()
    .subject_name(subject)
    .issuer_name(issuer)
    .public_key(key.public_key())
    .serial_number(x509.random_serial_number())
    .not_valid_before(datetime.datetime.utcnow() - datetime.timedelta(minutes=1))
    .not_valid_after(datetime.datetime.utcnow() + datetime.timedelta(days=30))
    .add_extension(x509.SubjectAlternativeName(sans), critical=False)
    .sign(key, hashes.SHA256())
)
Path(r'''$keyPath''').write_bytes(
    key.private_bytes(
        encoding=serialization.Encoding.PEM,
        format=serialization.PrivateFormat.TraditionalOpenSSL,
        encryption_algorithm=serialization.NoEncryption(),
    )
)
Path(r'''$certPath''').write_bytes(cert.public_bytes(serialization.Encoding.PEM))
print('OK', r'''$certPath''')
"@
$py | python -
if (-not (Test-Path $certPath)) { throw "Gagal jana sijil" }
Write-Host "Sijil: $certPath"
Write-Host "Kunci: $keyPath"
