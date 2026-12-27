# back-dev

Ambiente de desenvolvimento com IA que se instala, se confere e, a partir da Fase 2, se liga e desliga.
Uso próprio e da equipe da back.

**Hoje (Fase 1):** prepara o Windows 11 com WSL2, Docker com GPU, Ollama, Maestri, agentes de IA, Git e `rag-local`.
Pode rodar quantas vezes quiser: só mexe no que falta.

**Ainda não existe:** comando para ligar e desligar, app de bandeja, instalador, suporte a Linux nativo e a macOS.

## Começar

Em um PowerShell na pasta do projeto:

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
| Editar o perfil ou escolher componentes | [Perfil e componentes](docs/referencia/perfil-e-componentes.md) |
| Entender o projeto | [Arquitetura](docs/arquitetura/visao-geral.md) |
| Saber por que é assim | [Decisões](docs/decisoes/README.md) e [estudo de viabilidade](docs/arquitetura/estudo-dem-006.md) |
| Contribuir | [Guia de contribuição](CONTRIBUTING.md) |
| Ver o que vem a seguir | [Fase 0](docs/planos/fase-0-checklist.md) e [Fase 2](docs/planos/fase-2-ciclo-na-cli.md) |

## Testes

```bash
tests/run.sh            # rápidos: shellcheck, bats, Pester e documentação, em contêineres
tests/container/run.sh  # instalação real, duas vezes, em um Ubuntu descartável
```

Precisam só do Docker e não alteram a máquina, fora as imagens baixadas.
