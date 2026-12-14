<#
.SYNOPSIS
    Podpisuje cyfrowo 64-bitowe pliki Lightning dla Windows (Certum Open Source / SimplySign,
    certyfikat PFX lub tryb testowy self-signed).

.EXAMPLE
    # Podpisanie certyfikatem z magazynu Windows (np. Certum SimplySign Open Source):
    .\scripts\sign_windows_release.ps1 -CertSubject "Open Source Developer"

.EXAMPLE
    # Lokalny test procesu podpisywania (darmowy certyfikat samopodpisany):
    .\scripts\sign_windows_release.ps1 -SelfSignedTest
#>
[CmdletBinding()]
param(
    [string]$CertSubject = "Open Source Developer",
    [string]$CertThumbprint = "",
    [string]$PfxPath = "",
    [string]$PfxPassword = "",
    [string]$TimestampUrl = "http://time.certum.pl",
    [switch]$SelfSignedTest,
    [string[]]$TargetFiles = @(
        "target\release\sparkle_app.exe",
        "dist\Lightning_Installer\setup_lightning.exe"
    )
)

$ErrorActionPreference = "Stop"

function Find-SignTool {
    $cmd = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $kitsRoot = "C:\Program Files (x86)\Windows Kits\10\bin"
    if (Test-Path $kitsRoot) {
        $found = Get-ChildItem -Path $kitsRoot -Recurse -Filter "signtool.exe" -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match "\\x64\\signtool\.exe$" } |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($found) { return $found.FullName }
    }
    throw "Nie znaleziono signtool.exe (Windows 10/11 SDK)."
}

$signtool = Find-SignTool
Write-Host "Znaleziono signtool: $signtool" -ForegroundColor Cyan

if ($SelfSignedTest) {
    $existing = Get-ChildItem Cert:\CurrentUser\My |
        Where-Object { $_.Subject -eq "CN=Lightning Local Test Signer" } |
        Select-Object -First 1
    if (-not $existing) {
        Write-Host "Tworzenie lokalnego testowego certyfikatu podpisywania kodu..." -ForegroundColor Yellow
        $existing = New-SelfSignedCertificate `
            -Type CodeSigningCert `
            -Subject "CN=Lightning Local Test Signer" `
            -CertStoreLocation "Cert:\CurrentUser\My" `
            -NotAfter (Get-Date).AddYears(1)
    }
    $CertThumbprint = $existing.Thumbprint
    Write-Host "Używany testowy certyfikat (Thumbprint: $CertThumbprint)" -ForegroundColor Yellow
}

foreach ($relFile in $TargetFiles) {
    if (-not (Test-Path $relFile)) {
        Write-Warning "Pominięto nieistniejący plik: $relFile"
        continue
    }
    $fullPath = (Resolve-Path $relFile).Path
    Write-Host "Podpisywanie: $fullPath ..." -ForegroundColor Green

    $args = @("sign", "/fd", "SHA256", "/d", "Lightning V11", "/du", "https://github.com/V1B3hR/Blyskawica")
    if ($PfxPath) {
        $args += @("/f", $PfxPath)
        if ($PfxPassword) { $args += @("/p", $PfxPassword) }
    } elseif ($CertThumbprint) {
        $args += @("/sha1", $CertThumbprint)
    } else {
        $args += @("/n", $CertSubject)
    }

    if (-not $SelfSignedTest -and $TimestampUrl) {
        $args += @("/tr", $TimestampUrl, "/td", "SHA256")
    }
    $args += $fullPath

    & $signtool @args
    if ($LASTEXITCODE -ne 0) {
        throw "Podpisywanie nie powiodło się dla: $fullPath (kod $LASTEXITCODE)"
    }
}

Write-Host "`nGotowe! Podpisano wskazane pliki Lightning." -ForegroundColor Green
