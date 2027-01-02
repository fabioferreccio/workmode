# Passos manuais

## Durante o setup
Pela janela **Preparar este computador…** ou por `workmode setup`, o Workmode pede a permissão de administrador na hora, avisa quando é preciso
reiniciar e continua depois. Não o abra como administrador.

1. **Administrador:** se rodar o `setup.ps1` à mão, abra o PowerShell como administrador, com a conta principal, para a parte da máquina. Nos dois
   casos, se o Ollama já estiver instalado, feche-o pela bandeja em todas as contas antes de `ollama-dir`.
2. **Virtualização:** se o WSL reclamar, ative-a na BIOS/UEFI.
3. **Driver da NVIDIA:** instale no Windows. Não instale driver dentro do Ubuntu.
4. **Reinício:** depois de ativar o WSL pela primeira vez, reinicie o Windows pelo Menu Iniciar.
5. **Usuário do Ubuntu:** crie usuário e senha na janela do Ubuntu que se abre. Se rodou o `setup.ps1` à mão, abra o Ubuntu no Menu Iniciar.
6. **`wsl --shutdown`:** depois de mudar `.wslconfig` ou `/etc/wsl.conf`. Fecha tudo o que estiver aberto no WSL.
7. **Ollama (após `ollama-env`):** feche-o pela bandeja e abra-o de novo para aplicar a porta e as variáveis da conta.
8. **Docker sem `sudo`:** feche e abra o Ubuntu depois de entrar no grupo `docker`.
9. **Conta secundária:** a senha é digitada na criação (no passo de administrador da conta principal). Depois, faça o
   primeiro login nela. Se ela não aparecer na troca de usuário, confira em Configurações > Contas.

## Logins (um por conta, com as credenciais daquela conta)
```bash
claude
codex
agy
gh auth login
glab auth login
```

## SSH
O setup cria `~/.ssh/id_ed25519` e pede a senha da chave (se já existir outra chave em `~/.ssh/*.pub`, ela é mantida).
Cadastre a parte pública no GitHub/GitLab:
```bash
cat ~/.ssh/id_ed25519.pub
ssh -T git@github.com
```

## Maestri
1. Abra o Maestri e faça o login ou ative a licença, se ele pedir.
2. Crie o espaço de trabalho: **Executa em** `WSL`, sua distribuição, seu usuário do Linux e o diretório completo
   (`/home/<usuario>/projetos`). O `~` não funciona nesse campo.
3. Em **Configurações > Terminal > Início Rápido**, crie os presets:

| Nome | Comando |
|---|---|
| Shell (Ubuntu) | `wsl.exe -d Ubuntu --cd /home/<usuario>/projetos` |
| Claude Code | `wsl.exe -d Ubuntu --cd /home/<usuario>/projetos -- bash -lic "claude"` |
| Codex | `wsl.exe -d Ubuntu --cd /home/<usuario>/projetos -- bash -lic "codex"` |
| Antigravity | `wsl.exe -d Ubuntu --cd /home/<usuario>/projetos -- bash -lic "agy"` |
| Ollama | `ollama run qwen2.5-coder:7b` |

Se o Codex der `Connection failed: Operation not permitted` com o Maestri, a alternativa é tirar o sandbox dele no
perfil (`linux.codexDangerFullAccess: true`). Ele passa a poder alterar qualquer arquivo seu.

## Depois
- **GPU:** rode `ollama run llama3.2:3b` e, em outra janela, `ollama ps`. O esperado é `100% GPU`.
- **Isolamento:** com as duas contas abertas, rode `rag-local status` e uma busca na secundária.
- **Limpeza do Docker:** fica fora do setup. `docker system prune -a --volumes` apaga dados de projetos parados.
