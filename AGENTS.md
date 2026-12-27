# Regras para agentes

Projeto **Workmode**: prepara e, a partir da Fase 2, liga e desliga um ambiente de desenvolvimento. Escopo `pessoal`.

## Antes de mudar algo
1. Leia a [arquitetura](docs/arquitetura/visao-geral.md) e a [decisão](docs/decisoes/README.md) ligada ao tema.
2. Decisão aceita não se contraria em silêncio: proponha um novo registro.
3. Convenções de código e de commit: [CONTRIBUTING.md](CONTRIBUTING.md).

## Mapa
| Caminho | O que é |
|---|---|
| `setup.ps1` | Entrada no Windows; carrega os componentes |
| `components/windows/machine/` | Exigem administrador |
| `components/windows/user/` | Conta atual do Windows |
| `components/windows/lib/` | Funções comuns e laço `check → apply → check` |
| `components/linux/setup.sh` | Entrada no Linux |
| `components/linux/steps/` | Um arquivo por componente |
| `schema/profile.schema.json` | Formato do perfil, lido pelos dois lados |
| `config/*.example.json` | Perfis de exemplo; os reais ficam fora do Git |
| `tests/` | Testes rápidos e E2E |

## Comandos
```bash
tests/run.sh            # obrigatório antes de todo commit
tests/container/run.sh  # obrigatório ao mudar components/linux
```

## Nome
`Workmode` no texto; `workmode` em comando, pasta e pacote. Detalhes na [decisão 0007](docs/decisoes/0007-nome-workmode.md).

## Nunca
- Rodar `setup.ps1 -Apply` ou `setup.sh --apply` na máquina real para testar. Use os contêineres.
- Rodar `wsl --shutdown`, `--terminate` ou `--unregister` sem pedido explícito: encerra terminais e agentes em uso,
  inclusive quem executou o comando.
- Alterar o sistema fora de `Invoke-Change` (PowerShell) ou `change` (Bash). Os testes verificam isso.
- Remover contêiner, volume ou imagem que o projeto não criou, ou usar `docker system prune`.
- Gravar nome, e-mail, senha ou token em log, teste ou commit.
- Renomear os identificadores `setup-dev-ia` (marcadores do `~/.bashrc`, pastas de log e backup): máquinas já
  configuradas dependem deles.

## Ao terminar
Informe o que mudou, o resultado dos testes e o que não foi verificado.
