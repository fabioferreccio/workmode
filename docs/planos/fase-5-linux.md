# Fase 5: Linux nativo

**Objetivo:** ligar, pausar e desligar o ambiente em um Ubuntu instalado direto na máquina, com pacote `.deb`.
**Situação:** só o pacote com a CLI existe, como ensaio. Ele instala e remove, mas a CLI **ainda recusa rodar no Linux**, então não vai
para o Release.
**Depende de:** [Fase 4](fase-4-lancamentos-e-instalador-windows.md) concluída. A ordem dos sistemas é a da
[decisão 0003](../decisoes/0003-ordem-dos-sistemas.md).

## O que muda em relação ao Windows
Não há VM nem distro: a memória volta quando os serviços param. O pacote é a parte fácil; antes dele, o núcleo precisa saber o que é
"ligar" e "desligar" sem WSL.

| Ação | No Windows | No Linux |
|---|---|---|
| `on` | Liga e segura a distro, espera o Docker, sobe os serviços | Espera o Docker, sobe os serviços |
| `pause` | Para contêineres, descarrega modelos | Igual |
| `off` | O mesmo e encerra a distro | O mesmo que `pause`: não encerra terminal, editor nem agente |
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
Uma branch por tarefa, em ordem, com testes e documentação. O pacote da CLI, das tarefas 5 e 6, foi adiantado como ensaio.

◐ em parte: falta a bandeja no `.deb` (tarefa 4) e a entrada no Release, que espera as tarefas 1 a 4.

| # | Tipo | Entrega | Pronto quando |
|---|---|---|---|
| 1 | `docs` | Decisão sobre o perfil no Linux: hoje `wsl` é obrigatório no esquema, sem sentido fora do Windows | Decisão aceita; perfis atuais continuam válidos nos três validadores |
| 2 | `refactor` | `core/` planeja sem distro. O que é só do WSL sai do caminho comum | Testes do Windows passam sem mudar o esperado; planos do Linux têm teste, inclusive as recusas |
| 3 | `feat` | Linux em `platform/`: Docker, Ollama e memória | `status`, `on`, `pause` e `off` passam em contêiner com Docker falso e, no Actions, com Docker real; dentro do WSL, recusa e explica |
| 4 | `feat` | Bandeja no Linux, com **tudo no menu** | Menu completo no GNOME do Ubuntu; sem suporte a ícone, abrir pelo lançador explica e mostra o estado |
| 5 ◐ | `build` | `.deb` com CLI, bandeja, atalho e licenças, gerado no Actions na LTS mais antiga suportada | Instala com `apt` nas duas LTS, em contêiner limpo, sem script que altere o sistema |
| 6 ◐ | `ci` | `.deb` no ensaio, no `SHA256SUMS`, no atestado e no Release | Mesmas conferências do Windows, inclusive a de privacidade |
| 7 | `docs` | Guia de instalar, atualizar e remover; provas registradas | Todas as provas abaixo com resultado |

**Sai da Fase 5 quando** o mesmo conjunto de testes de ciclo passar no Windows e no Ubuntu, e as provas abaixo estiverem registradas.

## Pacote
- **Instala** em `/usr`, por conta do `apt`. Não cria serviço, usuário, repositório nem regra de `sudo`.
- **Não instala nem configura** Docker, Ollama ou agentes. Sem Docker, a CLI diz o que falta e aponta o guia.
- **Não põe ninguém no grupo `docker`:** equivale a dar acesso de administrador. Quem decide é a pessoa.
- **Remover** não toca em contêiner, volume, imagem, modelo ou perfil. Nem o `purge` mexe na pasta da pessoa.
- **O campo `Maintainer` é obrigatório e público:** nome do projeto e endereço `noreply`.
- **Dependências:** a bandeja do Tauri pede WebKitGTK e a biblioteca de ícone. Um pacote só com a CLI fica para quando alguém
  precisar.

Conferido em 28/12/2026, em contêineres do Ubuntu 24.04 e 26.04: instala, abre, recusa rodar fora do Windows com explicação, reinstala
e remove sem sobra, sem criar conta nem grupo; o `lintian` passa. O workflow que repete isso no GitHub ainda não rodou.

## Testes

| Camada | O que cobre | Onde roda |
|---|---|---|
| `core/` e `platform/` | Planos sem distro, recusa no WSL, falhas em cada ponto | Contêiner, em todo commit |
| Ciclo com Docker real | Subir, pausar, religar, contêiner que não para, dados do Postgres | Actions, em máquina descartável |
| Pacote | `lintian`, instalar, atualizar, remover e `purge` nas duas LTS; o que deve ficar | Contêiner, no Actions |
| Ícone e menu | Roteiro abaixo | VM Ubuntu com GNOME |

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
| Ícone não aparecer no GNOME | Tudo funciona sem ele, pela CLI e pelo lançador; [decisão 0004](../decisoes/0004-tauri-e-rust.md) |
| Pacote não abrir em Ubuntu mais antigo, por causa da `glibc` | Gerar na LTS mais antiga suportada; testar nas duas |
| Parar contêiner de outro uso da mesma máquina | Mesma regra do Windows: listar antes. A tarefa 1 decide se, no Linux, o padrão é parar só os serviços do perfil |
| Sem repositório apt, a pessoa fica em versão velha | Aceito nesta fase; o guia mostra como conferir a versão |

## Decisões pendentes
Precisam de resposta do responsável para começar a tarefa 1:
1. Formato do perfil sem `wsl`. **Recomendado:** tornar `wsl` opcional e exigi-lo só no Windows, sem quebrar perfis atuais.
2. O que o `pause` e o `off` param no Linux. **Recomendado:** só os serviços do perfil, porque ali o Docker pode ter outros usos.

Fontes: [pacote Debian](https://v2.tauri.app/distribute/debian/) e [bandeja](https://v2.tauri.app/learn/system-tray/) no Tauri.
