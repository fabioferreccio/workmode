<#
.SYNOPSIS
  Setup do ambiente Dev+IA: Windows 11, WSL2, Ollama na GPU e Maestri.
.DESCRIPTION
  Sem -DryRun nem -Apply, só verifica. Em PowerShell de administrador cuida da máquina;
  em PowerShell normal, da sua conta e do WSL.
  Saída: 0 tudo certo | 1 erro | 2 há pendências
.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1 -ProfilePath config\primary.json -DryRun
#>
[CmdletBinding(DefaultParameterSetName = 'Verify')]
param(
    [Parameter(Mandatory = $true)][string]$ProfilePath,
    [Parameter(ParameterSetName = 'Verify')][switch]$Verify,
    [Parameter(ParameterSetName = 'DryRun', Mandatory = $true)][switch]$DryRun,
    [Parameter(ParameterSetName = 'Apply', Mandatory = $true)][switch]$Apply,
    [string[]]$Only = @(),
    [string[]]$Overwrite = @()
)
Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$env:WSL_UTF8 = '1'

foreach ($name in 'contract', 'profile', 'system', 'changes', 'ini', 'runner') { . "$PSScriptRoot\components\windows\lib\$name.ps1" }
foreach ($name in 'wsl', 'vcredist', 'maestri', 'ollama-dir', 'edge', 'accounts') { . "$PSScriptRoot\components\windows\machine\$name.ps1" }
foreach ($name in 'wslconfig', 'ollama-env', 'ollama', 'ollama-models', 'vscode', 'distro', 'linux') { . "$PSScriptRoot\components\windows\user\$name.ps1" }

try {
    $script:Root = $PSScriptRoot
    $script:ProfileFile = (Resolve-Path -LiteralPath $ProfilePath).ProviderPath
    $script:P = Read-SetupProfile $script:ProfileFile (Join-Path $PSScriptRoot 'schema\profile.schema.json')
    exit (Invoke-Setup -Mode $PSCmdlet.ParameterSetName -Only $Only -Overwrite $Overwrite)
} catch {
    Write-Host "ERRO: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
