param([ValidateSet('Create','Info','Sign')][string]$Action='Info', [string]$Path)
$ErrorActionPreference='Stop'
# A PowerShell 7 parent/CI can contribute incompatible modules to PSModulePath.
# Always load the security cmdlets shipped with the actual Windows PS host.
Import-Module (Join-Path $PSHOME 'Modules\Microsoft.PowerShell.Security\Microsoft.PowerShell.Security.psd1') -Force -ErrorAction Stop
$staRoot=Split-Path -Parent $PSScriptRoot
$staDirectory=Join-Path $staRoot '.private-signing\authenticode'
$staPfx=Join-Path $staDirectory 'sta-cloud-code-signing.pfx'
$staPasswordFile=Join-Path $staDirectory 'password.dpapi'
$staPublic=Join-Path $staDirectory 'sta-cloud-code-signing.cer'
$staManifest=Join-Path $staDirectory 'certificate.json'
Add-Type -AssemblyName System.Security

function Read-StaCertificate {
    if (-not(Test-Path -LiteralPath $staPfx) -or -not(Test-Path -LiteralPath $staPasswordFile)) { throw 'Self-signed Authenticode key is missing. Run create-authenticode.bat first.' }
    $staBytes=$null
    $staPassword=$null
    try {
        $staBytes=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($staPasswordFile),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
        $staPassword=[Text.Encoding]::UTF8.GetString($staBytes)
        $staCertificate=[Security.Cryptography.X509Certificates.X509Certificate2]::new($staPfx,$staPassword,[Security.Cryptography.X509Certificates.X509KeyStorageFlags]::EphemeralKeySet)
        if (-not $staCertificate.HasPrivateKey -or $staCertificate.NotAfter -le (Get-Date)) { $staCertificate.Dispose(); throw 'Authenticode certificate has no private key or has expired.' }
        return $staCertificate
    } finally {
        if($staBytes){[Array]::Clear($staBytes,0,$staBytes.Length)}
        $staPassword=$null
    }
}

if ($Action -eq 'Create') {
    $staExisting=@($staPfx,$staPasswordFile,$staManifest | Where-Object {Test-Path -LiteralPath $_})
    if ($staExisting.Count -gt 0) {
        if ($staExisting.Count -ne 3) { throw 'Partial Authenticode backup exists. Restore the original files; refusing to replace the key.' }
        $staCertificate=Read-StaCertificate
        try { Write-Host "Existing self-signed certificate retained: $($staCertificate.Thumbprint)" } finally {$staCertificate.Dispose()}
        exit 0
    }
    New-Item -ItemType Directory -Path $staDirectory -Force | Out-Null
    $staRandom=New-Object byte[] 48
    $staRng=[Security.Cryptography.RandomNumberGenerator]::Create()
    $staRng.GetBytes($staRandom);$staRng.Dispose()
    $staPassword=[Convert]::ToBase64String($staRandom)
    [Array]::Clear($staRandom,0,$staRandom.Length)
    $staCertificate=New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=STA Cloud, O=STA Cloud, C=VN' -FriendlyName 'STA Proxy Manager SSL - Self-signed Authenticode' -CertStoreLocation 'Cert:\CurrentUser\My' -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 -KeyExportPolicy Exportable -NotAfter (Get-Date).AddYears(3)
    $staSecure=ConvertTo-SecureString -String $staPassword -AsPlainText -Force
    try {
        Export-PfxCertificate -Cert $staCertificate -FilePath "$staPfx.pending" -Password $staSecure -CryptoAlgorithmOption AES256_SHA256 | Out-Null
        $staBytes=[Text.Encoding]::UTF8.GetBytes($staPassword)
        try { [IO.File]::WriteAllBytes("$staPasswordFile.pending",[Security.Cryptography.ProtectedData]::Protect($staBytes,$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)) }
        finally { [Array]::Clear($staBytes,0,$staBytes.Length) }
        Export-Certificate -Cert $staCertificate -FilePath $staPublic | Out-Null
        Move-Item -LiteralPath "$staPfx.pending" -Destination $staPfx
        Move-Item -LiteralPath "$staPasswordFile.pending" -Destination $staPasswordFile
        @{subject=$staCertificate.Subject;thumbprint=$staCertificate.Thumbprint;expires=$staCertificate.NotAfter.ToString('o');trust='SelfSigned; not publicly trusted';purpose='Authenticode code signing only'} | ConvertTo-Json | Set-Content -LiteralPath $staManifest -Encoding UTF8
        Write-Host "Created self-signed Authenticode certificate: $($staCertificate.Thumbprint)"
        Write-Host "Private backup: $staDirectory"
        Write-Host 'No certificate was installed in Trusted Root or Trusted Publishers. Windows/SmartScreen warnings can remain.'
    } finally { $staSecure.Dispose();$staPassword=$null }
    exit 0
}

$staCertificate=Read-StaCertificate
try {
    if ($Action -eq 'Info') {
        Write-Host "Self-signed Authenticode: $($staCertificate.Subject) | $($staCertificate.Thumbprint) | Expires: $($staCertificate.NotAfter.ToString('yyyy-MM-dd'))"
        Write-Host 'Not publicly trusted. This certificate does not replace the updater or Android signing keys.'
        exit 0
    }
    if (-not $Path -or -not(Test-Path -LiteralPath $Path -PathType Leaf)) { throw 'An existing file is required for signing.' }
    $staPath=[IO.Path]::GetFullPath($Path)
    # NSIS signs its uninstaller through a temporary filename, not always .exe.
    if ([IO.Path]::GetExtension($staPath) -ne '.ps1') {
        $staReader=[IO.BinaryReader]::new([IO.File]::OpenRead($staPath))
        try {
            if($staReader.BaseStream.Length -lt 64 -or $staReader.ReadUInt16() -ne 0x5A4D) { throw 'Signing requires a valid Windows PE or PowerShell file.' }
            $null=$staReader.BaseStream.Seek(0x3c,[IO.SeekOrigin]::Begin)
            $staPeOffset=$staReader.ReadUInt32()
            if($staPeOffset -gt $staReader.BaseStream.Length-4) { throw 'Invalid Windows PE header.' }
            $null=$staReader.BaseStream.Seek($staPeOffset,[IO.SeekOrigin]::Begin)
            if($staReader.ReadUInt32() -ne 0x4550) { throw 'Invalid Windows PE signature.' }
        } finally { $staReader.Dispose() }
    }
    $staBefore=Get-AuthenticodeSignature -LiteralPath $staPath
    $staPluginRoot=Join-Path $staRoot 'windows\src-tauri\target\release\nsis\'
    if($staPath.StartsWith($staPluginRoot,[StringComparison]::OrdinalIgnoreCase) -and $staPath.Contains('\Plugins\')) {
        $staRelative=$staPath.Substring($staPath.IndexOf('\Plugins\')+9)
        $staOriginal=Join-Path (Join-Path $env:LOCALAPPDATA 'tauri\NSIS\Plugins') $staRelative
        if($staBefore.SignerCertificate -and $staBefore.SignerCertificate.Thumbprint -eq $staCertificate.Thumbprint) {
            if(-not(Test-Path -LiteralPath $staOriginal)) { throw 'Cannot restore original third-party NSIS plugin.' }
            Copy-Item -LiteralPath $staOriginal -Destination $staPath -Force
        }
        Write-Host "Retaining third-party NSIS plugin without STA Cloud re-signing: $staPath"
        exit 0
    }
    if ($staBefore.SignerCertificate -and $staBefore.SignerCertificate.Thumbprint -ne $staCertificate.Thumbprint) { throw 'Refusing to overwrite a different publisher signature.' }
    $staResult=Set-AuthenticodeSignature -LiteralPath $staPath -Certificate $staCertificate -HashAlgorithm SHA256 -IncludeChain Signer
    $staUntrustedRoot=[ComponentModel.Win32Exception]::new([int]0x800B0109).Message
    $staAccepted=$staResult.Status -eq 'Valid' -or $staResult.Status -eq 'NotTrusted' -or ($staResult.Status -eq 'UnknownError' -and $staResult.StatusMessage.Trim().TrimEnd('.') -eq $staUntrustedRoot.Trim().TrimEnd('.'))
    if (-not $staResult.SignerCertificate -or $staResult.SignerCertificate.Thumbprint -ne $staCertificate.Thumbprint -or -not $staAccepted) { throw "Authenticode signing failed: $($staResult.Status) $($staResult.StatusMessage)" }
    if($staResult.Status -eq 'Valid') {
        Write-Host "Authenticode signed: $staPath | Windows trust: Valid"
    } else {
        Write-Host "Authenticode self-signed: $staPath | Signature applied; Windows does not trust this self-signed certificate (status: $($staResult.Status))."
    }
} finally { $staCertificate.Dispose() }
