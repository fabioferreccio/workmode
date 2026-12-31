# Mudanças

Formato [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e versões [SemVer 2.0.0](https://semver.org/lang/pt-BR/).
Como lançar: [versionamento](docs/guias/versionamento.md).

## [Unreleased]

### Adicionado
- CLI `workmode` para ligar, pausar, desligar e consultar o ambiente, com `--dry-run` e `--json`. Testada só com simulação.
- `workmode status` mostra no Windows a distro, a memória, os contêineres, os agentes, os editores, os terminais e os modelos do
  Ollama, sem ligar a VM.
- `workmode on` liga a distro, a mantém ligada sem terminal aberto e sobe os serviços do perfil.
- `workmode pause` para os contêineres, sem forçar, e descarrega os modelos do Ollama.
- `workmode off` faz o mesmo, lista o que será fechado, pede confirmação, encerra só a distro do perfil e mostra quanto de
  memória voltou.
- `workmode status` explica um ambiente que ficou pela metade e diz o que fazer.
- Bandeja do Windows, ainda sem prova em um Windows real: mostra o estado, a memória e o que está aberto, e
  liga, pausa e desliga o ambiente. O desligar lista o que será fechado e sempre pergunta. Pode abrir com o Windows, só na sua conta; vem desmarcado.
- Instalador do Windows, por conta e sem administrador, com a bandeja, a CLI e o setup. Ainda sem prova em um Windows real.
- Uma operação por vez: `on`, `pause` e `off` se recusam a começar enquanto outra estiver em andamento.
- Guias para gerar e usar a CLI e a bandeja, com solução de problemas.
- Campo opcional `lifecycle` no perfil: serviços que a CLI vai subir e prazo para parar contêineres. Perfis antigos continuam
  válidos.
- `workmode` no Linux nativo, ainda sem prova em uma máquina real: `status`, `on`, `pause` e `off` controlam só os serviços do
  perfil e os modelos do Ollama. O `off` não encerra terminal, editor, agente nem o Docker. Dentro do WSL, recusa e aponta o Windows.
- Campo opcional `lifecycle.userServices` no perfil, só para o Linux nativo: serviços `systemd` da própria conta que o `on` liga e o
  `off` para. O `pause` não mexe neles.
- Bandeja no Linux nativo, ainda sem prova em um GNOME real, com as mesmas ações do Windows. Se o ambiente gráfico não mostra
  ícones, ela explica o que fazer, mostra o estado e fecha. Dentro do WSL, recusa e aponta o Windows.
- Pacote `.deb` para o Ubuntu 24.04 e 26.04, com a bandeja, a CLI e o atalho. Não cria serviço, conta nem grupo. Ainda sem prova em uma
  máquina real.
- A seção `wsl` do perfil passa a ser opcional, para o Linux nativo. No Windows ela continua obrigatória.
- Guia e scripts da Fase 0: criar a VM temporária no Hyper-V, fazer as provas e remover tudo, com o espaço liberado medido.

### Alterado
- O código passa a ter licença MIT.
- A descrição do produto não promete mais modo nativo.

### Corrigido
- O componente `wsl` no Windows agora verifica e ativa o recurso `VirtualMachinePlatform` na etapa de administrador, evitando
  falha por falta de elevação ao instalar a distribuição em contas secundárias.

## [0.1.0] - 2026-12-27

Primeira versão, com a base que instala e confere o ambiente. Ainda não liga nem desliga. A parte Windows foi testada só com
simulações.

### Adicionado
- Instalação e conferência do ambiente no Windows 11 com WSL2: Docker com GPU, Ollama, Maestri, agentes, Git e `rag-local`.
- Modos de conferir, simular e aplicar, com backup e sem mudanças na segunda execução.
- Perfil em JSON validado, com conta principal e conta secundária.
- Guias, arquitetura, decisões 0001 a 0010 e planos das Fases 0 e 2.
- Fluxo de trabalho no Git, matriz de versão e conferência automática de versão, histórico e links.

### Alterado
- O projeto passa a se chamar Workmode. Os identificadores `setup-dev-ia` continuam os mesmos.
- Em relação ao `automacao-setup-dev-ia`, o código foi para `components/` e o esquema do perfil para `schema/`.
