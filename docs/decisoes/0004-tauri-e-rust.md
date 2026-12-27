# 0004: Tauri 2 e Rust

- **Situação:** aceita
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (D4 da DEM-006)

## Contexto
Precisamos de CLI, app de bandeja e instaladores para até três sistemas, com pouco consumo em repouso.

## Decisão
Núcleo e CLI em **Rust**; bandeja em **Tauri 2**, sobre o mesmo núcleo. Os componentes em PowerShell e Bash continuam e são
chamados pelo núcleo.

## Alternativas descartadas
- Go com biblioteca de bandeja: código mais simples, mas painel e instaladores à parte.
- .NET só para Windows: melhor encaixe com o WSL, mas exigiria outro app nos demais sistemas.

## Consequências
- Tudo que a bandeja fizer existe antes na CLI.
- No Linux, clique e dica do ícone não funcionam e o GNOME exige extensão; as ações ficam no menu.
- A equipe assume o aprendizado de Rust. Reescrever componentes que já funcionam está fora do plano.
