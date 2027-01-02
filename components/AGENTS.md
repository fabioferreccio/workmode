# `components/`: a preparação do computador

Um arquivo por item que o setup instala ou configura. Vale também o [AGENTS.md da raiz](../AGENTS.md).

| Caminho | O que tem |
|---|---|
| `windows/machine/`, `windows/user/` | Itens que exigem administrador e itens da conta |
| `windows/lib/` | Por assunto: `contract.ps1`, `profile.ps1`, `system.ps1`, `changes.ps1` e `ini.ps1`. `runner.ps1` é o laço |
| `linux/setup.sh` | Entrada no Linux, com a lista e o laço |
| `linux/steps/` | Os itens |
| `linux/lib/` | Por assunto: `contract.sh`, `profile.sh`, `files.sh` e `install.sh`. `profile.py` lê e valida o perfil; `textconf.py` muda uma linha de um arquivo |
| `linux/files/`, `linux/templates/` | O que é copiado ou preenchido |

- PowerShell 5.1, em UTF-8 com BOM e CRLF.
- Para testar o Linux, `../tests/container/run.sh`. Ele instala de verdade, em um contêiner, e confere que a segunda vez não muda nada.
- Como criar um: [CONTRIBUTING](../CONTRIBUTING.md#criar-um-componente). Por quê: [decisão 0028](../docs/decisoes/0028-padroes-dos-scripts.md).
