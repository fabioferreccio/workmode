# Fase 0: checklist em VM Windows 11

**Objetivo:** provar o que só foi simulado e confirmar as metas antes de construir a Fase 2.
**Situação:** não iniciada. Só a função de medição foi testada, em PowerShell 5.1; os demais comandos ainda não rodaram.

Faça tudo **dentro da VM**. Vários passos desligam o WSL.

## 1. Preparar a VM
- [ ] Windows 11 Pro ou Enterprise, 4 processadores, 12 GB de RAM **fixa**, 100 GB de disco. Com 8 GB, use `memory` de 4 GB no perfil.
- [ ] Virtualização aninhada ligada, com a VM desligada. No Hyper-V, em PowerShell de administrador do hospedeiro:
  ```powershell
  Set-VMProcessor -VMName workmode-f0 -ExposeVirtualizationExtensions $true
  Set-VMMemory -VMName workmode-f0 -DynamicMemoryEnabled $false
  ```
- [ ] Duas contas: uma administradora (principal) e uma padrão (secundária).
- [ ] Ponto de verificação da VM criado: `limpa`.
- [ ] Anotar versões do Windows, do PowerShell e do WSL.

Ativar o Hyper-V no computador real muda o sistema e exige reinício: decisão de quem o usa.

**A VM não cobre GPU.** VRAM e Docker com GPU precisam de uma máquina física, em um segundo momento.

## 2. Instalação real
Siga o [guia de instalação](../guias/instalar.md) com perfis próprios da VM.

- [ ] I1. `-Verify` e `-DryRun` rodam no PowerShell 5.1 sem erro e não alteram nada.
- [ ] I2. `-Apply` como administrador conclui a parte da máquina; o reinício não perde o progresso.
- [ ] I3. `-Apply` na conta principal chega a 0 pendências, fora o que depende de GPU.
- [ ] I4. Segundo `-Apply` mostra `0 alterado(s)`.
- [ ] I5. Conta secundária: não altera a máquina e usa a porta 11435.
- [ ] I6. Um `.wslconfig` existente mantém as linhas que não são do perfil e ganha backup.
- [ ] I7. Logs sem nome nem e-mail.
- [ ] Ponto de verificação da VM criado: `instalada`.

## 3. Medição
Cole no PowerShell normal:

```powershell
function Get-Medida {
    param([string]$Momento)
    $so = Get-CimInstance Win32_OperatingSystem
    $vm = Get-Process vmmemWSL -ErrorAction SilentlyContinue
    [pscustomobject]@{
        Momento       = $Momento
        Hora          = Get-Date -Format 'HH:mm:ss'
        DisponivelMB  = [int]($so.FreePhysicalMemory / 1KB)
        VmResidenteMB = if ($vm) { [int]($vm.WorkingSet64 / 1MB) } else { 0 }
        VmPrivadaMB   = if ($vm) { [int]($vm.PrivateMemorySize64 / 1MB) } else { 0 }
    }
}
```

A memória residente da VM varia bastante mesmo sem carga; por isso registramos também a privada. O que decide a meta é a
memória disponível no Windows.

## 4. Ciclo de ligar e desligar
Instale uma segunda distro para P3: `wsl --install Debian --name outra --no-launch`.

| # | Prova | Como | Passa se |
|---|---|---|---|
| P1 | Medir não acorda a VM | `wsl --shutdown`; esperar; `Get-Medida`, `wsl --list --running` e `wsl --list --verbose` 5 vezes | `VmResidenteMB` continua 0 |
| P2 | O ambiente fica de pé sem terminal | Subir um contêiner com `-d`, fechar todos os terminais e medir por 5 min | Registrar se para e em quanto tempo |
| P2b | Sessão que mantém ligado | Repetir P2 com `wsl -d <distro> --exec sleep infinity` em janela oculta | Contêiner ativo após 5 min |
| P3 | Outra distro segura a VM | Ligar as duas e usar `--terminate` só na nossa | A outra continua funcionando e a VM também |
| P4 | A VM para sozinha | `--terminate` na única distro ligada, sem `--shutdown` | Registrar o tempo; o padrão documentado é 60 s |
| P5 | Parada limpa | Postgres gravando; `docker stop` e depois `--terminate`; religar | Dados íntegros, sem recuperação no log |
| P6 | Parada forçada | Igual, com `--terminate` direto | Registrar o que acontece |
| P7 | Duas contas abertas | WSL ligado nas duas; desligar em uma | Registrar se cada conta tem sua VM |
| P8 | Uso pessoal na mesma distro | Com um terminal e um editor abertos na `Ubuntu`, usar `--terminate` | Registrar o que fecha e o que se perde, para o aviso do `off` |

- [ ] P1 · [ ] P2 · [ ] P2b · [ ] P3 · [ ] P4 · [ ] P5 · [ ] P6 · [ ] P7 · [ ] P8

## 5. Meta de RAM: 10 ciclos
1. VM parada há 2 min: `Get-Medida 'base'`.
2. Ligar a distro, subir Postgres e fazer um build de imagem.
3. `Get-Medida 'ligado'`.
4. Parar os contêineres e a distro. Esperar a VM sumir e mais 60 s.
5. `Get-Medida 'desligado'`.

**Passa se** `DisponivelMB` em `desligado` for pelo menos 95% de `base` nos 10 ciclos.
Faça também 3 pares de medidas `base` com 5 min de intervalo **sem ligar nada**: se só isso já variar mais de 5%, a meta
precisa de outra forma de medir.

- [ ] 10 ciclos registrados · [ ] variação natural registrada

## 6. `wslc`, só observação
- [ ] A VM do `wslc` some depois de ocioso? Em quanto tempo?
- [ ] Ele funciona com a distro dedicada desligada?
- [ ] Como está o suporte a Compose na versão atual?

## 7. Encerrar
- [ ] Resultados em `docs/planos/fase-0-resultados.md`: versões, tabela dos ciclos e resultado de cada prova.
- [ ] Falhas da instalação corrigidas, com teste que as reproduza.
- [ ] Metas da [decisão 0006](../decisoes/0006-meta-de-recuperacao.md) confirmadas ou nova decisão proposta.
- [ ] Plano da [Fase 2](fase-2-ciclo-na-cli.md) ajustado.

**Sai da Fase 0 quando** I1 a I7, P1, P2b, P3 e P5 passarem, P8 estiver registrada e os 10 ciclos estiverem registrados.
