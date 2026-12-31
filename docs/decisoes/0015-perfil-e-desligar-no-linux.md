# 0015: perfil e desligar no Linux nativo

- **Situação:** aceita; item 3 definido pela [0016](0016-servicos-da-conta-no-linux.md)
- **Data:** 2026-12-31
- **Quem decidiu:** o responsável pelo projeto (DEM-014)

## Contexto
O perfil exigia a seção `wsl`, que não tem sentido em um Linux instalado direto na máquina. E lá não há distro para encerrar: o
Docker, os terminais e os editores são da própria máquina, e podem ter outros usos além do Workmode.

## Decisão
1. **`wsl` é opcional no formato do perfil** e continua **obrigatória no Windows**. Lá, o setup, a CLI e a bandeja recusam um perfil sem ela.
2. No Linux nativo, `pause` e `off` **param só os contêineres dos serviços do perfil** e descarregam os modelos do Ollama.
3. O `off` também para os **serviços opcionais declarados no perfil**.
4. O `off` **nunca desliga o computador**, nem encerra terminal, editor, agente ou o serviço do Docker.

## Alternativas descartadas
- Formato de perfil próprio para o Linux: dois formatos para manter e perfis que não servem nos dois sistemas.
- Parar todos os contêineres, como no Windows: lá a distro é dedicada; aqui atingiria outros usos da máquina.

## Consequências
- Perfis atuais continuam válidos, sem mudança.
- O mesmo perfil pode servir nos dois sistemas: no Linux, a seção `wsl` é ignorada.
- Contêiner fora do perfil continua rodando, e o `pause` e o `off` avisam quantos são.
- O `off` só devolve a memória do que ele para: a meta da [0006](0006-meta-de-recuperacao.md) vale para os serviços do perfil.
- **Falta definir** como declarar os serviços opcionais do item 3. Até lá não há campo para eles, e o `off` para o mesmo que o `pause`.
- Os outros campos próprios do Windows, como `windowsUser`, `machine` e `ollama.modelsDir`, continuam obrigatórios e são
  ignorados no Linux. Mudar isso pede outra decisão.
