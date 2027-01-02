# Abre cada janela de verdade e espera um texto dela: prova que os arquivos da página carregaram e que ela conversa com o programa.
# Só abre e fecha. Só para uma máquina descartável do GitHub, sem perfil salvo.
# Uso: janelas-no-windows.ps1 <workmode-bandeja.exe>
param([Parameter(Mandatory)][string]$Program)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'rode só no GitHub Actions' }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

# O mesmo que um leitor de tela vê
$root = [Windows.Automation.AutomationElement]::RootElement
$all = [Windows.Automation.Condition]::TrueCondition
function Get-Texts([int]$Id) {
    $mine = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ProcessIdProperty), $Id
    foreach ($window in $root.FindAll('Children', $mine)) { foreach ($item in $window.FindAll('Descendants', $all)) { $item.Current.Name } }
}
$program = (Resolve-Path $Program).Path
foreach ($item in @(
        @('--preparar', 'Escolher um arquivo de perfil'),
        @('--projetos', 'Preparar este computador'),
        @('--detalhes', 'Preparar este computador'),
        @('--configuracoes', 'Salvar alterações')
    )) {
    $argument, $expected = $item
    $window = Start-Process $program $argument -PassThru
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 500
        # A página muda enquanto é lida
        try { $texts = @(Get-Texts $window.Id | Where-Object { $_ }) } catch { $texts = @("$_") }
        $found = @($texts | Where-Object { $_ -like "*$expected*" }).Count -gt 0
    } until ($found -or $window.HasExited -or $clock.Elapsed.TotalSeconds -gt 60)
    if (-not $window.HasExited) { Stop-Process $window; $window.WaitForExit() }
    if (-not $found) { throw "FALHOU: ${argument}: a página não mostrou '$expected'. À vista: $($texts -join ' | ')" }
    "ok: ${argument}: a página carregou em $($clock.ElapsedMilliseconds) ms"
}
