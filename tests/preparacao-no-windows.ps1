# Cria um perfil e simula a preparação com o PowerShell 5.1 de verdade. Não aplica nada. Só para uma máquina descartável do GitHub.
# Uso: preparacao-no-windows.ps1 <workmode.exe>
param([Parameter(Mandatory)][string]$Program)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'rode só no GitHub Actions' }
[Console]::OutputEncoding = [Text.Encoding]::UTF8
function Assert([bool]$Condition, [string]$What) { if (-not $Condition) { throw "FALHOU: $What" }; "ok: $What" }

$program = (Resolve-Path $Program).Path
$folder = Split-Path $program
$setup = "$folder\setup"
if (-not (Test-Path $setup)) {
    New-Item -ItemType Directory $setup | Out-Null
    Copy-Item -Recurse setup.ps1, components, schema $setup
}
& $program init --yes
Assert ($LASTEXITCODE -eq 0 -and (Test-Path "$env:USERPROFILE\.workmode\perfil.json")) 'perfil criado com os padrões'

# A conta do GitHub é administradora, e a preparação se recusa a rodar assim
$text = & $program setup --dry-run --json | Out-String
Assert ($LASTEXITCODE -eq 1 -and ($text | ConvertFrom-Json).error -match 'aberto como administrador') 'recusa como administrador'

# Sem os direitos de administrador, a simulação vai até o fim
$file = "$folder\simulacao.json"
runas /trustlevel:0x20000 "cmd /c `"`"$program`" setup --dry-run --json > `"$file`" 2>&1`"" | Out-Null
for ($i = 0; $i -lt 120 -and -not ((Test-Path $file) -and (Get-Item $file).Length); $i++) { Start-Sleep 1 }
Start-Sleep 1
$text = [IO.File]::ReadAllText($file)
$report = $text | ConvertFrom-Json
$report.items | ForEach-Object { "{0,-10} {1,-14} {2}" -f $_.state, $_.name, $_.detail }
Assert ($report.result -eq 'planned') "simulação completa ($($report.error))"
foreach ($name in 'wsl', 'vcredist', 'ollama-dir', 'edge', 'accounts', 'wslconfig', 'vscode', 'distro') {
    Assert (@($report.items | Where-Object name -eq $name).Count -eq 1) "componente $name na lista"
}
Assert (($report.items | Where-Object name -eq 'edge').changes.Count -gt 0) 'mostra o que seria feito'
