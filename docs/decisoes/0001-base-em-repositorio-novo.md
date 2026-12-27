# 0001: base atual em repositório novo

- **Situação:** aceita; o arquivamento do legado foi adiado pela [0009](0009-adiar-arquivamento-do-legado.md)
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (D1 da DEM-006)

## Contexto
O `automacao-setup-dev-ia` instala e confere, com testes. O `wsl-dev-workstation` liga e desliga o ambiente, mas não tem
testes e contém scripts que podem apagar a distro sem conferir o backup.

## Decisão
Usar o `automacao-setup-dev-ia` como base deste repositório. Do legado entram só ideias, reescritas. O legado será arquivado.

## Alternativas descartadas
- Evoluir dentro do repositório legado: misturaria históricos e manteria código perigoso acessível.
- Manter os dois separados: menos esforço, mas sem um produto único.

## Consequências
- O primeiro commit é a base sem alterações, para permitir comparação.
- Nenhum script do legado é copiado.
- Arquivar o repositório no GitHub é uma ação externa e **ainda não foi feita**; depende de autorização.
