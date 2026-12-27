# 0002: isolamento híbrido

- **Situação:** aceita; a distro dedicada foi definida pela [0008](0008-ubuntu-atual-como-dedicada.md)
- **Data:** 2026-12-27
- **Quem decidiu:** o responsável pelo projeto (D2 da DEM-006)

## Contexto
Queremos desligar o trabalho sem afetar o resto da máquina. No WSL2, distros e contêineres dividem a mesma VM.

## Decisão
- Distro WSL **dedicada** ao trabalho.
- Bancos, filas e APIs em **Docker Engine** dentro dela, sem Docker Desktop.
- Agentes, Git e Node **na distro**, fora de contêineres.
- **Ollama no hospedeiro**, com acesso direto à GPU.

## Alternativas descartadas
- Tudo em Docker, inclusive agentes: não economiza RAM, porque a VM é a mesma, e exige montar credenciais e o
  `docker.sock`, que equivale a acesso de root na distro.
- Tudo direto na máquina: mais simples, porém deixa resíduos e é difícil de remover.

## Consequências
- A VM só para se nenhuma outra distro estiver ligada; o comando de desligar precisa avisar quando houver.
- O perfil atual usa a distro `Ubuntu`. A Fase 2 cria a dedicada; o destino da existente ainda precisa ser decidido.
- O motor de contêineres fica atrás de uma interface, para poder adotar o `wslc` quando ele tiver Compose.
