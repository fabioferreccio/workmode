# Instala, reinstala e remove em silêncio, e confere o que fica. Só para uma máquina descartável do GitHub.
# Uso: testar-instalador.ps1 <instalador> <versão>
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'altera o PATH e instala programas: rode só no GitHub Actions' }

$folder = "$env:LOCALAPPDATA\Workmode"
$settings = "$env:APPDATA\dev.workmode.bandeja\bandeja.json"
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Workmode'
$environment = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
function Get-UserPath { $environment.GetValue('Path', '', 'DoNotExpandEnvironmentNames') }
function Assert([bool]$Condition, [string]$What) { if (-not $Condition) { throw "FALHOU: $What" }; "ok: $What" }
function Assert-Path([string]$Expected, [string]$What) { Assert ((Get-UserPath) -eq $Expected) "$What (esperado: $Expected | atual: $(Get-UserPath))" }
# Programas e a trava que outro processo ainda segura
function Get-Held {
    Get-ChildItem $folder -Recurse -File -Include *.exe, *.lock | Where-Object {
        try { [IO.File]::Open($_.FullName, 'Open', 'ReadWrite', 'None').Dispose(); $false } catch { $true }
    } | ForEach-Object Name
}
# O Windows e o antivírus seguram por instantes um programa que acabou de rodar. Na tela, o instalador oferece repetir; em silêncio, desiste
function Wait-Free([string]$What) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $first = @(Get-Held)
    while (@(Get-Held) -and $clock.Elapsed.TotalSeconds -lt 30) { Start-Sleep -Milliseconds 200 }
    "${What}: presos no início: [$($first -join ', ')]; livres após $($clock.ElapsedMilliseconds) ms"
}
function Invoke-Silent([string]$Program) { (Start-Process $Program -ArgumentList '/S' -Wait -PassThru).ExitCode }

# Sem item vazio: o PATH padrão do Windows termina em ";", e o instalador descarta essa sobra
$original = (@((Get-UserPath) -split ';') + '%USERPROFILE%\exemplo' | Where-Object { $_ }) -join ';'
$environment.SetValue('Path', $original, 'ExpandString')
New-Item -ItemType Directory -Force (Split-Path $settings), $folder | Out-Null
Set-Content $settings '{"profile":"C:\\perfil.json"}'

# Operação em andamento: o instalador desiste sem copiar nada
$lock = [IO.File]::Open("$folder\operacao.lock", 'OpenOrCreate', 'ReadWrite', 'ReadWrite')
$lock.Lock(0, 1)
$code = Invoke-Silent $Setup
$lock.Unlock(0, 1); $lock.Dispose()
Assert ($code -ne 0 -and -not (Test-Path "$folder\workmode.exe")) 'desiste durante uma operação'

foreach ($round in @('instala') + (1..5 | ForEach-Object { "instala por cima ($_)" })) {
    Wait-Free $round
    $code = Invoke-Silent $Setup
    Assert ($code -eq 0) "$round (código $code; presos depois: [$(@(Get-Held) -join ', ')])"
    Assert ((& "$folder\workmode.exe" --version) -eq "workmode $Version") "${round}: a CLI abre"
    Assert-Path "$original;$folder" "${round}: PATH com a pasta uma vez e o resto igual"
}
Assert ((Get-ItemPropertyValue $uninstallKey DisplayVersion) -eq $Version) 'aparece em Aplicativos instalados'
foreach ($file in 'workmode-bandeja.exe', 'LICENSE.txt', 'LICENCAS-DE-TERCEIROS.txt', 'setup\setup.ps1') { Assert (Test-Path "$folder\$file") $file }

# A janela de preparação abre de verdade, com a página, e termina inteira. Sem perfil salvo, só mostra a primeira tela
Remove-Item $settings
$window = Start-Process "$folder\workmode-bandeja.exe" '--preparar' -PassThru
for ($i = 0; $i -lt 60 -and -not $window.MainWindowHandle; $i++) { Start-Sleep -Milliseconds 500; $window.Refresh() }
Assert ($window.MainWindowTitle -eq 'Preparar este computador') 'a janela de preparação abre'
Start-Sleep 5
$page = @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object CommandLine -match 'dev\.workmode\.preparar')
Assert ($page.Count -gt 0) 'a página dela carrega'
[void]$window.CloseMainWindow()
Assert ($window.WaitForExit(20000)) 'fechar a janela encerra o programa'
for ($i = 0; $i -lt 40 -and @($page | Where-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }); $i++) { Start-Sleep -Milliseconds 500 }
Assert (-not @($page | Where-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue })) 'nenhum processo da página fica'
Assert (-not (Get-Process workmode-bandeja -ErrorAction SilentlyContinue)) 'sem perfil, não sobra bandeja aberta'
Set-Content $settings '{"profile":"C:\\perfil.json"}'
./tests/preparacao-no-windows.ps1 "$folder\workmode.exe"
$runOnce = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce'
if (-not (Test-Path $runOnce)) { New-Item $runOnce | Out-Null }
Set-ItemProperty $runOnce WorkmodePreparar 'teste'

Wait-Free 'desinstala'
Assert ((Invoke-Silent "$folder\uninstall.exe") -eq 0) 'desinstala'
for ($i = 0; $i -lt 30 -and (Test-Path $folder); $i++) { Start-Sleep 1 }
Assert (-not (Test-Path $folder)) 'a pasta do programa some'
Assert (-not (Test-Path $uninstallKey)) 'some de Aplicativos instalados'
Assert-Path $original 'PATH volta ao que era'
Assert ($null -eq (Get-Item $runOnce).GetValue('WorkmodePreparar')) 'a continuação agendada some'
Assert (Test-Path "$env:USERPROFILE\.workmode\perfil.json") 'o perfil criado fica'
Assert (Test-Path $settings) 'a preferência fica, porque ninguém pediu para apagar'
