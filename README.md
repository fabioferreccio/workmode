# Workmode

**Ligue seu ambiente de dev e IA com 1 clique. Desligue e recupere seu PC.**

O Workmode vive na bandeja do sistema e na CLI para separar trabalho e lazer na mesma máquina. Com um clique, sobe ou
encerra todo o seu ambiente de desenvolvimento e IA (WSL dedicada, Docker, agentes e Ollama),
devolvendo RAM, CPU e VRAM ao fim do expediente e mostrando o consumo de memória na bandeja.

> **One click to enter work mode. One click to get your PC back.**
>
> Workmode lives in your system tray and CLI to keep work and personal life cleanly separated on the same machine. With a
> single click, start or shut down your entire dev and AI stack (dedicated WSL, Docker, AI agents, and Ollama),
> reclaiming RAM, CPU, and VRAM when you clock out, with memory usage shown right in the tray.

![Janela Detalhes do Workmode com os medidores de memória e de vídeo, as abas e os maiores consumos](docs/design/capturas/detalhes.png)

## Situação

Os textos acima descrevem o produto planejado. Uso próprio e da equipe da back.

**Hoje (Fase 1):** prepara o Windows 11 com WSL2, Docker com GPU, Ollama, Maestri, agentes de IA, Git e `rag-local`.
Pode rodar quantas vezes quiser: só mexe no que falta.

**Em construção (Fases 2 e 3):** a [CLI `workmode`](docs/referencia/cli.md) e a [bandeja](docs/guias/usar-a-bandeja.md), com menu
conforme o estado, as janelas **Detalhes** (ao vivo, com memória de vídeo, ações em um item só e compactação do disco do WSL),
**Configurações** (troca rápida de perfil, controle opcional do Ollama, automação, desligada por padrão, e aviso de versão nova, só a pedido e sem instalar nada) e **Projetos** (os repositórios Git e
um clique para abrir o lazygit em cada um), o **Liberar memória**, que não fecha nada, e um atalho para abrir o terminal nos projetos. As janelas passaram em tela virtual no Linux, com Docker, Ollama e placa de vídeo
simulados. O GitHub testa, em Windows descartável, abrir as quatro janelas, compactar um disco virtual, encerrar um programa, mudar o início
automático do Ollama e parar os processos dele. Faltam as provas em uso real: no Windows 11 (distro, Ollama, Terminal do Windows, memória de vídeo
devolvida, um dia de automação), em um GNOME e com o lazygit de verdade. Serão feitas [em bloco](docs/decisoes/0014-validacao-real-em-bloco.md). Os
[pré-lançamentos](docs/decisoes/0017-pre-lancamento-antes-das-provas.md) saem antes delas.

**Em preparação (Fase 4):** o [instalador do Windows](docs/planos/fase-4-lancamentos-e-instalador-windows.md) e a
[preparação guiada](docs/guias/usar-a-bandeja.md#3-preparar-o-computador), que cria o perfil, mostra o que falta, instala e liga, pela janela ou
pelo terminal. O instalador já instala, reinstala por cima e remove em um Windows descartável do GitHub. A preparação só teve a
simulação testada nele: instalar de verdade, pedir administrador, continuar depois de reiniciar, criar o usuário do
Ubuntu e abrir a janela em um Windows em uso ainda não foram provados.

**Em preparação (Fase 5):** o [Linux nativo](docs/planos/fase-5-linux.md). A CLI e a bandeja já funcionam em contêiner, com Docker de
verdade, mas não foram provadas em uma máquina em uso nem em um GNOME real. O pacote
`.deb` já é gerado e testado em contêiner, no Ubuntu 24.04 e 26.04.

**Ainda não existe:** macOS. O quanto de memória volta ao desligar ainda precisa ser provado na [Fase 0](docs/planos/fase-0-checklist.md).

## Começar

1. [Baixe, confira](docs/guias/baixar-e-conferir.md) e instale o Workmode. Ainda é pré-lançamento: use em uma máquina de teste.
2. Abra-o. No primeiro uso, a janela **Preparar este computador** pergunta o que precisa, mostra o que falta e só instala depois que você
   confirmar. No Linux nativo, ela só confere.

Prefere o terminal? `workmode setup` faz o mesmo, e `workmode setup --dry-run` só mostra.

Para usar o setup direto do código, em um PowerShell na pasta do projeto:

```powershell
copy config\primary.example.json config\primary.json
notepad config\primary.json
powershell -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1 -ProfilePath config\primary.json -DryRun
```

O `-DryRun` só mostra o que mudaria. Para aplicar, siga o [guia de instalação](docs/guias/instalar.md).

> A parte Windows só foi testada com simulações. Antes de usar em uma máquina importante, veja a
> [Fase 0](docs/planos/fase-0-checklist.md).

## Documentação

| Quero | Leia |
|---|---|
| Instalar | [Guia de instalação](docs/guias/instalar.md) e [passos manuais](docs/guias/passos-manuais.md) |
| Baixar uma versão e conferir | [Baixar e conferir](docs/guias/baixar-e-conferir.md) |
| Editar o perfil ou escolher componentes | [Perfil e componentes](docs/referencia/perfil-e-componentes.md) |
| Fazer as provas em VM (Fase 0) | [Guia da VM](docs/guias/fase-0-vm.md) |
| Ligar e desligar o ambiente | [Usar a bandeja](docs/guias/usar-a-bandeja.md) ou [usar a CLI](docs/guias/usar-a-cli.md) |
| Conhecer a CLI | [Referência da CLI](docs/referencia/cli.md) |
| Entender o projeto | [Arquitetura](docs/arquitetura/visao-geral.md), [arquitetura da bandeja](docs/arquitetura/bandeja.md), [padrões](docs/arquitetura/padroes.md) e [glossário](docs/arquitetura/glossario.md) |
| Saber por que é assim | [Decisões](docs/decisoes/README.md) e [estudo de viabilidade](docs/arquitetura/estudo-dem-006.md) |
| Contribuir | [Guia de contribuição](CONTRIBUTING.md) e [versionamento](docs/guias/versionamento.md) |
| Saber o que mudou | [CHANGELOG](CHANGELOG.md) |
| Ver o que vem a seguir | [Fase 0](docs/planos/fase-0-checklist.md), [Fase 2](docs/planos/fase-2-ciclo-na-cli.md), [Fase 3](docs/planos/fase-3-bandeja.md), [Fase 4](docs/planos/fase-4-lancamentos-e-instalador-windows.md) e [Fase 5](docs/planos/fase-5-linux.md) |

## Licença

[MIT](LICENSE).

## Testes

```bash
tests/run.sh            # rápidos: shellcheck, actionlint, bats, Pester, Rust, documentação e versão, em contêineres
tests/container/run.sh  # instalação real, duas vezes, em um Ubuntu descartável
```

Precisam só do Docker (o Rust também roda em contêiner) e não alteram a máquina, fora as imagens baixadas.
