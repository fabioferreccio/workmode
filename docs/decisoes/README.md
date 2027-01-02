# Decisões

Uma decisão por arquivo. Decisão aceita não se edita: para mudar, crie outra e aponte para ela na
situação da antiga.

| Nº | Decisão | Situação |
|---|---|---|
| [0001](0001-base-em-repositorio-novo.md) | Base atual em repositório novo; legado arquivado | Aceita; arquivamento adiado pela 0009 |
| [0002](0002-isolamento-hibrido.md) | Isolamento híbrido, com distro WSL dedicada | Aceita; distro definida pela 0008 |
| [0003](0003-ordem-dos-sistemas.md) | Windows, depois Linux, depois macOS | Aceita |
| [0004](0004-tauri-e-rust.md) | Tauri 2 e Rust | Aceita |
| [0005](0005-uso-interno.md) | Uso próprio e da equipe, sem assinatura paga | Aceita; licença e abertura definidas pela 0012 |
| [0006](0006-meta-de-recuperacao.md) | Meta de recuperação de recursos | Aceita |
| [0007](0007-nome-workmode.md) | Nome Workmode | Aceita |
| [0008](0008-ubuntu-atual-como-dedicada.md) | `Ubuntu` atual como distro dedicada | Aceita |
| [0009](0009-adiar-arquivamento-do-legado.md) | Adiar o arquivamento do legado | Aceita |
| [0010](0010-fluxo-git-e-versionamento.md) | GitHub Flow, Conventional Commits e SemVer | Aceita |
| [0011](0011-bandeja-sem-janela.md) | Primeira bandeja sem janela | Aceita; janela só para preparar definida pela 0018 |
| [0012](0012-codigo-publico-com-licenca-mit.md) | Código público com licença MIT | Aceita |
| [0013](0013-lancar-pelo-github-releases.md) | Lançar pelo GitHub Releases, sem assinatura paga | Aceita |
| [0014](0014-validacao-real-em-bloco.md) | Validação real em bloco, antes do lançamento | Aceita; pré-lançamento definido pela 0017 |
| [0015](0015-perfil-e-desligar-no-linux.md) | Perfil sem `wsl` e desligar só o do perfil no Linux nativo | Aceita; serviços opcionais definidos pela 0016 |
| [0016](0016-servicos-da-conta-no-linux.md) | Serviços da conta (`systemd`) no perfil do Linux | Aceita |
| [0017](0017-pre-lancamento-antes-das-provas.md) | Pré-lançamento `0.2.0` antes das provas reais | Aceita |
| [0018](0018-janela-so-para-preparar.md) | Janela sob demanda, só para preparar o computador | Aceita; janelas de detalhes e configurações definidas pela 0019 |
| [0019](0019-janelas-de-detalhes-e-configuracoes.md) | Janelas sob demanda para detalhes e configurações | Aceita; atualização automática definida pela 0025 |
| [0020](0020-liberar-memoria-sem-fechar-nada.md) | Liberar memória sem fechar nada, e ranking de consumo | Aceita |
| [0021](0021-agir-em-uma-coisa-so.md) | Parar, descarregar ou encerrar uma coisa só | Aceita |
| [0022](0022-compactar-o-disco-do-wsl.md) | Compactar o disco virtual do WSL | Aceita |
| [0023](0023-pausar-sozinho.md) | Pausar sozinho, por falta de uso ou horário | Aceita |
| [0024](0024-servidor-do-ollama.md) | O servidor do Ollama acompanha o ambiente, se a pessoa quiser | Aceita |
| [0025](0025-detalhes-ao-vivo.md) | Detalhes se atualiza sozinha enquanto está aberta | Aceita |
| [0026](0026-contextos-e-portas-no-nucleo.md) | Contextos e portas pequenas no núcleo | Aceita |
| [0027](0027-janelas-em-modulos-e-componentes.md) | Janelas em módulos e componentes, sem dependências | Aceita |
| [0028](0028-padroes-dos-scripts.md) | Uma linguagem por finalidade e um padrão para os componentes | Aceita |
| [0029](0029-projetos-git.md) | Projetos Git, só para ver e abrir | Aceita |
| [0030](0030-verificar-atualizacao.md) | Verificar atualização só quando a pessoa pede | Aceita |

## Modelo

```markdown
# NNNN: título
- **Situação:** proposta | aceita | substituída por NNNN
- **Data:** AAAA-MM-DD
- **Quem decidiu:**

## Contexto
## Decisão
## Alternativas descartadas
## Consequências
```
