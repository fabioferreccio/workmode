# 0006: meta de recuperação de recursos

- **Situação:** aceita
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (D6 da DEM-006)

## Contexto
"Recuperar 100% dos recursos" não é uma promessa segura no WSL2: a memória só volta quando a VM para, e o disco virtual
não encolhe sozinho.

## Decisão
Ao desligar o ambiente:

| Recurso | Meta |
|---|---|
| RAM | Disponível a até 5% do valor medido antes de ligar |
| CPU e VRAM do ambiente | Zero |
| Disco | Fora do desligar; compactação é uma ação separada, com confirmação |

## Alternativas descartadas
- Priorizar economia com o ambiente ligado: mais cômodo, recupera menos.
- Compactar o disco ao desligar: lento e com mais risco para os dados.

## Consequências
- A meta vale quando nenhuma outra distro está ligada. Se houver, a CLI informa por que a VM continua.
- A medição é feita 60 s após a VM parar, em 10 ciclos. A [Fase 0](../planos/fase-0-checklist.md) confirma se 5% é
  viável, pois outros programas também mudam a memória disponível.
- Pausa automática pode existir como opção, desligada por padrão.
