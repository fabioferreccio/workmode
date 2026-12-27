# 0008: `Ubuntu` atual como distro dedicada

- **Situação:** aceita
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (DEM-006)

## Contexto
A [0002](0002-isolamento-hibrido.md) pede uma distro dedicada ao trabalho. Projetos e agentes já estão na `Ubuntu`, e
enquanto ela estiver ligada a VM não para.

## Decisão
Adotar a `Ubuntu` atual como a distro dedicada, **sem migração**. O Workmode gerencia a distro indicada em `wsl.distro`.

## Alternativas descartadas
- Criar uma distro vazia e migrar projeto a projeto: separa melhor e é reversível, mas é lenta.
- Exportar a `Ubuntu` e importar com outro nome: leva tudo de uma vez, inclusive resíduos, e ocupa o dobro do disco.

## Consequências
- **Troca aceita:** uso pessoal e trabalho ficam misturados na mesma distro. A separação é por pasta, não por sistema.
- Desligar o trabalho encerra também o que for pessoal na `Ubuntu`. O `off` precisa listar e confirmar.
- Remover o ambiente apagando a distro deixa de ser opção: levaria os arquivos pessoais junto.
- A meta de RAM fica mais fácil de atingir: só há uma distro a parar.
- Separar no futuro continua possível, com uma nova decisão e um backup conferido.
