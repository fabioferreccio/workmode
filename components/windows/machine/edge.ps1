# Políticas de memória do Edge, se o perfil pedir. Depende de: nada. Administrador: sim.
# Políticas do Edge valem para todas as contas e mostram "gerenciado pela organização".
$script:EdgeKey = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge'
function Get-EdgeWanted {
    $e = $script:P.machine.edgePolicies
    [ordered]@{ StartupBoostEnabled = 0; BackgroundModeEnabled = 0; NetworkPredictionOptions = 2; SleepingTabsEnabled = 1
        SleepingTabsTimeout = $e.sleepingTabsSeconds; TotalMemoryLimitMb = $e.memoryLimitMb }
}
Register-Component -Name 'edge' -Scope Machine -Check {
    if (-not $script:P.machine.edgePolicies.enabled) { return New-State ok 'desligado no perfil' }
    $absent = @(); $other = @(); $want = Get-EdgeWanted
    foreach ($k in $want.Keys) {
        $now = Get-RegistryValue $script:EdgeKey $k
        if ($null -eq $now) { $absent += $k } elseif ($now -ne $want[$k]) { $other += "$k=$now" }
    }
    if ($other) { return New-State divergente ($other -join ', ') }
    if ($absent) { return New-State ausente "políticas: $($absent -join ', ')" }
    New-State ok
} -Apply {
    $want = Get-EdgeWanted
    if (-not (Test-Path $script:EdgeKey)) { Invoke-Change 'criar a chave de políticas do Edge' { [void](New-Item -Path $script:EdgeKey -Force) } }
    foreach ($k in $want.Keys) {
        if ((Get-RegistryValue $script:EdgeKey $k) -ne $want[$k]) {
            Invoke-Change "Edge: $k=$($want[$k])" { [void](New-ItemProperty -Path $script:EdgeKey -Name $k -Value $want[$k] -PropertyType DWord -Force) }
        }
    }
}
