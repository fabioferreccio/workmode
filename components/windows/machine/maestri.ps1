# Maestri, para todas as contas. Depende de: nada. Administrador: sim.
Register-Component -Name 'maestri' -Scope Machine -Check {
    Get-VersionState 'maestri' (Get-AppVersion '^Maestri\b')
} -Apply {
    $v = $script:P.versions.maestri.tested
    Invoke-Change "instalar Maestri $v" { Install-Package 'EvercraftLabs.Maestri' $v }
}
