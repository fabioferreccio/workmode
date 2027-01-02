# Contas secundárias do Windows. Depende de: nada. Administrador: sim.
function Get-SecondaryAccount { param([string]$Name) Get-LocalUser -Name $Name -ErrorAction SilentlyContinue }
function Test-AccountAdmin {
    param($User)
    @(Get-LocalGroupMember -SID 'S-1-5-32-544' -ErrorAction SilentlyContinue | Where-Object { $_.SID -eq $User.SID }).Count -gt 0
}
Register-Component -Name 'accounts' -Scope Machine -Check {
    $absent = @(); $other = @()
    foreach ($name in $script:P.machine.secondaryUsers) {
        $u = Get-SecondaryAccount $name
        if (-not $u) { $absent += $name }
        elseif (-not $u.Enabled) { $other += "$name está desativada" }
        elseif (Test-AccountAdmin $u) { $other += "$name é administradora: os modelos não ficam protegidos dela" }
    }
    if ($other) { return New-State divergente ($other -join '; ') }
    if ($absent) { return New-State ausente "faltam as contas: $($absent -join ', ')" }
    New-State ok $(if ($script:P.machine.secondaryUsers.Count) { $script:P.machine.secondaryUsers -join ', ' } else { 'nenhuma conta secundária no perfil' })
} -Apply {
    foreach ($name in $script:P.machine.secondaryUsers) {
        if (Get-SecondaryAccount $name) { Write-Line "    ${name}: já existe; ajuste-a à mão em Configurações > Contas"; continue }
        Invoke-Change "criar a conta local padrão '$name' (a senha é pedida na hora)" {
            $password = Read-Host "    Senha para $name" -AsSecureString
            if ($password.Length -eq 0) { throw 'a senha não pode ficar vazia' }
            [void](New-LocalUser -Name $name -Password $password)
            Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $name
        }
    }
}
