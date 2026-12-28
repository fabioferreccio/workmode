# O PowerShell que a CLI em Rust executa, com o Windows simulado.

Describe 'medição da CLI' {
    BeforeAll {
        function Get-CimInstance { param($ClassName) }
        $fonte = [IO.File]::ReadAllText([IO.Path]::Combine($PSScriptRoot, '..', '..', 'cli', 'src', 'windows.rs'))
        if ($fonte -notmatch '(?s)const MEASURE: &str = "(.*?)";') { throw 'MEASURE não encontrado em windows.rs' }
        # No Rust, "\" no fim da linha emenda com a próxima
        $script:Medir = [scriptblock]::Create(($Matches[1] -replace '\\\r?\n\s*', ''))
        Mock Get-CimInstance { [pscustomobject]@{ FreePhysicalMemory = 8192000 } }
    }
    It 'soma a memória da VM ligada' {
        Mock Get-Process { [pscustomobject]@{ WorkingSet64 = 2200MB; PrivateMemorySize64 = 3000MB } }
        & $script:Medir | Should -Be '8000 2200 3000'
    }
    It 'devolve zero com a VM parada' {
        Mock Get-Process { }
        & $script:Medir | Should -Be '8000 0 0'
    }
}
