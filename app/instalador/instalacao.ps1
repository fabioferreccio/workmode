# Chamado pelo instalador. Conferir: sai com 3 se houver uma operação do Workmode em andamento. Incluir e Tirar: a pasta no PATH
# da conta atual.
param([ValidateSet('Conferir', 'Incluir', 'Tirar')][string]$Acao, [string]$Pasta)

function Get-NewPath([string]$Current, [string]$Folder, [bool]$Include) {
    $items = @($Current -split ';' | Where-Object { $_ -and $_.TrimEnd('\') -ne $Folder.TrimEnd('\') })
    if ($Include) { $items += $Folder }
    $items -join ';'
}

# A mesma trava que a CLI e a bandeja usam durante uma operação
function Test-Busy([string]$Lock) {
    if (-not (Test-Path -LiteralPath $Lock)) { return $false }
    $file = [IO.File]::Open($Lock, 'Open', 'ReadWrite', 'ReadWrite')
    try { $file.Lock(0, 1); $file.Unlock(0, 1); $false } catch [IO.IOException] { $true } finally { $file.Dispose() }
}

function Update-UserPath([string]$Folder, [bool]$Include) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
    try {
        # Sem expandir: um item como %USERPROFILE%\bin precisa continuar assim
        $current = $key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        $new = Get-NewPath $current $Folder $Include
        if ($new -ne $current) { $key.SetValue('Path', $new, [Microsoft.Win32.RegistryValueKind]::ExpandString) }
    }
    finally { $key.Dispose() }
}

$ErrorActionPreference = 'Stop'
switch ($Acao) {
    'Conferir' { if (Test-Busy "$env:LOCALAPPDATA\workmode\operacao.lock") { exit 3 } }
    'Incluir' { Update-UserPath $Pasta $true }
    'Tirar' { Update-UserPath $Pasta $false }
}
