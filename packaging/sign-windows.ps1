param([Parameter(Mandatory=$true)][string]$Path)
$ErrorActionPreference = 'Stop'
if (!$env:IMHOTEP_SIGNING_PFX_BASE64) {
    if ($env:IMHOTEP_REQUIRE_SIGNATURE -eq 'true') { throw 'Certificado obrigatório ausente' }
    Write-Warning 'Sem certificado configurado. Pacote sem assinatura Authenticode.'
    return
}
$bytes = [Convert]::FromBase64String($env:IMHOTEP_SIGNING_PFX_BASE64)
$flags = [System.Security.Cryptography.X509Certificates.X509KeyStorageFlags]::EphemeralKeySet
$cert = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($bytes,$env:IMHOTEP_SIGNING_PASSWORD,$flags)
try {
    $result = Set-AuthenticodeSignature -FilePath $Path -Certificate $cert -HashAlgorithm SHA256 -TimestampServer 'http://timestamp.digicert.com'
    if ($result.Status -ne 'Valid' -or !$result.TimeStamperCertificate) { throw "Assinatura inválida ou sem carimbo de tempo em $Path" }
    if ((Get-AuthenticodeSignature -FilePath $Path).Status -ne 'Valid') { throw 'Falha ao conferir assinatura' }
} finally {
    $cert.Dispose()
    [Array]::Clear($bytes,0,$bytes.Length)
}
