# Variáveis, pacotes e arquivos. Chame só dentro de Invoke-Change.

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
