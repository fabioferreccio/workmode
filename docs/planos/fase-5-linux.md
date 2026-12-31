# Fase 5: Linux nativo

**Objetivo:** ligar, pausar e desligar o ambiente em um Ubuntu instalado direto na máquina, com pacote `.deb`.
**Situação:** a CLI, a bandeja e o pacote `.deb` estão escritos e testados em contêiner. **Nada foi provado em uma máquina real nem em um
GNOME real**, o workflow de Lançamento ainda não rodou com o `.deb` e nada foi publicado.
**Depende de:** [Fase 4](fase-4-lancamentos-e-instalador-windows.md) concluída, para lançar. As tarefas foram adiantadas; faltam as provas reais e o Lançamento. A ordem dos sistemas é a da
[decisão 0003](../decisoes/0003-ordem-dos-sistemas.md).

## O que muda em relação ao Windows
Não há VM nem distro: a memória volta quando os serviços param. O pacote é a parte fácil; antes dele, o núcleo precisa saber o que é
"ligar" e "desligar" sem WSL.

| Ação | No Windows | No Linux |
|---|---|---|
| `on` | Liga e segura a distro, espera o Docker, sobe os serviços | Espera o Docker, sobe os contêineres e liga os serviços da conta |
| `pause` | Para contêineres, descarrega modelos | Para **só os contêineres do perfil**, descarrega modelos |
| `off` | O mesmo e encerra a distro | O mesmo que `pause` e para os serviços da conta que estão no perfil. Não encerra terminal, editor, agente nem o computador |
| Memória | VM e disponível no Windows | Disponível no sistema e soma dos contêineres |

O `off` **não para o serviço do Docker**, porque exigiria senha de administrador e afetaria outros usos da máquina.

## Escopo

| Entra | Fica fora |
|---|---|
| Ubuntu LTS de 64 bits, com GNOME: a LTS mais recente e a anterior | Outras distros, `.rpm`, Flatpak, Snap, AppImage e ARM |
| CLI e bandeja em um `.deb` nos Releases | Repositório apt e atualização automática |
| Docker Engine com systemd | Docker Desktop, Podman e rootless |
| Uso do ambiente que já existe | Rodar o `.deb` dentro do WSL: lá, quem controla é o Windows |

## Tarefas
Uma branch por tarefa, em ordem, com testes e documentação.

✔ concluída · ◐ em parte. Na 4, falta a prova no GNOME. Na 6, rodar o Lançamento, que só roda em
uma branch `chore/lancar-X.Y.Z` ou em uma tag. Na 7, o guia existe e faltam as provas.

| # | Tipo | Entrega | Pronto quando |
|---|---|---|---|
| 1 ✔ | `feat` | Decisões [0015](../decisoes/0015-perfil-e-desligar-no-linux.md) e [0016](../decisoes/0016-servicos-da-conta-no-linux.md) sobre o perfil e o desligar no Linux: `wsl` opcional e serviços da conta | Decisão aceita; perfis atuais continuam válidos nos três validadores |
| 2 ✔ | `refactor` | `core/` planeja sem distro. O que é só do WSL sai do caminho comum | Testes do Windows passam sem mudar o esperado; planos do Linux têm teste, inclusive as recusas |
| 3 ✔ | `feat` | Linux em `platform/`: Docker, Ollama e memória | `status`, `on`, `pause` e `off` passam em contêiner com Docker falso e, no Actions, com Docker real; dentro do WSL, recusa e explica |
| 4 ◐ | `feat` | Bandeja no Linux, com **tudo no menu** | Menu completo no GNOME do Ubuntu; sem suporte a ícone, abrir pelo lançador explica e mostra o estado |
| 5 ✔ | `build` | `.deb` com CLI, bandeja, atalho e licenças, gerado no Actions na LTS mais antiga suportada | Instala com `apt` nas duas LTS, em contêiner limpo, sem script que altere o sistema |
| 6 ◐ | `ci` | `.deb` no ensaio, no `SHA256SUMS`, no atestado e no Release | Mesmas conferências do Windows, inclusive a de privacidade |
| 7 ◐ | `docs` | Guia de instalar, atualizar e remover; provas registradas | Todas as provas abaixo com resultado |

**Sai da Fase 5 quando** o mesmo conjunto de testes de ciclo passar no Windows e no Ubuntu, e as provas abaixo estiverem registradas.

## Pacote
- **Instala** em `/usr`, por conta do `apt`, e não traz nenhum script de instalação. Não cria serviço, usuário, repositório nem regra de `sudo`.
- **Não instala nem configura** Docker, Ollama ou agentes. Sem Docker, a CLI diz o que falta e aponta o guia.
- **Não põe ninguém no grupo `docker`:** equivale a dar acesso de administrador. Quem decide é a pessoa.
- **Remover** não toca em contêiner, volume, imagem, modelo ou perfil. Nem o `purge` mexe na pasta da pessoa.
- **O campo `Maintainer` é obrigatório e público:** nome do projeto e endereço `noreply`.
- **Dependências:** a bandeja do Tauri pede WebKitGTK e a biblioteca de ícone. Um pacote só com a CLI fica para quando alguém
  precisar.

Conferido em 31/12/2026, em contêineres limpos do Ubuntu 24.04 e 26.04, dentro do WSL: instala só com as dependências declaradas,
atualiza, reinstala, e o `remove` e o `purge` não deixam sobra nem mexem na pasta da pessoa. Não cria conta nem grupo. A CLI e a bandeja
abrem e recusam rodar ali com explicação. O `lintian` passa. Repetir: `packaging/deb.sh` no Ubuntu 24.04 e `packaging/testar-deb.sh`.
O mesmo passou no GitHub Actions, fora do WSL: ali a CLI abre e mostra o estado.

## Testes

| Camada | O que cobre | Onde roda |
|---|---|---|
| `core/` e `platform/` | Planos sem distro, recusa no WSL, falhas em cada ponto | Contêiner, em todo commit |
| Ciclo com Docker real | Subir, pausar, religar, contêiner que não para, dados do Postgres | Actions, em máquina descartável |
| Pacote | `lintian`, instalar, atualizar, remover e `purge` nas duas LTS; o que deve ficar | Contêiner, no Actions: em todo lançamento e no PR que muda o pacote |
| Ícone e menu | Roteiro abaixo | VM Ubuntu com GNOME |

O ciclo com Docker real também passou em 31/12/2026, em contêiner: 3 rodadas de ligar e parar com o Postgres gravando, sem perder dado
nem matar o banco, com um contêiner de outro uso intacto. Os serviços da conta também passaram em contêiner, com um `systemd` de verdade. Repetir: `cargo test -p workmode-platform -- --ignored`, em máquina
descartável.

### Provas na VM

| # | Prova | Passa se |
|---|---|---|
| U1 | Baixar, conferir e instalar pelo guia nas duas LTS | Funciona sem passo fora do guia |
| U2 | 10 ciclos de `on` e `off` com Postgres gravando | Dados íntegros; memória disponível conforme a [decisão 0006](../decisoes/0006-meta-de-recuperacao.md) |
| U3 | `off` com terminal, editor e agente abertos | Todos continuam abertos |
| U4 | GNOME sem a extensão de ícones | A bandeja explica e a CLI continua completa |
| U5 | Atualizar e remover com serviços de pé | Serviços e dados intactos |
| U6 | Instalar o `.deb` dentro do WSL | Recusa ao usar, dizendo para usar o Windows |

Na U2, a medida é feita 60 s depois de os serviços pararem: não há VM para esperar. VRAM em zero só pode ser provada em máquina
física com GPU, com autorização.

## Riscos

| Risco | Resposta |
|---|---|
| Regras do Linux contaminarem o `off` do Windows | Tarefa 2 separada e só com testes do Windows inalterados |
| "Desligar" prometer mais do que entrega | Texto próprio: diz quantos serviços parou e que o resto continua aberto |
| Ícone não aparecer no GNOME | Abrir pelo lançador explica como ativar a extensão e mostra o estado; para operar, a CLI faz tudo ([decisão 0004](../decisoes/0004-tauri-e-rust.md)) |
| Pacote não abrir em Ubuntu mais antigo, por causa da `glibc` | Gerar na LTS mais antiga suportada; testar nas duas |
| Parar contêiner de outro uso da mesma máquina | Só os serviços do perfil são parados ([0015](../decisoes/0015-perfil-e-desligar-no-linux.md)); os demais são contados no aviso |
| Sem repositório apt, a pessoa fica em versão velha | Aceito nesta fase; o guia mostra como conferir a versão |

## Decisões
- **Aceita:** `wsl` opcional no perfil e obrigatória no Windows; `pause` e `off` alcançam só o que é do perfil
  ([0015](../decisoes/0015-perfil-e-desligar-no-linux.md)).
- **Aceita:** serviços opcionais em `lifecycle.userServices`, só os `systemd` da própria conta
  ([0016](../decisoes/0016-servicos-da-conta-no-linux.md)).

Fontes: [pacote Debian](https://v2.tauri.app/distribute/debian/) e [bandeja](https://v2.tauri.app/learn/system-tray/) no Tauri.
