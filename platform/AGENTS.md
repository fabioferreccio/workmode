# `platform/`: o sistema

Cumpre as portas do `core/` no Windows e no Linux. Lê e executa; não decide. Vale também o [AGENTS.md da raiz](../AGENTS.md).

| Caminho | O que tem |
|---|---|
| `src/windows.rs`, `src/linux.rs` | As portas em cada sistema |
| `src/common.rs` | O que é igual nos dois: comandos, prazos (como os 120 s do Docker) e a leitura dos projetos |
| `src/system.rs` | Chamar programas, com prazo, e o que mais toca o sistema direto. É o que os testes trocam por um falso |
| `src/apps.rs`, `src/disk.rs` | Programas do Windows e disco virtual. Os únicos com `unsafe` ([0020](../docs/decisoes/0020-liberar-memoria-sem-fechar-nada.md) a [0022](../docs/decisoes/0022-compactar-o-disco-do-wsl.md)) |
| `src/releases.rs` | A consulta de versões, pelo `curl`. O único acesso à internet |
| `src/setup.rs`, `src/settings.rs` | A preparação e as preferências da bandeja |

- Todo comando tem prazo. Sem resposta, é erro, nunca "vazio".
- Valor que vem do perfil ou do sistema vai como argumento, nunca montado dentro de um texto de shell.
- Consultar não liga a distro. Confira se ela está ligada antes de entrar.
- Mudou um sistema? Veja se o outro precisa do mesmo, e rode o `clippy` dos dois: o `../tests/run.sh` faz isso.
- O que não dá para provar aqui fica escrito no PR: o contêiner é Linux, e o `wsl.exe` dos testes é falso.
