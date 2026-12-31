# Funções comuns (Windows PowerShell 5.1). Contrato de cada componente:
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

# --- Perfil -------------------------------------------------------------------

function Get-Prop { param($Object, [string]$Name) $p = $Object.PSObject.Properties[$Name]; if ($p) { , $p.Value } }

# Subconjunto de JSON Schema usado em schema/profile.schema.json (o mesmo de components/linux/lib/profile.py).
function Test-Schema {
    param($Value, $Schema, [string]$Path = 'perfil')
    $isObject = $Value -is [Management.Automation.PSCustomObject]
    $isArray = $Value -is [array]
    $isInt = $Value -is [int] -or $Value -is [long]
    $kind = Get-Prop $Schema 'type'
    $valid = switch ($kind) {
        'object' { $isObject } 'array' { $isArray } 'string' { $Value -is [string] -or $Value -is [datetime] }
        'boolean' { $Value -is [bool] } 'integer' { $isInt } default { $true }
    }
    if (-not $valid) { return "${Path}: esperado $kind" }
    $enum = Get-Prop $Schema 'enum'
    if ($enum -and $enum -cnotcontains $Value) { "${Path}: use um destes valores: $($enum -join ', ')" }
    $pattern = Get-Prop $Schema 'pattern'
    if ($pattern -and $Value -cnotmatch ($pattern -replace '\$$', '\z')) { "${Path}: formato inválido" }
    if ($isInt) {
        $min = Get-Prop $Schema 'minimum'; $max = Get-Prop $Schema 'maximum'
        if (($null -ne $min -and $Value -lt $min) -or ($null -ne $max -and $Value -gt $max)) { "${Path}: fora do intervalo permitido" }
    }
    if ($isObject) {
        $props = Get-Prop $Schema 'properties'; $extra = Get-Prop $Schema 'additionalProperties'
        foreach ($k in (Get-Prop $Schema 'required')) { if (-not $Value.PSObject.Properties[$k]) { "$Path.${k}: campo obrigatório ausente" } }
        $names = Get-Prop $Schema 'propertyNames'
        foreach ($p in $Value.PSObject.Properties) {
            if ($names -and $p.Name -cnotmatch $names.pattern) { "$Path.$($p.Name): nome não permitido" }
            $sub = if ($props) { Get-Prop $props $p.Name }
            if ($sub) { Test-Schema $p.Value $sub "$Path.$($p.Name)" }
            elseif ($extra -is [bool] -and -not $extra) { "$Path.$($p.Name): campo desconhecido" }
            elseif ($extra -is [Management.Automation.PSCustomObject]) { Test-Schema $p.Value $extra "$Path.$($p.Name)" }
        }
    }
    if ($isArray) {
        $minItems = Get-Prop $Schema 'minItems'
        if ($minItems -and $Value.Count -lt $minItems) { "${Path}: lista vazia" }
        $items = Get-Prop $Schema 'items'
        for ($i = 0; $i -lt $Value.Count; $i++) { Test-Schema $Value[$i] $items "$Path[$i]" }
    }
}
function Read-Json { param([string]$Path) [IO.File]::ReadAllText($Path) | ConvertFrom-Json }
function Read-SetupProfile {
    param([string]$Path, [string]$SchemaPath)
    try { $data = Read-Json $Path } catch { throw "Perfil ilegível: $Path ($($_.Exception.Message))" }
    $errors = @(Test-Schema $data (Read-Json $SchemaPath))
    # O formato aceita um perfil sem ela para o Linux nativo; este setup é do Windows
    if (-not $errors -and -not $data.PSObject.Properties['wsl']) { $errors = @('perfil.wsl: campo obrigatório no Windows') }
    if (-not $errors -and $data.mode -eq 'secondary' -and $data.ollama.port -eq 11434) {
        $errors = @('perfil.ollama.port: a conta secundária não pode usar a 11434, que é da principal')
    }
    if ($errors) { throw "Perfil inválido:`n$($errors -join "`n")" }
    $data
}

# --- Consultas ao sistema ---------------------------------------------------

function Test-Admin { ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(544) }
function Get-EnvVar { param([string]$Name, [string]$Target) [Environment]::GetEnvironmentVariable($Name, $Target) }
function Get-EnvNames { param([string]$Target) @([Environment]::GetEnvironmentVariables($Target).Keys) }
function Get-RegistryValue { param([string]$Path, [string]$Name) $k = Get-ItemProperty -Path $Path -ErrorAction SilentlyContinue; if ($k) { Get-Prop $k $Name } }

# Versão de um programa instalado, na máquina ou nesta conta.
function Get-AppVersion {
    param([string]$NamePattern)
    $keys = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
    Get-ItemProperty $keys -ErrorAction SilentlyContinue | Where-Object { (Get-Prop $_ 'DisplayName') -match $NamePattern } |
        ForEach-Object { Get-Prop $_ 'DisplayVersion' } | Select-Object -First 1
}
function ConvertTo-Version {
    param([string]$Text)
    if ($Text -notmatch '\d+(\.\d+){0,3}') { return $null }
    $parts = @($Matches[0].Split('.')) + '0', '0', '0', '0'
    [version]($parts[0..3] -join '.')
}
function Get-VersionState {
    param([string]$Key, [string]$Installed)
    $want = Get-Prop $script:P.versions $Key
    $now = ConvertTo-Version $Installed
    if (-not $now) { return New-State ausente "será instalada a $($want.tested)" }
    if ($now -lt (ConvertTo-Version $want.min)) { return New-State divergente "versão $Installed, abaixo da mínima $($want.min) (testada: $($want.tested))" }
    if ($now -ne (ConvertTo-Version $want.tested)) { return New-State ok "versão $Installed (testada: $($want.tested))" }
    New-State ok "versão $Installed"
}

# --- Alterações (chamar só dentro de Invoke-Change) ----------------------------

function Set-EnvVar { param([string]$Name, [string]$Value, [string]$Target) [Environment]::SetEnvironmentVariable($Name, $Value, $Target) }
function Install-Package {
    param([string]$Id, [string]$Version)
    Invoke-Checked 'winget' @('install', '--id', $Id, '--exact', '--version', $Version, '--source', 'winget', '--silent',
        '--accept-package-agreements', '--accept-source-agreements', '--disable-interactivity')
}
function Backup-File {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) { return }
    [void](New-Item -ItemType Directory -Path $script:BackupDir -Force)
    Copy-Item -LiteralPath $Path -Destination (Join-Path $script:BackupDir (Split-Path $Path -Leaf))
}
function Write-TextFile { param([string]$Path, [string]$Text) Backup-File $Path; [IO.File]::WriteAllText($Path, $Text, (New-Object Text.UTF8Encoding $false)) }

# --- Texto INI -----------------------------------------------------------------

function Get-IniValue {
    param([string]$Text, [string[]]$Sections, [string]$Key)
    $current = ''
    foreach ($line in $Text -split '\r?\n') {
        if ($line -match '^\s*\[([^\]]+)\]') { $current = $Matches[1].Trim() }
        elseif ($Sections -contains $current -and $line -match "^\s*$([regex]::Escape($Key))\s*=\s*(.*?)\s*$") { return $Matches[1] }
    }
}
# Troca a chave onde ela estiver (em qualquer das seções aceitas) ou a cria na primeira.
function Set-IniValue {
    param([string]$Text, [string[]]$Sections, [string]$Key, [string]$Value)
    $lines = New-Object System.Collections.Generic.List[string]
    if ($Text.Trim()) { foreach ($l in $Text.TrimEnd() -split '\r?\n') { $lines.Add($l) } }
    $current = ''; $insert = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^\s*\[([^\]]+)\]') { $current = $Matches[1].Trim(); if ($current -eq $Sections[0] -and $insert -lt 0) { $insert = $i + 1 } }
        elseif ($Sections -contains $current -and $lines[$i] -match "^\s*$([regex]::Escape($Key))\s*=") {
            $lines[$i] = "$Key=$Value"; return ($lines -join "`r`n") + "`r`n"
        }
    }
    if ($insert -lt 0) { if ($lines.Count) { $lines.Add('') }; $lines.Add("[$($Sections[0])]"); $insert = $lines.Count }
    $lines.Insert($insert, "$Key=$Value")
    ($lines -join "`r`n") + "`r`n"
}
