# Pasta única dos modelos do Ollama, que só a conta principal altera. Depende de: nada. Administrador: sim.
# Pasta única de modelos: a conta principal altera; as demais só leem.

# Contas (SID) com permissão de escrita, fora administradores, sistema e dono dos arquivos.
function Get-ModelWriters {
    param([string]$Path)
    $trusted = 'S-1-5-32-544', 'S-1-5-18', 'S-1-3-0'
    $write = 0x500D0156  # escrever, criar, apagar, trocar permissões ou dono, e os genéricos equivalentes
    @((Get-Acl -LiteralPath $Path).GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier]) |
        Where-Object { $_.AccessControlType -eq 'Allow' -and ([int]$_.FileSystemRights -band $write) } |
        ForEach-Object { $_.IdentityReference.Value } | Where-Object { $trusted -notcontains $_ } | Select-Object -Unique)
}
function Get-AccountSid {
    param([string]$Name)
    (New-Object Security.Principal.NTAccount $Name).Translate([Security.Principal.SecurityIdentifier]).Value
}
function Test-SharedSid { param([string]$Sid) $Sid -in 'S-1-1-0', 'S-1-5-11', 'S-1-5-32-545', 'S-1-5-4' }

Register-Component -Name 'ollama-dir' -Scope Machine -Check {
    $dir = $script:P.ollama.modelsDir
    $var = Get-EnvVar 'OLLAMA_MODELS' 'Machine'
    if ($var -and $var -ne $dir) { return New-State divergente "OLLAMA_MODELS da máquina é $var" }
    if (-not (Test-Path -LiteralPath $dir)) { return New-State ausente "falta $dir" }
    if (-not $var) { return New-State ausente 'falta OLLAMA_MODELS para toda a máquina' }
    $open = @(Get-ModelWriters $dir | Where-Object { Test-SharedSid $_ })
    if ($open) { return New-State divergente "qualquer conta pode alterar ou apagar os modelos em $dir" }
    if ($script:P.mode -eq 'secondary' -and (Get-ModelWriters $dir) -contains (Get-AccountSid $env:USERNAME)) {
        return New-State divergente 'esta conta secundária pode alterar os modelos'
    }
    New-State ok $dir
} -Apply {
    $dir = $script:P.ollama.modelsDir
    $source = Join-Path $env:USERPROFILE '.ollama\models'
    if (Get-Process -Name 'ollama', 'ollama app', 'llama-server' -ErrorAction SilentlyContinue) {
        if ($script:Mode -eq 'Apply') { throw 'feche o Ollama pela bandeja do sistema, em todas as contas, e rode de novo' }
        Write-Line '    Antes de aplicar: feche o Ollama pela bandeja do sistema'
    }
    $sid = Get-AccountSid $env:USERNAME
    if (-not (Test-Path -LiteralPath $dir)) { Invoke-Change "criar $dir" { [void](New-Item -ItemType Directory -Path $dir -Force) } }
    if ((Test-Path -LiteralPath $source) -and $source -ne $dir -and (Get-ChildItem -LiteralPath $source -Recurse -File | Select-Object -First 1)) {
        Invoke-Change "mover os modelos de $source para $dir, sem trocar os que já existem" {
            $r = Invoke-Native 'robocopy.exe' @($source, $dir, '/E', '/MOVE', '/XC', '/XN', '/XO', '/COPY:DT', '/R:1', '/W:1', '/NP', '/NFL', '/NDL') -Show
            if ($r.Code -ge 8) { throw "robocopy terminou com o código $($r.Code)" }
        }
    }
    Invoke-Change "permissões de ${dir}: $env:USERNAME altera; as demais contas só leem" {
        Invoke-Checked 'icacls.exe' @($dir, '/inheritance:r', '/grant:r', '*S-1-5-32-544:(OI)(CI)F', '*S-1-5-18:(OI)(CI)F', "*${sid}:(OI)(CI)M", '*S-1-5-32-545:(OI)(CI)RX', '/Q')
        # Permissões avulsas (ex.: Usuários autenticados) não saem com /grant:r
        foreach ($id in Get-ModelWriters $dir) { if ($id -ne $sid) { Invoke-Checked 'icacls.exe' @($dir, '/remove:g', "*$id", '/Q') } }
        if (Get-ChildItem -LiteralPath $dir) { Invoke-Checked 'icacls.exe' @("$dir\*", '/reset', '/T', '/Q') }
        Invoke-Checked 'icacls.exe' @($dir, '/grant:r', '*S-1-5-32-545:(OI)(CI)RX', '/Q')
    }
    Invoke-Change "definir OLLAMA_MODELS=$dir para toda a máquina" { Set-EnvVar 'OLLAMA_MODELS' $dir 'Machine' }
}
