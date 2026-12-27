<#
.SYNOPSIS
  Cria a VM temporária da Fase 0. Sem -Apply, só mostra o que faria.
.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File .\criar-vm.ps1 -IsoPath C:\Users\voce\Downloads\Win11.iso
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param([Parameter(Mandatory = $true)][string]$IsoPath, [string]$SwitchName, [switch]$Apply)
Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\vm.ps1"
try {
    $script:Aplicar = $Apply -and -not $WhatIfPreference
    Assert-Ambiente
    New-VmDaFase $IsoPath $SwitchName
    if ($script:Aplicar) { Write-Host 'Pronto. A VM está desligada; siga o passo 2 do guia.' -ForegroundColor Green }
    else { Write-Host 'Simulação: nada foi alterado. Repita com -Apply.' }
} catch { Write-Host "ERRO: $($_.Exception.Message)" -ForegroundColor Red; exit 1 }
