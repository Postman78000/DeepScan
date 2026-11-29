<#
.SYNOPSIS
    Construit l'installateur Windows de DeepScan.

.DESCRIPTION
    Vérifie les prérequis, installe les dépendances JavaScript, lance les tests, compile la
    ligne de commande et l'application, puis produit l'installateur NSIS (et MSI sur demande)
    dans le dossier « installateur ».
    Compatible avec Windows PowerShell 5.1 et PowerShell 7.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1

.EXAMPLE
    scripts\build-installer.ps1 -Msi -OfflineWebView2
#>
[CmdletBinding()]
param(
    # Ne pas lancer les tests avant de construire.
    [switch]$SkipTests,
    # Produire aussi un paquet MSI (déploiement en entreprise).
    [switch]$Msi,
    # Embarquer l'installateur complet de WebView2 (environ 130 Mo de plus), pour les postes sans Internet.
    [switch]$OfflineWebView2
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Write-Step([string]$Text) {
    Write-Host ""
    Write-Host "==> $Text" -ForegroundColor Cyan
}

# Un programme externe qui échoue n'arrête pas PowerShell tout seul.
function Invoke-Checked([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "Échec (code $LASTEXITCODE) : $Program $($Arguments -join ' ')"
    }
}

Write-Step "Vérification des prérequis"
$missing = @()
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $missing += "Rust (https://rustup.rs)"
}
if (-not (Get-Command node -ErrorAction SilentlyContinue)) {
    $missing += "Node.js 20 ou plus récent (https://nodejs.org)"
}
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$msvc = $null
if (Test-Path $vswhere) {
    $msvc = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}
if (-not $msvc) {
    $missing += "Visual Studio Build Tools, charge de travail « Développement Desktop en C++ »"
}
if ($missing.Count -gt 0) {
    throw "Prérequis manquants :`n - $($missing -join "`n - ")"
}
Invoke-Checked cargo @('--version')
Invoke-Checked node @('--version')

$hostLine = (& rustc -vV) | Where-Object { $_ -like 'host:*' }
$triple = ($hostLine -split ':', 2)[1].Trim()
if ($triple -notlike '*windows*') {
    throw "Ce script construit l'installateur Windows ; chaîne Rust détectée : $triple"
}

# La version est déclarée à trois endroits ; ils doivent concorder.
$versionCargo = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
$versionTauri = (Get-Content src-tauri\tauri.conf.json -Raw -Encoding UTF8 | ConvertFrom-Json).version
$versionNode = (Get-Content package.json -Raw -Encoding UTF8 | ConvertFrom-Json).version
if (($versionCargo -ne $versionTauri) -or ($versionCargo -ne $versionNode)) {
    throw "Versions différentes : Cargo.toml $versionCargo, tauri.conf.json $versionTauri, package.json $versionNode"
}
Write-Host "DeepScan $versionCargo pour $triple"

Write-Step "Dépendances JavaScript"
Invoke-Checked npm @('ci', '--no-fund', '--no-audit')

Write-Step "Interface (contrôle des types et construction)"
Invoke-Checked npm @('run', 'ui:build')

if (-not $SkipTests) {
    Write-Step "Tests"
    Invoke-Checked cargo @('test', '--workspace', '--locked')
}

Write-Step "Ligne de commande"
Invoke-Checked cargo @('build', '--release', '--locked', '-p', 'deepscan-cli')
$binaries = Join-Path $root 'src-tauri\binaries'
New-Item -ItemType Directory -Force $binaries | Out-Null
Copy-Item (Join-Path $root 'target\release\deepscan-cli.exe') (Join-Path $binaries "deepscan-cli-$triple.exe") -Force

Write-Step "Application et installateur"
$bundles = 'nsis'
if ($Msi) { $bundles = 'nsis,msi' }
$arguments = @('run', 'tauri', '--', 'build', '--bundles', $bundles,
    '--config', 'src-tauri/tauri.installer.conf.json')
if ($OfflineWebView2) {
    $arguments += @('--config', 'src-tauri/tauri.offline.conf.json')
}
$bundleRoot = Join-Path $root 'target\release\bundle'
if (Test-Path $bundleRoot) {
    # Les installateurs d'une construction précédente ne doivent pas être repris.
    Remove-Item $bundleRoot -Recurse -Force -Confirm:$false
}
Invoke-Checked npm $arguments

Write-Step "Résultat"
$output = Join-Path $root 'installateur'
New-Item -ItemType Directory -Force $output | Out-Null
$produced = @(Get-ChildItem $bundleRoot -Recurse -File | Where-Object { $_.Extension -in '.exe', '.msi' })
if ($produced.Count -eq 0) {
    throw "Aucun installateur produit dans $bundleRoot"
}
foreach ($file in $produced) {
    $destination = Join-Path $output $file.Name
    Copy-Item $file.FullName $destination -Force
    $hash = (Get-FileHash $destination -Algorithm SHA256).Hash.ToLower()
    Set-Content -Path "$destination.sha256" -Value "$hash  $($file.Name)" -Encoding ascii
    $size = [math]::Round($file.Length / 1MB, 1)
    Write-Host "$destination  ($size Mo)" -ForegroundColor Green
    Write-Host "SHA-256 : $hash"
}
Write-Host ""
Write-Host "L'installateur n'est pas signé : Windows SmartScreen affichera un avertissement." -ForegroundColor Yellow
