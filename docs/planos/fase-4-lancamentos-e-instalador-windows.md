# Fase 4: lançamentos e instalador do Windows

**Objetivo:** publicar versões conferíveis no GitHub e instalar o Workmode no Windows sem compilar nada.
**Situação:** em implementação. O ensaio da `0.2.0` passou no GitHub em 01/01/2027: gerou todos os arquivos e instalou, reinstalou por cima e
removeu o programa em um Windows descartável. Faltam as provas em um Windows em uso. O instalador do Linux está na [Fase 5](fase-5-linux.md).

| Parte | Depende de |
|---|---|
| **A. Lançamentos** (tarefas 1 a 4) | [Decisão 0013](../decisoes/0013-lancar-pelo-github-releases.md), já aceita. Para lançar a CLI: tarefas 4 a 8 da [Fase 2](fase-2-ciclo-na-cli.md) provadas no Windows real e integradas |
| **B. Instalador** (tarefas 5 a 8) | Parte A e Fase 3, a bandeja, concluída |

A parte A não espera a bandeja: dá para lançar só a CLI, em um `.zip`.

## Escopo

| Entra | Fica fora |
|---|---|
| Conferência automática em todo PR | Publicar sem uma pessoa conferir |
| Tag SemVer e GitHub Release com notas, SHA-256 e atestado | Versões `alpha`, `beta` e `rc`: o teste é feito no rascunho |
| `.zip` da CLI e instalador `.exe` para Windows 11 de 64 bits | `.msi`, `winget`, Microsoft Store e ARM |
| Atualizar instalando por cima; desinstalar | Atualização automática |
| Preparar o computador pelo setup atual, com retomada após reinício | Reescrever o setup; instalar ou apagar distro pelo desinstalador |
| Avisos de licença dos componentes incluídos | Assinatura paga |

## Como uma versão sai

```
branch chore/lancar-X.Y.Z ──► ensaio no Actions ──► PR ──► main ──► tag vX.Y.Z
                                                                      │
     pessoa instala, confere e publica ◄── rascunho do Release ◄── Actions gera
```

1. O número vem da matriz do [CONTRIBUTING](../../CONTRIBUTING.md) e o passo a passo é o do
   [versionamento](../guias/versionamento.md). Este plano acrescenta o que acontece **depois** da tag.
2. **Ensaio antes da tag:** a mesma rotina roda na branch de lançamento, sem publicar. Tag criada não se move; descobrir ali que
   a geração falha custaria um número de versão.
3. A tag dispara a rotina, que para se `VERSION`, `CHANGELOG.md` e tag não disserem o mesmo número.
4. O Release nasce como rascunho. As notas são a seção da versão no `CHANGELOG.md`, sem texto automático com nomes de pessoas.
5. Uma pessoa baixa, confere o SHA-256 e o atestado, instala, usa e publica.

| Arquivo do Release | A partir de |
|---|---|
| `workmode-X.Y.Z-windows-x64.zip`: CLI, exemplo de perfil, licenças | Parte A |
| `workmode-X.Y.Z-windows-x64-setup.exe`: bandeja, CLI e setup | Parte B |
| `workmode_X.Y.Z_amd64.deb`: bandeja, CLI e atalho para o Ubuntu | [Fase 5](fase-5-linux.md) |
| `SHA256SUMS` | Sempre |

## Tarefas
Uma branch por tarefa, em ordem, com testes e documentação.

✔ concluída · ◐ escrita e testada fora do GitHub, sem a prova real.

### A. Lançamentos

| # | Tipo | Entrega | Pronto quando |
|---|---|---|---|
| 1 ◐ | `ci` | Conferência em todo PR: `tests/run.sh`, testes Rust em um Windows do GitHub e **conferência de privacidade** | Um PR de teste com cada problema plantado é barrado; as conferências passam a ser obrigatórias na `main` |
| 2 ◐ | `ci` | Rotina que gera o `.zip` e o `SHA256SUMS`, em modo ensaio. O atestado só nasce da tag, porque pede permissão de escrita | O `.zip` do ensaio abre em outro Windows e `workmode --version` mostra o `VERSION`; nenhum caminho pessoal dentro do executável; a conferência de privacidade, inclusive a de metadados, passa sobre todo o histórico da branch ensaiada |
| 3 ◐ | `ci` | Tag cria o Release em rascunho, com as notas do CHANGELOG; Releases imutáveis ligados | Tag com número diferente do `VERSION` não gera nada; repetir a rotina não duplica nem troca arquivo publicado; a conferência de privacidade roda de novo sobre a tag, já com os commits que o GitHub criou no merge, e um metadado fora do `noreply` impede o rascunho |
| 4 ◐ | `docs` | Guia de lançamento e guia de "baixar e conferir"; primeira versão lançada | Alguém que não escreveu o guia lança e outra pessoa confere o arquivo só com os guias |

### B. Instalador do Windows

| # | Tipo | Entrega | Pronto quando |
|---|---|---|---|
| 5 ◐ | `build` | Instalador NSIS do Tauri, **para a conta atual, sem administrador**: bandeja, CLI, componentes do setup, menu Iniciar e avisos de licença | Conta comum instala em Windows 11 limpo; bandeja abre; `workmode` funciona em um terminal novo |
| 6 ◐ | `feat` | Atualizar e desinstalar | Atualizar mantém perfil e preferências e não derruba o ambiente ligado; durante uma operação, o instalador espera ou desiste; versão mais antiga por cima é recusada; desinstalar não toca em distro, volumes, modelos nem perfil |
| 7 ◐ | `feat` | "Preparar este computador…" na bandeja e `workmode setup` na CLI: mostra a simulação do setup, pede confirmação, aplica e retoma após o reinício | Windows limpo chega a "Ligado" sem digitar comando; cancelar em qualquer ponto não deixa retomada agendada |
| 8 | `docs` | Guia de instalação novo, provas registradas e primeira versão com instalador | Todas as provas abaixo com resultado |

A tarefa 7 foi antecipada pela [decisão 0018](../decisoes/0018-janela-so-para-preparar.md): está escrita e testada com simulações. Faltam as
provas L3 e L4, em um Windows limpo, com a permissão de administrador, o reinício e o WSL de verdade.

**Sai da Fase 4 quando** uma máquina limpa vai do download ao "Ligado" sem compilar nem digitar comandos, e uma atualização real
entre duas versões publicadas funciona.

## Desenho do instalador
- **Sem administrador para instalar.** Só o "Preparar este computador…" pede elevação, na hora e pelo `setup.ps1`, como hoje.
- **CLI no `PATH` da conta:** quem altera é um script do PowerShell, porque o NSIS corta textos longos.
- **Não derruba uma operação:** antes de copiar ou apagar, confere a trava que a CLI e a bandeja usam, e espera ou desiste.
- **Compilado com MSVC no Actions**, o alvo recomendado pelo Tauri. Assim não precisa do `WebView2Loader.dll` à parte.
- **Primeiro uso sem perfil:** "Preparar este computador…" oferece usar um perfil existente ou criar um por perguntas, com o usuário do
  Windows já preenchido. Só segue depois de o perfil ser validado.
- **Retomada após reinício:** uma entrada `RunOnce` da conta, que o Windows apaga ao usar. O setup já confere tudo de novo, então
  retomar é rodar outra vez, com nova confirmação.
- **O que fica ao desinstalar:** distro, volumes, modelos, `.wslconfig` e perfil. O guia mostra como remover cada um. Se o
  ambiente estiver ligado, o desinstalador avisa que ele continuará ligado.
- **O que sai:** programa, atalhos, entrada no `PATH` da conta, e "abrir com o Windows". O caminho do perfil salvo só sai se a pessoa marcar a opção
  de apagar os dados do aplicativo.
- **Limite conhecido:** ao atualizar, a opção "desinstalar antes de instalar" desmarca o "abrir com o Windows".

## Segurança e privacidade

| Ponto | Regra |
|---|---|
| Permissões do Actions | Só leitura por padrão. Escrita apenas na etapa que cria o rascunho e o atestado, e só a partir de tag |
| PR de fora | Evento `pull_request`, sem segredo e sem escrita. Nunca `pull_request_target` com código do PR |
| Ações de terceiros | Só as necessárias, presas ao commit, não à tag |
| Segredos | Nenhum: atestado e Release usam a credencial temporária do próprio Actions |
| Conteúdo | gitleaks sem achados em todo o histórico do que será publicado |
| Metadados | Autor, committer e tag só com endereço `noreply`, conferido **também depois do merge**, porque o GitHub cria commits com o e-mail configurado na conta |
| Mensagens e PR | Sem coautoria nem crédito de ferramenta |
| Relatório da conferência | Diz arquivo e regra, nunca o valor achado |
| Executável | Sem pasta de usuário nos textos embutidos; campos de empresa e autor só com o nome do projeto |
| Dependências | Versões presas no `Cargo.lock`; conferência de falhas conhecidas e de licenças |

O atestado diz que o arquivo saiu deste repositório e deste commit. Não diz que o código é seguro.

## Testes

| Camada | O que cobre | Onde roda |
|---|---|---|
| Rotinas de apoio | Notas a partir do CHANGELOG, comparação de versão, conferência de privacidade com casos plantados | Contêiner, em `tests/run.sh` |
| Rust no Windows | Testes atuais e abrir o `workmode.exe` com `--version` e `--help` | Windows do GitHub, em todo PR |
| Pacote | Conteúdo do `.zip` e do instalador, SHA-256, atestado, textos embutidos | Actions, no ensaio e na tag |
| Instalar, atualizar e remover em silêncio | Arquivos, `PATH`, registro e o que deve ficar | Windows do GitHub, no ensaio |
| Ciclo completo | Roteiro abaixo | VM Windows 11 |

Fora do GitHub, em 28/12/2026, o instalador foi gerado, instalado e removido em um Windows emulado (Wine): os arquivos, o registro da
conta e a CLI ficaram certos. `PATH`, espera e MSVC ainda não rodaram.

O Windows do GitHub não substitui a VM: ele não prova WSL, reinício, SmartScreen nem uso real.

### Provas na VM

| # | Prova | Passa se |
|---|---|---|
| L1 | Baixar pelo navegador e seguir o guia | SmartScreen aparece como o guia descreve; SHA-256 e atestado conferem |
| L2 | Instalar em conta comum e em conta principal, com pasta de usuário com espaço e acento | Funciona nas duas, e uma não altera a outra |
| L3 | Windows limpo, "Preparar este computador…", com reinício no meio | Retoma e chega a "Ligado" |
| L4 | Negar a elevação; cancelar no meio; ficar sem rede | Explica, não deixa retomada agendada e repetir funciona |
| L5 | Atualizar com o ambiente ligado e contêineres gravando | Serviços continuam de pé e o perfil é mantido |
| L6 | Atualizar durante um `off` | Nada é interrompido no meio |
| L7 | Desinstalar com o ambiente ligado | Distro, volumes, modelos e perfil intactos; nada sobra no `PATH` nem na inicialização |

## Riscos

| Risco | Resposta |
|---|---|
| Aviso do SmartScreen afastar pessoas ou ensinar a ignorar avisos | Guia mostra como conferir **antes** de abrir; rever a assinatura conforme a 0013 |
| Publicar dado pessoal: o que sai em Release público não volta | Conferência obrigatória no PR, no ensaio e no rascunho; publicação sempre manual |
| Tag criada e geração quebrada | Ensaio antes da tag; se ainda assim falhar, próximo PATCH |
| Ação de terceiro ou dependência comprometida | Presas ao commit, poucas, permissão mínima, sem segredo |
| Desinstalar ou atualizar causar perda de dados | O instalador nunca chama `wsl --unregister` nem `--shutdown`; provas L5 a L7 |
| Antivírus acusar o instalador sem assinatura | Testar no Defender na VM; registrar no guia; enviar para análise se ocorrer |
| Setup falhar em um Windows comum, como na Fase 0 | O assistente para, explica e não deixa retomada; só deixa de ser pré-lançamento com a [Fase 0](fase-0-checklist.md) e as provas L3 e L4 |
| Regra da `main` travar o lançamento por falha do GitHub | Quem administra pode integrar com justificativa no PR; a tag continua exigindo o ensaio |

## Decisões
- **Aceita:** GitHub Releases em rascunho, com atestado e sem assinatura paga ([0013](../decisoes/0013-lancar-pelo-github-releases.md)).
- **Aceita:** a `v0.1.0`, cuja tag já é pública, tem Release só com as notas e o código-fonte. Ela só tem o setup, testado com
  simulações, e não traz executável nem instalador. A primeira versão com arquivos será a da CLI provada.

Fontes: [instalador do Windows](https://v2.tauri.app/distribute/windows-installer/) no Tauri;
[Releases](https://docs.github.com/repositories/releasing-projects-on-github/about-releases),
[Releases imutáveis](https://docs.github.com/code-security/concepts/supply-chain-security/immutable-releases) e
[atestados](https://docs.github.com/actions/concepts/security/artifact-attestations) no GitHub.
