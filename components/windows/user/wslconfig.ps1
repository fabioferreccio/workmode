# Limites do WSL em ~/.wslconfig. Depende de: nada. Administrador: não.
$script:WslConfig = Join-Path $env:USERPROFILE '.wslconfig'
# Seções aceitas por chave; a primeira é a da documentação atual, a outra é a antiga, que ainda funciona.
$script:WslKeys = [ordered]@{
    memory = @('wsl2'); processors = @('wsl2'); swap = @('wsl2')
    networkingMode = @('wsl2', 'experimental'); dnsTunneling = @('wsl2', 'experimental'); autoProxy = @('wsl2', 'experimental')
    autoMemoryReclaim = @('experimental'); sparseVhd = @('experimental')
}
function Get-WslWanted { param([string]$Key) $v = Get-Prop $script:P.wsl $Key; if ($v -is [bool]) { "$v".ToLower() } else { "$v" } }
function Get-WslText { if (Test-Path -LiteralPath $script:WslConfig) { [IO.File]::ReadAllText($script:WslConfig) } else { '' } }
Register-Component -Name 'wslconfig' -Scope User -Check {
    $text = Get-WslText; $absent = @(); $other = @()
    foreach ($k in $script:WslKeys.Keys) {
        $now = Get-IniValue $text $script:WslKeys[$k] $k; $want = Get-WslWanted $k
        if ($null -eq $now) { $absent += $k } elseif ($now -ne $want) { $other += "$k=$now (perfil: $want)" }
    }
    if ($other) { return New-State divergente ($other -join ', ') }
    if ($absent) { return New-State ausente "faltam: $($absent -join ', ')" }
    New-State ok "memória $($script:P.wsl.memory)"
} -Apply {
    $text = Get-WslText
    foreach ($k in $script:WslKeys.Keys) {
        if ((Get-IniValue $text $script:WslKeys[$k] $k) -ne (Get-WslWanted $k)) { $text = Set-IniValue $text $script:WslKeys[$k] $k (Get-WslWanted $k) }
    }
    Invoke-Change "gravar $($script:WslConfig), com backup" { Write-TextFile $script:WslConfig $text }
    Write-Line "    Para valer: feche o que estiver aberto no WSL e rode 'wsl --shutdown'" 'Yellow'
}
