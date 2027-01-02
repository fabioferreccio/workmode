# Arquitetura

## Hoje

```
Windows   setup.ps1 ──► components/windows/lib/runner.ps1
                          ├─ machine/  (administrador)
                          └─ user/     (conta atual)
                               └─ linux.ps1 ──► wsl.exe
Linux                                             └─► components/linux/setup.sh ──► steps/
CLI       cli/ ──► core/ (regras) e platform/ ──► no Windows: wsl.exe, PowerShell e Ollama
                                             └──► no Linux: Docker e Ollama
Todos leem o mesmo perfil, validado por schema/profile.schema.json
```

Cada componente passa pelo mesmo laço: **conferir → aplicar → conferir de novo**.

| Estado | Significado |
|---|---|
| `ok` | Nada a fazer |
| `ausente` | Falta instalar ou configurar |
| `divergente` | Existe, mas diferente do perfil; só muda com autorização e backup |

### Contextos do núcleo
O `core/` tem uma pasta por assunto, com os mesmos nomes do [glossário](glossario.md).

| Contexto | Responde por |
|---|---|
| `environment` | Ler o estado, planejar e executar ligar, pausar e desligar; contêiner, modelo ou servidor, um de cada vez |
| `memory` | Medir, mostrar quem ocupa mais, liberar e encerrar um programa |
| `preparation` | Criar o perfil e instalar o que falta |
| `automation` | Pausar ou desligar sozinho |
| `maintenance` | Compactar o disco virtual |
| `projects` | Os repositórios de `~/projetos`, o estado de cada um e o que dá para abrir neles |

`profile`, `ports` e `text` servem a todos. O que o núcleo pede ao sistema está em `core/src/ports.rs`, uma porta por assunto; `Platform` é a soma
delas, para quem usa várias ao mesmo tempo. O porquê: [decisão 0026](../decisoes/0026-contextos-e-portas-no-nucleo.md) e [padrões](padroes.md).

### Garantias que os testes cobram
- Conferir e simular não alteram nenhum arquivo.
- A segunda execução não muda nada.
- Toda alteração passa por poucos pontos conhecidos: `Invoke-Change`, `change` e, em Rust, os de `core/src/ports.rs`.
- Nome e e-mail não aparecem nos logs.
- Bash, PowerShell e Rust aceitam e recusam os mesmos perfis (`tests/perfil-casos.json`).
- Consultar o estado com a distro parada não entra nela, o que ligaria a VM.
- No Linux nativo, só o que é do perfil é parado, e nenhum comando pede administrador.
- Na CLI, a simulação e a execução usam o mesmo plano.

### Identificadores mantidos
Os marcadores do `~/.bashrc` e as pastas de log e backup continuam com o nome `setup-dev-ia`. Trocá-los faria o setup
duplicar o bloco em máquinas já configuradas.

## Para onde vai

```
   Bandeja (Fase 3)     CLI workmode (Fase 2)     Instalador (Fase 4)
          └───────────────────┬──────────────────────────┘
                   Núcleo em Rust: estado, planos, medição
                              │
            ┌─────────────────┼──────────────────┐
     Windows + WSL       Linux nativo          macOS
       (Fase 2)            (Fase 5)       (Fase 6, se houver Mac)
```

| Camada | Onde roda | Decisão |
|---|---|---|
| Bandeja, CLI, IDE, Maestri | Sistema hospedeiro | [0004](../decisoes/0004-tauri-e-rust.md) |
| Ollama | Sistema hospedeiro | [0002](../decisoes/0002-isolamento-hibrido.md) |
| Agentes, Git, Node | Distro WSL dedicada: a `Ubuntu` atual | [0002](../decisoes/0002-isolamento-hibrido.md) e [0008](../decisoes/0008-ubuntu-atual-como-dedicada.md) |
| Bancos, filas, APIs | Docker Engine na distro | [0002](../decisoes/0002-isolamento-hibrido.md) |

Desenho proposto da bandeja: [arquitetura da bandeja](bandeja.md).

As pastas `installers/` e `components/macos/` serão criadas quando tiverem conteúdo.

## Limites que orientam o desenho
- Todas as distros WSL2 da conta dividem uma VM. A RAM só volta quando **todas** param.
- A `Ubuntu` também tem uso pessoal: desligar o trabalho encerra tudo o que estiver aberto nela.
- Contêineres dentro do WSL usam essa mesma VM: "tudo em Docker" não economiza RAM.
- Desligar não encolhe o disco virtual.

Detalhes, medições e fontes: [estudo de viabilidade](estudo-dem-006.md).
