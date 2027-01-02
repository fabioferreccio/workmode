# Visual C++ Redistributable. Depende de: nada. Administrador: sim.
Register-Component -Name 'vcredist' -Scope Machine -Check {
    Get-VersionState 'vcredist' (Get-RegistryValue 'HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64' 'Version')
} -Apply {
    $v = $script:P.versions.vcredist.tested
    Invoke-Change "instalar Visual C++ Redistributable x64 $v" { Install-Package 'Microsoft.VCRedist.2015+.x64' "$v.0" }
}
