# O PowerShell que o platform/ em Rust executa, com o Windows simulado.

Describe 'medição de memória' {
    BeforeAll {
        function Get-CimInstance { param($ClassName) }
        $fonte = [IO.File]::ReadAllText([IO.Path]::Combine($PSScriptRoot, '..', '..', 'platform', 'src', 'windows.rs'))
        if ($fonte -notmatch '(?s)const MEASURE: &str = "(.*?)";') { throw 'MEASURE não encontrado em windows.rs' }
        # No Rust, "\" no fim da linha emenda com a próxima
        $script:Medir = [scriptblock]::Create(($Matches[1] -replace '\\\r?\n\s*', ''))
        Mock Get-CimInstance { [pscustomobject]@{ FreePhysicalMemory = 8192000; TotalVisibleMemorySize = 32768000 } }
    }
    It 'soma a memória da VM ligada' {
        Mock Get-Process { [pscustomobject]@{ WorkingSet64 = 2200MB; PrivateMemorySize64 = 3000MB } }
        & $script:Medir | Should -Be '8000 2200 3000 32000'
    }
    It 'devolve zero com a VM parada' {
        Mock Get-Process { }
        & $script:Medir | Should -Be '8000 0 0 32000'
    }
}

Describe 'memória por aplicativo' {
    BeforeAll {
        function Get-CimInstance { param($ClassName, $Property) }
        $fonte = [IO.File]::ReadAllText([IO.Path]::Combine($PSScriptRoot, '..', '..', 'platform', 'src', 'windows.rs'))
        if ($fonte -notmatch '(?s)const APPS: &str = "(.*?)";') { throw 'APPS não encontrado em windows.rs' }
        $script:Listar = [scriptblock]::Create(($Matches[1] -replace '\\\r?\n\s*', ''))
    }
    It 'mostra só a memória privada e o nome' {
        Mock Get-CimInstance { [pscustomobject]@{ Name = 'msedge#1'; WorkingSetPrivate = 2048; CommandLine = 'segredo' } }
        & $script:Listar | Should -Be '2048 msedge#1'
    }
    It 'usa a memória inteira se o contador não responder' {
        Mock Get-CimInstance { throw 'contador indisponível' }
        Mock Get-Process { [pscustomobject]@{ Name = 'Code'; WorkingSet64 = 4096; Path = 'C:\segredo' } }
        & $script:Listar | Should -Be '4096 Code'
    }
}
