<#
.SYNOPSIS
  Cria um ponto de verificação da VM da Fase 0, com ela desligada. Sem -Apply, só mostra o que faria.
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param([Parameter(Mandatory = $true)][ValidateSet('limpa', 'instalada')][string]$Ponto, [switch]$Apply)
Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\vm.ps1"
try {
    $script:Aplicar = $Apply -and -not $WhatIfPreference
    Assert-Ambiente
    New-PontoDaFase $Ponto
    if (-not $script:Aplicar) { Write-Host 'Simulação: nada foi alterado. Repita com -Apply.' }
} catch { Write-Host "ERRO: $($_.Exception.Message)" -ForegroundColor Red; exit 1 }
