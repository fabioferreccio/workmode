# 0011: primeira bandeja sem janela

- **Situação:** aceita; janela só para preparar o computador definida pela [0018](0018-janela-so-para-preparar.md), e as de detalhes e configurações, pela
  [0019](0019-janelas-de-detalhes-e-configuracoes.md)
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (DEM-010)

## Contexto
O [estudo](../arquitetura/estudo-dem-006.md) previa, na Fase 3, menu, painel de 24 h e telemetria local em SQLite. O pedido atual
é uma bandeja enxuta. O painel exige página web, banco de dados e coleta contínua; ligar e desligar não precisa de nada disso.

## Decisão
Na Fase 3, a bandeja tem **só menu, diálogos do sistema e o consumo do momento**, em Tauri 2 e sem criar janela. Painel, gráficos
e histórico ficam para depois do uso real, com uma nova decisão.

## Alternativas descartadas
- Menu e painel juntos, como no estudo: entrega completa, porém adia o uso e traz interface web, SQLite e retenção de dados.
- Bandeja sem Tauri, só com biblioteca de ícone: menos dependências, mas contraria a [0004](0004-tauri-e-rust.md) e refaz o caminho
  quando o painel ou o instalador chegarem.

## Consequências
- Menos memória em repouso, porque sem janela não se espera processo do WebView2. A Fase 3 precisa medir.
- O custo do Tauri é pago antes de usar a parte web dele: cerca de 400 pacotes a mais no `Cargo.lock`.
- O README promete "métricas em tempo real". A Fase 3 entrega o consumo do momento, atualizado a cada minuto, sem histórico; o
  texto deve deixar isso claro quando ela sair.
