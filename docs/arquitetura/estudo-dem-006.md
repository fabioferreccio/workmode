# DEM-006: fusão do `automacao-setup-dev-ia` com o `wsl-dev-workstation`

> Cópia do estudo aprovado em 27/12/2026, anterior ao repositório. As seções 7 e 8 foram resolvidas nas
> [decisões](../decisoes/README.md); em caso de diferença, valem as decisões. O nome provisório
> `back-dev` virou [Workmode](../decisoes/0007-nome-workmode.md).

Estudo de viabilidade e arquitetura. Escopo `pessoal`, 27/12/2026, setor Forja. Nada foi implementado.

**Como ler as afirmações:** `[medido]` foi observado nesta máquina; `[fonte n]` está na documentação listada no fim;
`[a validar]` é conhecimento técnico ou hipótese que a Fase 0 precisa provar.

## 1. Conclusão

**É viável, mas não como junção de código.** O projeto atual vira a base. Do legado aproveitamos a ideia central, um
botão de ligar e desligar o trabalho, e reescrevemos o pouco que serve.

1. **O que devolve RAM é parar a VM, não usar Docker.** Todas as distros WSL2 da conta dividem uma única VM [fonte 2].
   Pôr tudo em contêineres melhora isolamento e limpeza, mas não libera memória sozinho.
2. **Recuperar 100% só é promessa segura no Linux nativo.** No Windows e no macOS dá para devolver quase tudo
   *desligando* a VM; com ela ligada, só parte. O disco não volta sozinho.
3. **Nesta máquina o ganho hoje é modesto.** A VM ocupa de 2,2 a 3,0 GB dos cerca de 21,7 GB em uso [medido]. O teto
   configurado é 12 GB, então o ganho cresce com builds e contêineres pesados.
4. **Existe uma opção nova da Microsoft, o `wslc`,** com VM própria, limite de memória próprio e desligamento automático
   por ociosidade [fontes 4 e 5]. Já está instalado aqui (3.0.5) [medido]. Ainda não tem Compose [fonte 6]: é para
   acompanhar, não para adotar já.
5. **Recomendação:** ambiente em distro WSL dedicada, serviços em Docker Engine dentro dela, Ollama no sistema
   hospedeiro e um app de bandeja que liga, desliga e mostra o consumo. Windows primeiro, depois Linux, depois macOS.

## 2. Legado e projeto atual

| Tema | Legado `wsl-dev-workstation` | `automacao-setup-dev-ia` |
|---|---|---|
| Tamanho e histórico | 1 commit em `main` (05/04/2026) e 1 na branch `chore/add-features`; 19 arquivos, cerca de 1.500 linhas | Cerca de 3.200 linhas; ainda não é repositório Git |
| Foco | Ciclo diário: ligar, desligar, modo lazer | Instalação idempotente e verificável |
| Configuração | Valores fixos (`C:\Worker`, `W:`, `Ubuntu`) | Perfil JSON validado por esquema |
| Simulação e backup | Não tem | `-Verify`, `-DryRun`, backup e log |
| Testes | Nenhum | shellcheck, 20 bats, 60 Pester, E2E em contêiner |
| Docker | Docker Desktop | Docker Engine na distro, sem Docker Desktop |
| IA | Antigravity | Claude, Codex, Antigravity, Ollama, `rag-local`, Maestri |
| Contas | Uma | Principal e secundária |
| Desligar o ambiente | **Tem** | **Não tem** |
| Licença | Repositório público, sem licença | Sem licença |

Os dois se completam em um ponto: o atual sabe *instalar e conferir*; o legado sabe *ligar e desligar*.

### O que fazer com cada parte do legado

| Parte | Destino | Motivo |
|---|---|---|
| Ligar e desligar (`start-work`, `stop-work`) | **Reescrever** | É o valor do legado, mas encerra programas à força |
| Dev Containers | **Aproveitar a ideia** | Bom isolamento por projeto; hoje só há .NET 8 |
| `kubectl`, túnel SSH, atalhos do Explorer | **Componentes opcionais** | Úteis para alguns; a versão do `kubectl` está fixa na 1.29 |
| Windows Sandbox para .NET Framework | **Opcional, só Windows** | Nicho; corrigir a exposição das chaves SSH |
| Disco `W:` com links simbólicos | **Descartar** | Frágil, exige administrador e não libera RAM |
| Migração `C:` → `W:` e `reset-wsl` | **Descartar** | Risco de perda de dados |
| `optimize-wsl` | **Descartar** | O componente `wslconfig` atual já faz isso preservando o arquivo |

### Problemas encontrados no legado

**Quem ainda usa esses scripts deveria parar de usar os três primeiros.**

1. **Pode apagar o Ubuntu inteiro.** `migrate-to-work-drive.ps1:172-175` exporta, apaga a distro e reimporta sem conferir
   se a exportação deu certo, com os erros silenciados. `provision-machine.ps1:232-235` faz a mesma sequência.
2. **Apaga sem perguntar.** `reset-wsl.ps1:9` remove a distro sem confirmação nem backup.
3. **Pode apagar a pasta original após uma cópia incompleta.** `migrate-to-work-drive.ps1:81-92` ignora o resultado do
   `robocopy`. A restauração da branch (`restore-from-work-drive.ps1:62`) apaga a pasta local existente sem backup.
4. **Fecha IDEs à força** (`stop-work.ps1:21`): trabalho não salvo se perde.
5. **Sobrescreve o `.wslconfig` inteiro** (`optimize-wsl.ps1:27`) e põe `autoMemoryReclaim` e `sparseVhd` em `[wsl2]`,
   quando a documentação os define em `[experimental]` [fonte 1]. Provavelmente não têm efeito ali.
6. **Expõe as chaves SSH com escrita** ao Sandbox "descartável" (`launch-sandbox.ps1:67-69`).
7. **Configura o arquivo antigo do Docker Desktop** (`settings.json`); a documentação atual cita `settings-store.json` [fonte 3].
8. **Instala como root:** o README manda rodar `sudo ./install-tools.sh`, o que tende a pôr NVM e Git em `/root` [a validar].
9. **Copiar o `W:` para 20 máquinas** também copia chaves, logins e identidade da distro.

Uma busca simples por senhas e tokens no histórico não encontrou nada. Não foi uma auditoria completa.

## 3. Opção 1 e Opção 2

- **Opção 1, direto na máquina:** ferramentas e serviços instalados no sistema do usuário.
- **Opção 2, ambiente isolado:** tudo em uma distro WSL própria com Docker, que pode ser desligada.

O projeto atual já fica no meio: as ferramentas moram no Ubuntu do WSL, mas é o Ubuntu do dia a dia, sem botão de desligar.

| Critério | Opção 1: direto | Opção 2: isolado |
|---|---|---|
| RAM ao desligar, Windows | Cada serviço tem de ser parado; sobra resíduo | Quase tudo volta quando a VM para |
| RAM ao desligar, Linux nativo | Volta ao parar os serviços | Volta ao parar os contêineres (não há VM) |
| RAM ao desligar, macOS | **Melhor:** ferramentas nativas não precisam de VM | Exige VM; volta quando ela para |
| Remoção completa | Difícil | Fácil: remove a distro e seus dados |
| Conflito com o uso pessoal | Maior | Menor |
| Velocidade de arquivos | Nativa | Nativa dentro da distro; lenta em `/mnt/c` |
| GPU | Direta | Funciona no WSL (NVIDIA); no macOS o contêiner não acessa Metal [fonte 9] |
| Integração com IDE e Maestri | Simples | Boa via WSL; mais difícil em contêiner puro |
| Complexidade | Menor no começo, cresce por sistema | Maior no começo, estável depois |

**Recomendação: Opção 2 em versão híbrida.**

| Camada | Onde roda | Por quê |
|---|---|---|
| Bandeja, IDE, Maestri | Hospedeiro | Precisam existir com o ambiente desligado |
| Ollama | Hospedeiro | Evita perder a GPU no macOS e já tem liga e desliga próprio |
| Agentes de IA, Git, Node | Distro dedicada (Linux e macOS: nativo) | Precisam dos arquivos, das credenciais e do Maestri |
| Bancos, filas, APIs | Docker Engine | Descartáveis e com limite por contêiner |
| Ferramentas de um projeto | Dev Container, opcional | Isola versões por projeto |

**Por que não "tudo em Docker":** os agentes em contêiner não economizam RAM, já que estariam na mesma VM. Em troca,
precisariam de credenciais montadas e, para usar Docker, do acesso ao `docker.sock`, que equivale a root na distro.

**Limite da distro dedicada:** ela isola arquivos, não memória. Se outra distro estiver ligada, a VM continua de pé.

### `wslc` como evolução possível

- **A favor:** VM separada das distros, `memorySize` próprio, `idleTimeout` padrão de 30 s e comando para encerrar a
  sessão [fonte 5]; API oficial para apps Windows [fonte 4]; sem Docker Desktop.
- **Contra:** sem Compose, que é a prioridade declarada da Microsoft [fonte 6]; sem `DOCKER_HOST`, segundo fontes
  secundárias [fonte 7], o que quebra Testcontainers; só existe no Windows.
- **Decisão técnica:** isolar o motor de contêineres atrás de uma interface, para trocar depois sem refazer o app.

## 4. Arquitetura proposta

```
 Bandeja (UI)          CLI `back-dev`          Instalador
      └───────────────────┬────────────────────────┘
                   Núcleo (biblioteca)
      perfil · estado · planos · medição · log/auditoria
                          │
        ┌─────────────────┼──────────────────┐
   Driver Windows     Driver Linux       Driver macOS
   WSL + distro       systemd            VM de contêineres
        └─────────────────┼──────────────────┘
          Componentes atuais (PowerShell/Bash): check / apply
```

- **Núcleo único.** Bandeja e CLI chamam a mesma biblioteca; tudo que a bandeja faz existe na CLI, para scripts e agentes.
- **Aproveita o que funciona.** Os componentes `check`/`apply` continuam; ganham saída em JSON para o núcleo consumir.
- **Sem serviço permanente com privilégios.** A bandeja roda como usuário comum e pede elevação só na ação que exige.
- **Sem porta de rede.** Comunicação local por pipe nomeado (Windows) ou socket Unix com permissão do usuário.
- **Perfil evolui com migração.** Entram `runtime`, `services`, `lifecycle` e `telemetry`; perfis antigos seguem válidos.

### Estados e ações

`Desligado → Ligando → Ligado → Pausado → Desligando → Desligado`, mais `Erro`.

| Ação | O que faz | O que devolve |
|---|---|---|
| **Pausar** | Para contêineres e descarrega modelos do Ollama | CPU, VRAM e parte da RAM |
| **Desligar** | Pausar + encerra a distro dedicada + VM, se nada mais a usa | Quase toda a RAM |
| **Ligar** | Sobe distro, Docker e os serviços marcados | — |
| **Limpar disco** | Mostra o que será apagado e pede confirmação | Disco |

**Regras de segurança ao desligar**
1. Listar o que será encerrado: terminais, agentes em execução, contêineres, outras distros.
2. Parar contêineres com prazo (`docker stop`) antes de encerrar a distro. Nunca matar IDE.
3. `wsl --shutdown` derruba **todas** as distros [fonte 1]. Só usar sem pedir confirmação se a nossa for a única ligada.
4. Nenhuma ação de desligar apaga volume, imagem ou distro.

Exemplo real: neste workspace, desligar o WSL encerraria também as sessões dos agentes do Maestri.

### Bandeja

Menu curto, com as mesmas opções nos três sistemas:

```
● Ligado · RAM 2,2 GB · CPU 3%
  Desligar ambiente…
  Pausar
  ─────────
  Serviços ▸  ☑ Docker  ☑ Postgres  ☐ Ollama
  Painel…
  Configurações…
  Sair (o ambiente continua ligado)
```

- **Painel:** RAM, CPU, disco e GPU em 24 h; consumo por contêiner; "recuperado no último desligamento".
- **Automação opcional, desligada por padrão:** pausar após ociosidade; ligar no login.
- **Linux:** o GNOME puro não mostra ícones de bandeja sem extensão, e eventos de clique e dica não funcionam lá no Tauri
  [fonte 10]. Por isso tudo fica no menu, e a janela do painel também abre pelo lançador de aplicativos.

### Telemetria

- **Só local por padrão.** Nenhum envio. Se um dia houver envio, será opcional e com amostra visível antes.
- Histórico em SQLite, com retenção de 7 dias e botão de apagar. Nunca grava nomes de projeto, comandos ou caminhos.
- **Medir não pode ligar o ambiente.** Um `wsl -d <distro> -- comando` ou abrir `\\wsl.localhost` acorda a VM [a validar].
  Desligado, medir só pelo Windows; ligado, usar um coletor já em execução na distro.

| Medida | Windows | Linux | macOS |
|---|---|---|---|
| RAM do ambiente | processo `vmmemWSL` | cgroups | processo da VM |
| Por contêiner | API do Docker | API do Docker | API do Docker |
| GPU | `nvidia-smi` | `nvidia-smi` | sem equivalente simples |

### Instaladores

| Sistema | Pacote | Pontos de atenção |
|---|---|---|
| Windows | `.exe` ou `.msi`, depois `winget` | Ativar WSL exige administrador e reinício: retomar de onde parou |
| Linux | `.deb` primeiro, AppImage depois | Dependência da biblioteca de ícone de bandeja |
| macOS | `.dmg` com assinatura e notarização | Exige conta Apple (US$ 99/ano) e um Mac para testar |

**Assinatura no Windows:** o Azure Artifact Signing (US$ 9,99/mês) só aceita pessoa física nos EUA e no Canadá, e empresas
nesses países, UE e Reino Unido. Fora disso, certificado OV, de US$ 150 a 300/ano. Nenhum dos dois elimina o aviso do
SmartScreen no começo; a reputação vem com o tempo [fonte 11].

**Desinstalar** remove o app e pergunta, à parte, se deve remover a distro e os dados. O padrão é manter.

### Repositório e documentação para pessoas e IA

```
back-dev/
├── AGENTS.md            regras curtas, comandos de teste, mapa do código
├── CLAUDE.md            link para AGENTS.md
├── README.md            o que é, instalar, ligar e desligar
├── app/  core/  cli/    bandeja, núcleo, linha de comando
├── components/          windows/ linux/ macos/
├── schema/              perfil e saída JSON
├── installers/
├── tests/
└── docs/
    ├── guias/           uma tarefa por página
    ├── referencia/      gerada do esquema e da CLI
    ├── arquitetura/     visão geral e limites
    ├── decisoes/        uma decisão por arquivo (ADR)
    └── solucao-de-problemas/   erro → causa → comando
```

- Uma única fonte por assunto; a referência é gerada, para não divergir do código.
- Cada componente declara nome, sistema, privilégio, o que altera e como desfazer.
- CLI com `--json` e códigos de saída estáveis. A CI testa links e exemplos.
- `llms.txt` só faz sentido se a documentação for publicada em site.

## 5. Quanto dá para recuperar

### Medição nesta máquina (27/12/2026, sem contêineres ativos)

| Medida | Valor |
|---|---|
| RAM total / em uso no Windows | 31,5 GB / cerca de 21,7 GB |
| `vmmemWSL` (memória residente / privada) | 2,2 GB / 3,0 GB |
| Dentro do Linux: usada / cache | 1,4 GB / 1,2 GB |
| Teto configurado da VM | 12 GB |
| Ollama ocioso; VRAM em uso | cerca de 0,1 GB; 0 |

É **uma** leitura, não uma média. Desligar agora devolveria por volta de 2 a 3 GB, cerca de 10 a 14% da RAM em uso.
Os outros 19 GB são do Windows e dos aplicativos: nenhum projeto de WSL os recupera.

### Limites por sistema

| Sistema | Ligado e ocioso | Desligado | O que não volta |
|---|---|---|---|
| **WSL2 + Docker Engine** | Parcial: `autoMemoryReclaim` devolve cache, não memória em uso | Quase tudo, se a VM parar | Disco: o VHDX não encolhe sozinho |
| **Docker Desktop, WSL** | O Resource Saver reduz CPU, **não memória**; com integração WSL ativa, nem entra nesse modo [fonte 3] | Só quando a VM do WSL parar | Disco |
| **Docker Desktop, macOS** | Com Docker VMM (Apple Silicon), devolve memória ociosa [fonte 8] | O Resource Saver para a VM [fonte 3] | Disco virtual |
| **OrbStack, macOS** | Declara devolver a memória não usada [fonte 12] | Parar a VM | Pago para uso comercial [fonte 12] |
| **Linux nativo** | Não há VM; o cache é liberado sob demanda | Tudo o que os serviços usavam | Imagens e volumes |
| **Docker Desktop, Linux** | Usa VM [fonte 13]; evitar | Ao sair do app | Disco virtual |

O Docker Desktop é gratuito só para empresas com menos de 250 funcionários **e** receita abaixo de US$ 10 milhões [fonte 14].

### Meta que dá para cumprir

Trocar "100% dos recursos" por critérios medidos:

- **Processos:** zero processos do ambiente, exceto a bandeja; `vmmemWSL` ausente se não houver outra distro.
- **RAM:** memória disponível, 60 s após desligar, a até 5% do valor de antes de ligar, em 10 ciclos.
- **CPU e VRAM:** consumo do ambiente em zero.
- **Bandeja:** até 100 MB de RAM e 1% de CPU em repouso.
- **Disco:** informado à parte, nunca prometido no desligar.

Os números de RAM e da bandeja são propostas; a Fase 0 confirma ou ajusta.

## 6. Riscos

| # | Risco | Impacto | Resposta |
|---|---|---|---|
| R1 | Desligar derruba agentes, terminais ou outra distro | Alto | Listar, confirmar e parar com prazo |
| R2 | Perda de dados em volumes ou distro | Alto | Desligar nunca apaga; limpeza separada; backup verificado antes de migrar |
| R3 | Promessa de "100%" não se cumprir | Alto | Usar os critérios da seção 5 |
| R4 | O ambiente desligar sozinho: serviços do systemd podem não manter a distro viva sem terminal aberto | Alto | Provar na Fase 0; a bandeja mantém uma sessão ou ajusta `instanceIdleTimeout` |
| R5 | A medição acordar a VM ou impedir que ela durma | Médio | Medir pelo hospedeiro; teste dedicado |
| R6 | A parte Windows nunca rodou em Windows 11 real com PowerShell 5.1 (ressalva da DEM-005) | Alto | VM Windows na Fase 0, antes de qualquer interface |
| R7 | Três sistemas multiplicam testes e suporte; não há Mac confirmado | Alto | Um sistema por vez; macOS só com equipamento |
| R8 | VHDX cresce; `--set-sparse` exige `--allow-unsafe`, segundo fontes secundárias | Médio | Não forçar em distro existente; compactar só com backup |
| R9 | Mudança rápida no WSL e no `wslc` | Médio | Interface de motor e versões testadas no perfil |
| R10 | Avisos do SmartScreen e do Gatekeeper afastam usuários | Médio | Definir distribuição (decisão D5) |
| R11 | Duas contas Windows abertas: cada uma tende a ter sua própria VM [a validar] | Médio | Medir por conta; documentar |
| R12 | Projeto atual sem Git: sem histórico nem como reverter | Alto | Primeiro passo da Fase 1 |

## 7. Roadmap

Cada fase só começa com a anterior aprovada. Sem prazos: a Fase 0 é que dá base para estimar.

| Fase | Entrega | Critério de saída |
|---|---|---|
| **0. Provas** | Testes descartáveis em VM Windows 11: ciclo ligar/desligar, R4, R5, R6, `wslc` | 10 ciclos medidos; metas da seção 5 confirmadas ou corrigidas |
| **1. Base única** | Repositório Git, estrutura nova, `AGENTS.md`, ADRs, legado marcado como arquivado | Testes atuais passando na nova estrutura |
| **2. Ciclo na CLI** | `back-dev on`, `off`, `pause`, `status --json` no Windows, com distro dedicada | E2E do ciclo; nenhum dado perdido em falha forçada |
| **3. Bandeja Windows** | Menu, painel e telemetria local | Metas da bandeja; uso real por 2 semanas |
| **4. Instalador Windows** | Instalar, atualizar, desinstalar e retomar após reinício | Máquina limpa até "Ligado" sem terminal |
| **5. Linux nativo** | Driver systemd, `.deb` | Mesmo conjunto de testes no Ubuntu |
| **6. macOS** | Driver de VM, `.dmg` notarizado | Mesmo conjunto em Mac real |

**Menor entrega útil:** fases 0 a 2. Já resolve ligar e desligar, sem custo de interface nem de assinatura.

## 8. Decisões para o usuário

**D1. Como unir os projetos?**
- **Recomendada:** o atual como base em repositório novo; do legado, só as ideias aprovadas; legado arquivado. Evita herdar código que apaga dados.
- Alternativa 1: evoluir dentro do repositório legado, trocando o conteúdo. Mantém o endereço público, mas mistura histórico.
- Alternativa 2: manter os dois separados e acrescentar só o ligar/desligar ao atual. Menor esforço, sem produto único.

**D2. Qual modelo de isolamento?**
- **Recomendada:** híbrido: distro dedicada, serviços em Docker Engine, agentes na distro, Ollama no hospedeiro.
- Alternativa 1: tudo em Docker, inclusive agentes. Mais descartável, sem ganho de RAM e com integração pior.
- Alternativa 2: direto na máquina, com liga e desliga por serviço. Mais simples, porém mais resíduo e difícil de remover.

**D3. Quais sistemas e em que ordem?**
- **Recomendada:** Windows + WSL, depois Linux, depois macOS se houver um Mac para teste.
- Alternativa 1: só Windows + WSL. Entrega antes e reduz a manutenção.
- Alternativa 2: os três ao mesmo tempo. Paridade desde o início, com o maior custo e risco.

**D4. Qual tecnologia para bandeja e CLI?**
- **Recomendada:** Tauri 2, com núcleo e CLI em Rust. Um código para os três sistemas, gera instaladores e usa a webview do sistema. Custo: aprender Rust.
- Alternativa 1: Go com biblioteca de bandeja. Código mais simples; painel e instaladores à parte.
- Alternativa 2: .NET só para Windows. Melhor encaixe com WSL e com a API do `wslc`; os outros sistemas exigiriam outro app.

**D5. Para quem e como distribuir?**
- **Recomendada:** uso próprio e da equipe primeiro, sem assinatura paga; decidir assinatura e licença ao abrir ao público.
- Alternativa 1: público de código aberto desde já. Exige licença, suporte e lidar com avisos de segurança.
- Alternativa 2: produto comercial. Exige assinatura, revisão de licenças de terceiros e envolver o Vetor.

**D6. O que significa "recuperar os recursos"?**
- **Recomendada:** ao desligar, RAM a até 5% do valor inicial, CPU e VRAM em zero; disco tratado à parte.
- Alternativa 1: priorizar economia com o ambiente ligado, com limites menores e pausa automática. Mais cômodo, recupera menos.
- Alternativa 2: incluir o disco no desligar. Recupera mais, porém fica lento e aumenta o risco para os dados.

D1, D2, D3 e D6 bloqueiam a Fase 0 ou a Fase 1. D4 pode esperar a Fase 3 se a CLI começar nos scripts atuais; D5, a Fase 4.

## 9. O que não foi verificado

- Nenhum ciclo de desligar foi executado: encerraria os agentes em uso nesta máquina.
- O `wslc` foi consultado só em versão e ajuda; nenhum contêiner foi criado.
- Nada foi testado em macOS nem em Linux com interface gráfica. As afirmações sobre eles vêm da documentação.
- O disco `W:` e os scripts do legado foram lidos, não executados.

## Fontes

1. Configuração do WSL: https://learn.microsoft.com/windows/wsl/wsl-config
2. VM única compartilhada pelas distros, e 3. Resource Saver: https://docs.docker.com/desktop/use-desktop/resource-saver/
4. Contêineres no WSL: https://github.com/MicrosoftDocs/WSL/blob/main/WSL/wsl-container.md
5. Ajustes do `wslc`: https://github.com/MicrosoftDocs/WSL/blob/main/WSL/wsl-container-settings.md. VM separada: https://www.boxofcables.dev/wslc-a-native-linux-container-runtime-for-windows/ (secundária)
6. GA do `wslc` e Compose como próximo passo: https://blogs.windows.com/windowsdeveloper/2026/09/29/wsl-containers-now-generally-available/
7. Limites do `wslc` (secundária): https://computingforgeeks.com/wsl-containers-wslc/
8. Docker VMM: https://docs.docker.com/desktop/features/vmm/
9. GPU no macOS: https://www.docker.com/blog/docker-model-runner-vllm-metal-macos/
10. Bandeja no Tauri: https://v2.tauri.app/learn/system-tray/, https://docs.rs/crate/tauri/2.0.0/source/src/tray/mod.rs; GNOME: https://tailscale.com/docs/features/client/linux-systray.md
11. Assinatura no Windows: https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options. No macOS: https://developer.apple.com/developer-id
12. OrbStack: https://docs.orbstack.dev/efficiency e https://docs.orbstack.dev/licensing
13. Docker Desktop no Linux: https://docs.docker.com/desktop/setup/install/linux/
14. Licença do Docker Desktop: https://docs.docker.com/subscription-billing/desktop-license/

Legado analisado: https://github.com/fabioferreccio/wsl-dev-workstation, `main` em `a2f8b3c` e `chore/add-features` em `13095eb`.
