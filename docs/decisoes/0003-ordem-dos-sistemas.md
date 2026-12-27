# 0003: ordem dos sistemas

- **Situação:** aceita
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (D3 da DEM-006)

## Contexto
O uso atual é Windows com WSL. Cada sistema a mais multiplica testes e suporte, e não há Mac confirmado.

## Decisão
Um sistema por vez: Windows + WSL, depois Linux nativo, depois macOS **se houver um Mac para teste**.

## Alternativas descartadas
- Só Windows + WSL: entrega antes, mas abre mão dos outros sistemas.
- Os três juntos: maior custo e risco, sem uso imediato.

## Consequências
- O núcleo separa o que é comum do que é de cada sistema desde o início.
- Nada é declarado compatível com um sistema antes de passar nos testes nele.
