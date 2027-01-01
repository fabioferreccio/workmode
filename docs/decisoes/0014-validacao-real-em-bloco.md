# 0014: validação real em bloco, antes do lançamento

- **Situação:** aceita; lançar antes das provas, só como pré-lançamento, definido pela [0017](0017-pre-lancamento-antes-das-provas.md)
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (DEM-012)

## Contexto
O plano da Fase 3 exigia a Fase 2 provada em um Windows real antes de começar. A VM disponível não consegue rodar o WSL, como
mostram os [resultados da Fase 0](../planos/fase-0-resultados.md), e isso parava todo o trabalho seguinte.

## Decisão
- A Fase 3 pode ser implementada agora, sobre a Fase 2 ainda não provada, usando **plataforma simulada**.
- As provas reais das **Fases 0, 2 e 3 serão feitas em bloco**, em um Windows real.
- **Nenhuma versão final é lançada a partir da `main` antes de esse bloco passar.**

## Alternativas descartadas
- Esperar a prova da Fase 2: menos retrabalho, mas sem data para continuar.
- Dispensar a prova real: a simulação não mostra o comportamento do WSL, da bandeja nem da memória.

## Consequências
- **Troca aceita:** um erro na base da Fase 2, descoberto só no bloco, pode obrigar a refazer parte da Fase 3.
- Até lá, documentos e PRs dizem que o código foi testado só com simulação.
- Ordem do bloco: Fase 0, depois Fase 2, depois Fase 3. Uma falha é corrigida antes de seguir para a próxima.
- Muda só a sequência definida no plano. As metas da [0006](0006-meta-de-recuperacao.md) e o escopo da
  [0011](0011-bandeja-sem-janela.md) continuam.
