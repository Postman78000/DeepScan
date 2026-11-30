<#
.SYNOPSIS
    Met à jour, à la demande, le dépôt des sources (et son wiki).

.DESCRIPTION
    Actualise les pages recopiées du wiki, valide toutes les modifications (les exclusions du
    .gitignore sont respectées), envoie la branche courante, puis met à jour le wiki s'il existe.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\publier-sources.ps1 -Message "Correction de la coupe"
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$Message
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$workspace = Split-Path -Parent $root
Set-Location $root

function Invoke-Checked([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "Échec (code $LASTEXITCODE) : $Program $($Arguments -join ' ')"
    }
}

Invoke-Checked node @('scripts/publication.mjs', 'wiki-sources')
Invoke-Checked git @('-C', $workspace, 'add', '--all')
Write-Host ""
Write-Host "Fichiers envoyés :"
Invoke-Checked git @('-C', $workspace, '-c', 'core.quotepath=false', 'diff', '--cached', '--stat')
& git -C $workspace diff --cached --quiet
if ($LASTEXITCODE -eq 0) {
    Write-Host "Aucune modification à valider."
} else {
    Invoke-Checked git @('-C', $workspace, 'commit', '-q', '-m', $Message)
}
# Une publication de version ajoute un commit (releases/) sur main, côté GitHub : le reprendre.
if ((& git -C $workspace branch --show-current) -eq 'main') {
    Invoke-Checked git @('-C', $workspace, 'pull', '-q', '--rebase', 'origin', 'main')
}
Invoke-Checked git @('-C', $workspace, 'push', '-u', 'origin', 'HEAD')
Invoke-Checked node @('scripts/publication.mjs', 'wiki-sources', '--publier')
Write-Host "Dépôt des sources à jour." -ForegroundColor Green
