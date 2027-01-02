# Contrato de cada componente, e o que aparece na tela e no log (Windows PowerShell 5.1):
#   Check  devolve New-State ok | ausente | divergente e nunca altera nada.
#   Apply  altera o sistema somente dentro de Invoke-Change.

$script:Components = New-Object System.Collections.ArrayList
$script:Mode = 'Verify'
$script:LogFile = $null
$script:BackupDir = $null

function Register-Component {
    param([string]$Name, [string]$Scope, [scriptblock]$Check, [scriptblock]$Apply)
    [void]$script:Components.Add([pscustomobject]@{ Name = $Name; Scope = $Scope; Check = $Check; Apply = $Apply })
}
function New-State {
    param([ValidateSet('ok', 'ausente', 'divergente')][string]$State, [string]$Detail = '')
    [pscustomobject]@{ State = $State; Detail = $Detail }
}

# Só o texto escrito aqui vai para o log; a saída dos instaladores fica apenas na tela.
function Write-Line {
    param([string]$Text, [string]$Color = 'Gray')
    Write-Host $Text -ForegroundColor $Color
    if ($script:Mode -eq 'Apply' -and $script:LogFile) {
        [IO.File]::AppendAllText($script:LogFile, "$(Get-Date -Format HH:mm:ss) $Text`r`n")
    }
}

# Única porta de saída para alterações: na simulação, só descreve.
function Invoke-Change {
    param([string]$Text, [scriptblock]$Action)
    if ($script:Mode -ne 'Apply') { Write-Line "    [simulação] $Text"; return }
    Write-Line "    -> $Text"
    & $Action
}

# Executa um programa. No PowerShell 5.1, o stderr de um programa não pode virar exceção.
function Invoke-Native {
    param([string]$File, [string[]]$Arguments, [switch]$Show)
    $ErrorActionPreference = 'Continue'
    if ($Show) { & $File @Arguments | Out-Host; $out = '' } else { $out = (& $File @Arguments 2>$null | Out-String) }
    [pscustomobject]@{ Code = $LASTEXITCODE; Output = $out }
}
function Invoke-Checked {
    param([string]$File, [string[]]$Arguments)
    $r = Invoke-Native $File $Arguments -Show
    if ($r.Code -ne 0) { throw "$File terminou com o código $($r.Code)" }
}
