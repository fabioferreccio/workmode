# Consultas ao sistema e versões. Nada aqui altera.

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
