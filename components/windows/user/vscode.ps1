# VS Code nesta conta. Depende de: nada. Administrador: não.
Register-Component -Name 'vscode' -Scope User -Check {
    Get-VersionState 'vscode' (Get-AppVersion '^Microsoft Visual Studio Code\b')
} -Apply {
    $v = $script:P.versions.vscode.tested
    Invoke-Change "instalar VS Code $v nesta conta" { Install-Package 'Microsoft.VisualStudioCode' $v }
}
