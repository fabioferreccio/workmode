# 0016: serviços da conta no perfil do Linux

- **Situação:** aceita
- **Data:** 2026-12-31
- **Quem decidiu:** o responsável pelo projeto (DEM-014)

## Contexto
A [0015](0015-perfil-e-desligar-no-linux.md) diz que, no Linux nativo, o `off` também para os serviços opcionais do perfil, mas não
definiu como declará-los. Parte do ambiente pode rodar fora do Docker: uma API, um túnel, um indexador.

## Decisão
O perfil ganha o campo opcional `lifecycle.userServices`, com nomes de serviços `systemd` **da própria conta** (`systemctl --user`).

| Comando | O que faz com eles |
|---|---|
| `on` | Liga os que estão parados, depois dos contêineres e na ordem da lista |
| `pause` | Não mexe |
| `off` | Para os que estão rodando, antes dos contêineres e na ordem contrária |

## Alternativas descartadas
- Arquivos extras do Docker Compose, parados só pelo `off`: não atende o que roda fora do Docker.
- Deixar o campo para depois: o item 3 da 0015 ficaria sem efeito.

## Consequências
- Não pede senha de administrador e não alcança serviço do sistema, nem o do Docker.
- O Workmode não cria, instala nem apaga serviço: só liga e para os que a pessoa já tem.
- Só aceita nome terminado em `.service`. No Windows, o campo é aceito e ignorado.
- Quem para o serviço é o `systemd`, com as regras dele: por padrão, **mata o que não parar em 90 s**. É diferente dos contêineres, que
  o Workmode nunca mata.
- O estado "Pausado" passa a existir no Linux: serviço da conta rodando e nenhum contêiner do perfil, quando o
  perfil tem `composeFiles`.
