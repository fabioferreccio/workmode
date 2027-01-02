# Regras para agentes

Projeto **Workmode**: prepara e, a partir da Fase 2, liga e desliga um ambiente de desenvolvimento. Escopo `pessoal`.

## Antes de mudar algo
1. Leia a [arquitetura](docs/arquitetura/visao-geral.md) e a [decisão](docs/decisoes/README.md) ligada ao tema.
2. Decisão aceita não se contraria em silêncio: proponha um novo registro.
3. Padrões, com exemplos: [padrões de código](docs/arquitetura/padroes.md). Nomes: [glossário](docs/arquitetura/glossario.md).
4. Convenções de commit e de componentes: [CONTRIBUTING.md](CONTRIBUTING.md).

## Mapa
| Caminho | O que é |
|---|---|
| `setup.ps1` | Entrada no Windows; carrega os componentes |
| `components/windows/machine/` | Exigem administrador |
| `components/windows/user/` | Conta atual do Windows |
| `components/windows/lib/` | Funções comuns, um arquivo por assunto; `runner.ps1` é o laço `check → apply → check` |
| `components/linux/setup.sh` | Entrada no Linux |
| `components/linux/lib/` | Funções comuns, um arquivo por assunto |
| `components/linux/steps/` | Um arquivo por componente |
| `core/` | Regras em Rust, uma pasta por contexto: `environment/` (estado, planos, ciclo de uma ação, sessões e servidor do Ollama), `memory/` (consumo, liberar e encerrar programas), `preparation/` (perfil novo e instalação), `automation/`, `maintenance/` (disco) e `projects/` (repositórios Git em `~/projetos`). `ports.rs` diz o que elas pedem ao sistema; `profile.rs` e `text.rs` servem a todos. Não toca no sistema |
| `platform/` | Acesso ao sistema, usado pela CLI e pela bandeja. `windows.rs` e `linux.rs` trazem as regras de cada sistema; `common.rs`, o que é igual; `system.rs`, o contato direto; `apps.rs`, os aplicativos do Windows, e `disk.rs`, o disco virtual, são os únicos com `unsafe` (decisões 0020 a 0022) |
| `cli/` | Comando `workmode`: argumentos, pergunta no terminal e JSON. `prepare.rs` traz o `init` e o `setup`; `amostras/`, as respostas que não podem mudar sem querer |
| `app/` | Bandeja do Windows e do Linux. `desk.rs` decide o que mostrar e é testado sem o Tauri; `wizard.rs`, `details.rs`, `preferences.rs` e `projects.rs`, as telas de cada janela; `screens.rs`, os tipos de tudo o que uma página recebe; `profiles.rs`, a lista de perfis; `operation.rs`, a ação pedida em qualquer um deles; `shell.rs` liga tudo ao Tauri; `janela/` são as páginas, em módulos que só desenham: `inicio.js` é a entrada, e `componentes.js`, as peças; `instalador/`, o que vai no instalador do Windows e o atalho do `.deb` |
| `schema/profile.schema.json` | Formato do perfil, lido por Bash, PowerShell e Rust |
| `config/*.example.json` | Perfis de exemplo; os reais ficam fora do Git |
| `tests/` | Testes rápidos e E2E |
| `tests/tela/` | As páginas das janelas em um WebKit de verdade: `roteiro.js` é o que a pessoa faz, e `cenas.json`, o que cada tela recebe, gerado por `app/src/screens_tests.rs` |
| `tests/fase-0/` | VM temporária e provas da Fase 0. Só o usuário executa; os testes rápidos simulam |
| `docs/design/` | Identidade visual aprovada: cores, componentes, ícones e as janelas |
| `packaging/` | Etapas do lançamento que rodam fora do GitHub: notas, licenças, zip, instalador, `.deb`, somas e rascunho |
| `.github/workflows/` | Conferências do PR e lançamento. Ações e imagens presas ao commit ou ao digest |
| `VERSION`, `CHANGELOG.md` | Versão atual e histórico de mudanças |

## Comandos
```bash
tests/run.sh            # obrigatório antes de todo commit
tests/container/run.sh  # obrigatório ao mudar components/linux
```

## Fluxo Git
1. **Nunca trabalhe direto na `main`.** Crie uma branch curta a partir dela: `tipo/resumo-curto`.
2. Classifique a mudança pela matriz abaixo e faça commits `tipo: resumo no infinitivo`.
3. Se o usuário percebe a mudança, anote em `[Unreleased]` no `CHANGELOG.md`, no mesmo commit.
4. Rode os testes. Só integre com 0 falhas.
5. `VERSION` só muda em um lançamento. Passo a passo: [versionamento](docs/guias/versionamento.md).
6. Push, publicação e alteração no GitHub só com autorização explícita.

## Matriz de versão
Se mudar aqui, mude igual no `CONTRIBUTING.md`; um teste compara os dois.

<!-- matriz:inicio -->
**1. Classifique cada mudança. Pare na primeira resposta "sim".**

| # | Pergunta | Tipo |
|---|---|---|
| 1 | Só muda documentação? | `docs` |
| 2 | Só muda testes? | `test` |
| 3 | Só muda empacotamento ou dependência de build? | `build` |
| 4 | Só muda a integração contínua? | `ci` |
| 5 | Corrige um comportamento diferente do documentado ou pretendido? | `fix` |
| 6 | O usuário passa a poder fazer algo novo ou vê um comportamento novo? | `feat` |
| 7 | O resultado é o mesmo, só que mais rápido ou com menos recurso? | `perf` |
| 8 | O código muda e o comportamento não? | `refactor` |
| 9 | Nenhuma das anteriores | `chore` |

**2. Verifique se quebra compatibilidade, seja qual for o tipo.** Quebra se quem usa a versão anterior precisa mudar algo
para continuar funcionando. Conta como interface pública:
- parâmetros, nomes de componentes e códigos de saída de `setup.ps1` e `setup.sh`, e da CLI quando existir;
- formato do perfil: remover ou renomear campo, tornar campo obrigatório ou recusar valor antes aceito;
- saída `--json`, quando existir;
- marcadores do `~/.bashrc` e pastas de log e backup.

Se quebra: `!` depois do tipo **e** rodapé `BREAKING CHANGE: o que quebra e como adaptar`.

**3. Calcule a próxima versão** pela maior linha que aparecer nos commits desde a última tag:

| Maior mudança | Versão atual `0.x` | Versão atual `1.0.0` ou maior |
|---|---|---|
| `BREAKING CHANGE` | MINOR: `0.4.2` → `0.5.0` | MAJOR: `1.4.2` → `2.0.0` |
| `feat` | MINOR: `0.4.2` → `0.5.0` | MINOR: `1.4.2` → `1.5.0` |
| `fix` ou `perf` | PATCH: `0.4.2` → `0.4.3` | PATCH: `1.4.2` → `1.4.3` |
| Só os demais tipos | Não lança versão | Não lança versão |

- Um único incremento por lançamento, mesmo com vários commits. Ao subir um número, zere os da direita.
- Passar de `0.x` para `1.0.0` nunca é automático: é decisão do responsável pelo projeto.
- Na dúvida entre dois tipos, separe em dois commits. Se não der, use o de maior incremento.
<!-- matriz:fim -->

## Nome
`Workmode` no texto; `workmode` em comando, pasta e pacote. Detalhes na [decisão 0007](docs/decisoes/0007-nome-workmode.md).

## Nunca
- Fazer commit na `main`, reescrever histórico já integrado ou mover uma tag existente.
- Pôr coautoria, assinatura, crédito ou menção a ferramentas de IA em commit, tag, título ou descrição de PR.
- Rodar `setup.ps1 -Apply` ou `setup.sh --apply` na máquina real para testar. Use os contêineres.
- Rodar `wsl --shutdown`, `--terminate` ou `--unregister` sem pedido explícito: encerra terminais e agentes em uso,
  inclusive quem executou o comando.
- Alterar o sistema fora de `Invoke-Change` (PowerShell), `change` (Bash) ou, em Rust, de `Environment::execute`, `MemoryReclaimer::reclaim`, `Programs::end`, `VirtualDisk::compact` e `Host` (preparação do computador).
- Remover contêiner, volume ou imagem que o projeto não criou, ou usar `docker system prune`.
- Gravar nome, e-mail, senha ou token em log, teste ou commit.
- Renomear os identificadores `setup-dev-ia` (marcadores do `~/.bashrc`, pastas de log e backup): máquinas já
  configuradas dependem deles.

## Ao terminar
Informe o que mudou, o resultado dos testes e o que não foi verificado.
