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

foreach ($round in 'instala', 'instala por cima') {
    Assert ((Invoke-Silent $Setup) -eq 0) $round
    Assert ((& "$folder\workmode.exe" --version) -eq "workmode $Version") "${round}: a CLI abre"
    Assert-Path "$original;$folder" "${round}: PATH com a pasta uma vez e o resto igual"
}
Assert ((Get-ItemPropertyValue $uninstallKey DisplayVersion) -eq $Version) 'aparece em Aplicativos instalados'
foreach ($file in 'workmode-bandeja.exe', 'LICENSE.txt', 'LICENCAS-DE-TERCEIROS.txt', 'setup\setup.ps1') { Assert (Test-Path "$folder\$file") $file }

Assert ((Invoke-Silent "$folder\uninstall.exe") -eq 0) 'desinstala'
for ($i = 0; $i -lt 30 -and (Test-Path $folder); $i++) { Start-Sleep 1 }
Assert (-not (Test-Path $folder)) 'a pasta do programa some'
Assert (-not (Test-Path $uninstallKey)) 'some de Aplicativos instalados'
Assert-Path $original 'PATH volta ao que era'
Assert (Test-Path $settings) 'a preferência fica, porque ninguém pediu para apagar'
