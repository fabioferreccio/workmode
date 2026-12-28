# 0005: uso interno, sem assinatura paga

- **Situação:** aceita; licença e abertura do código definidas pela [0012](0012-codigo-publico-com-licenca-mit.md)
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (D5 da DEM-006)

## Contexto
Assinar o app custa dinheiro e exige validação de identidade. O público inicial é o próprio autor e a equipe.

## Decisão
Uso próprio e da equipe. Sem certificado pago no Windows e sem conta de desenvolvedor da Apple por enquanto.

## Alternativas descartadas
- Código aberto desde já: exige licença, suporte e lidar com avisos de segurança.
- Produto comercial: exige assinatura, revisão de licenças de terceiros e plano comercial.

## Consequências
- O Windows mostrará aviso do SmartScreen nos instaladores. Os pacotes devem sair com SHA-256 para conferência.
- Sem arquivo de licença: todos os direitos reservados. Definir uma licença antes de abrir o código.
- Rever esta decisão antes da Fase 4 ou de entregar a alguém de fora da equipe.
