<#
.SYNOPSIS
  Remove a VM da Fase 0, os pontos, o disco e a ISO, e mede o espaço liberado. Sem -Apply, só mostra o que faria.
.DESCRIPTION
  Só mexe no que criar-vm.ps1 criou ou registrou. Pede confirmação. Se parar no meio, pode ser repetido.
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param([switch]$Apply, [switch]$ManterIso, [string]$Evidencias = 'C:\workmode-f0-roteiro\evidencias')
Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\vm.ps1"
try {
    $script:Aplicar = $Apply -and -not $WhatIfPreference
    Assert-Ambiente
    Remove-VmDaFase -ManterIso:$ManterIso -Evidencias $Evidencias
    if (-not $script:Aplicar) { Write-Host 'Simulação: nada foi alterado. Repita com -Apply.' }
} catch { Write-Host "ERRO: $($_.Exception.Message)" -ForegroundColor Red; exit 1 }
