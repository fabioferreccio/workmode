# 0009: adiar o arquivamento do legado

- **Situação:** aceita
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (DEM-006)

## Contexto
A [0001](0001-base-em-repositorio-novo.md) prevê arquivar o `wsl-dev-workstation` no GitHub. O Workmode ainda não liga nem
desliga o ambiente, que é o que o legado faz.

## Decisão
Arquivar só quando as duas condições valerem: **Fase 2 pronta** e **Workmode publicado**.

## Alternativas descartadas
- Arquivar agora: deixaria o endereço público sem um substituto para indicar.
- Não arquivar: manteria scripts perigosos sem aviso por tempo indefinido.

## Consequências
- Até lá, os scripts que podem apagar a distro (`migrate-to-work-drive.ps1`, `provision-machine.ps1` e `reset-wsl.ps1`)
  continuam públicos e sem aviso. Não os use.
- Publicar o Workmode envolve a [0005](0005-uso-interno.md): repositório privado da equipe ou público com licença.
- Antes de arquivar, incluir no README do legado o endereço do Workmode.
