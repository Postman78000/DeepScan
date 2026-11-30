<#
.SYNOPSIS
    Construit l'installateur Windows de DeepScan et publie la nouvelle version.

.DESCRIPTION
    Vérifie les prérequis, incrémente la version, installe les dépendances JavaScript, lance les
    tests, compile la ligne de commande et l'application, produit l'installateur NSIS (et MSI sur
    demande) dans le dossier « installateur », puis crée la release GitHub avec l'installateur et
    met à jour la page des versions (releases/) : accueil, historique et documentation.

    Avant de publier, décrire les nouveautés dans docs\nouveautes.md.

    Les sources ne sont envoyées que sur demande (-PublierSources).
    Si la construction échoue, la version précédente est rétablie.
    Compatible avec Windows PowerShell 5.1 et PowerShell 7.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
    Version corrective (x.y.z+1), construite et publiée.

.EXAMPLE
    scripts\build-installer.ps1 -Mineure -PublierSources

.EXAMPLE
    scripts\build-installer.ps1 -SansPublication
    Construction d'essai : version inchangée, rien n'est envoyé.
#>
[CmdletBinding()]
param(
    # Incrémenter le deuxième chiffre (x.y+1.0).
    [switch]$Mineure,
    # Incrémenter le premier chiffre (x+1.0.0).
    [switch]$Majeure,
    # Ne pas incrémenter : reconstruire (et republier) la version courante.
    [switch]$GarderVersion,
    # Construction d'essai : version inchangée et aucun envoi.
    [switch]$SansPublication,
    # Après publication, valider et envoyer aussi le dépôt des sources.
    [switch]$PublierSources,
    # Ne pas lancer les tests (réservé aux constructions d'essai).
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

if (($Mineure -and $Majeure) -or ($GarderVersion -and ($Mineure -or $Majeure))) {
    throw "Choisir un seul parmi -Mineure, -Majeure et -GarderVersion"
}
if ($SansPublication -and ($PublierSources -or $Mineure -or $Majeure)) {
    throw "-SansPublication ne change pas la version et n'envoie rien"
}
if ($SkipTests -and -not $SansPublication) {
    throw "Une version publiée doit être testée : -SkipTests demande -SansPublication"
}

# Le script est lancé par PowerShell : la sortie de node est lue en UTF-8.
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false

$previousVersion = (Invoke-Checked node @('scripts/version.mjs', 'lire')) -join ''
$version = $previousVersion
if (-not $GarderVersion -and -not $SansPublication) {
    $level = 'correctif'
    if ($Mineure) { $level = 'mineure' }
    if ($Majeure) { $level = 'majeure' }
    $version = (Invoke-Checked node @('scripts/version.mjs', 'suivante', $level)) -join ''
}
if (-not $SansPublication) {
    Write-Step "Contrôle avant publication (version $version)"
    # Avant la longue construction : droits GitHub et nouveautés décrites.
    Invoke-Checked node @('scripts/publication.mjs', 'verifier', '--version', $version)
}

# Les fichiers de version sont rétablis si la construction échoue.
$backup = @{}
$succeeded = $false
$previousRustFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
if ($version -ne $previousVersion) {
    foreach ($name in (Invoke-Checked node @('scripts/version.mjs', 'fichiers'))) {
        $path = Join-Path $root $name
        $backup[$path] = [System.IO.File]::ReadAllBytes($path)
    }
    Invoke-Checked node @('scripts/version.mjs', 'appliquer', $version)
}
Write-Host "DeepScan $version (précédente : $previousVersion) pour $triple"

# Les exécutables distribués ne doivent pas contenir les chemins du poste de construction
# (nom de l'utilisateur Windows). Le séparateur attendu par Cargo est le caractère 0x1F.
$env:CARGO_ENCODED_RUSTFLAGS = @(
    "--remap-path-prefix=$env:USERPROFILE=~",
    "--remap-path-prefix=$root=deepscan"
) -join [char]0x1F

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
# Contrôle de confidentialité des deux exécutables distribués.
$latin1 = [System.Text.Encoding]::GetEncoding(28591)
foreach ($name in 'deepscan.exe', 'deepscan-cli.exe') {
    $content = $latin1.GetString([System.IO.File]::ReadAllBytes((Join-Path $root "target\release\$name")))
    if ($content.IndexOf($env:USERPROFILE, [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {
        throw "$name contient encore le chemin du profil Windows : publication annulée"
    }
}
$published = @()
foreach ($file in $produced) {
    $destination = Join-Path $output $file.Name
    Copy-Item $file.FullName $destination -Force
    $hash = (Get-FileHash $destination -Algorithm SHA256).Hash.ToLower()
    Set-Content -Path "$destination.sha256" -Value "$hash  $($file.Name)" -Encoding ascii
    $published += @($destination, "$destination.sha256")
    $size = [math]::Round($file.Length / 1MB, 1)
    Write-Host "$destination  ($size Mo)" -ForegroundColor Green
    Write-Host "SHA-256 : $hash"
}
$succeeded = $true
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previousRustFlags
    if (-not $succeeded) {
        foreach ($path in $backup.Keys) { [System.IO.File]::WriteAllBytes($path, $backup[$path]) }
        if ($backup.Count -gt 0) { Write-Host "Construction interrompue : version $previousVersion rétablie." -ForegroundColor Yellow }
    }
}

if ($SansPublication) {
    Write-Host ""
    Write-Host "Construction d'essai : rien n'a été publié." -ForegroundColor Yellow
} else {
    Write-Step "Publication de la version $version"
    $arguments = @('scripts/publication.mjs', 'release', '--version', $version)
    foreach ($path in $published) { $arguments += @('--fichier', $path) }
    & node @arguments
    if ($LASTEXITCODE -ne 0) {
        throw "L'installateur est construit mais la publication a échoué. Corriger, puis relancer avec -GarderVersion."
    }
    if ($PublierSources) {
        Write-Step "Dépôt des sources"
        & (Join-Path $PSScriptRoot 'publier-sources.ps1') -Message "Version $version"
    } else {
        Write-Host "Le dépôt des sources n'a pas été modifié (scripts\publier-sources.ps1 sur demande)."
    }
}

Write-Host ""
Write-Host "L'installateur n'est pas signé : Windows SmartScreen affichera un avertissement." -ForegroundColor Yellow
