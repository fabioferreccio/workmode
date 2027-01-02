# 0024: o servidor do Ollama acompanha o ambiente, se a pessoa quiser
- **Situação:** aceita
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto (DEM-024, adendo A)

## Contexto
O Ollama costuma iniciar com o sistema e ficar ligado o dia todo, mesmo com o ambiente desligado. O "desligar" descarregava os modelos, mas
o servidor continuava lá. O responsável pediu que o Workmode possa cuidar dele, no Windows e no Linux.

## Decisão
- **Nada muda sem a pessoa escolher.** Ao instalar ou atualizar, o Workmode só lê como está. O início automático só é alterado em
  **Configurações → Geral** ou com `workmode ollama manage`, e `ollama system` desfaz.
- **Controlado pelo Workmode:** o `on` liga o servidor, depois dos contêineres, e o `off` o para. O `pause` não: sem modelo carregado, ele
  quase não ocupa memória. Ele deixa de iniciar com o sistema.
- **Ligar e parar na hora** valem nos dois modos, em Detalhes ou pela CLI. Parar só pergunta se houver modelo carregado, porque uma resposta
  em andamento é interrompida.
- **No Windows,** sem administrador: o atalho `Ollama.lnk` da pasta Inicializar e as entradas de `HKCU\...\Run` são **guardados**, e não
  apagados, em `%LOCALAPPDATA%\workmode\ollama`, e voltam como eram. O que o Gerenciador de Tarefas desativou conta como desativado. Parar encerra
  só o que roda da pasta do Ollama, na sessão atual.
- **No Linux,** com o serviço da conta (`systemctl --user`), sem `sudo`. Com o serviço do sistema, só com `sudo -n`: se ele exigir senha, a
  ação para, diz por quê e mostra o comando. Sem serviço, o Workmode só mostra o estado.
- **Se o início automático voltar,** por uma atualização do Ollama, a janela avisa e oferece desativar de novo. Nunca sozinha.
- **Um contrato só no `core/`** (`ollama.rs` e três ações do plano), para um futuro macOS só precisar da parte do sistema. O sistema continua a ser
  alterado só por `Platform::execute`.

## Alternativas descartadas
- Desativar o início automático ao instalar: mudaria um programa de outra pessoa sem perguntar.
- Apagar o atalho: recriá-lo perderia as opções que o instalador do Ollama pôs nele.
- Rodar `ollama serve` direto, no Windows: ignoraria o que a pessoa configurou no aplicativo do Ollama, como a pasta dos modelos.
- Pedir a senha de administrador no Linux: o Workmode nunca pede senha.

## Consequências
- Quem remove o Workmode com o Ollama controlado por ele precisa antes voltar para **Iniciar com o sistema**.
- Abrir o Ollama no Windows pode mostrar a janela dele, como ao abri-lo pelo Menu Iniciar. Não foi provado em um Windows em uso.
