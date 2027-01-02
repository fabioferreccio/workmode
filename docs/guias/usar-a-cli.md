# Usar a CLI

Para preparar o computador, ligar, pausar e desligar o ambiente, liberar memória e abrir seus projetos. Opções, prazos e JSON:
[referência da CLI](../referencia/cli.md).

> **Ainda não provada em uso real.** No Windows, só passou em simulação ([Fase 2](../planos/fase-2-ciclo-na-cli.md)); no Linux nativo,
> só em contêiner ([Fase 5](../planos/fase-5-linux.md)). Até as provas passarem, use em uma máquina de teste.

## 1. Instalar ou gerar o `workmode.exe`
O caminho mais simples é [baixar e conferir](baixar-e-conferir.md) o instalador ou o `.zip`. Com o instalador, use `workmode` no lugar de
`.\workmode.exe`, em um terminal novo, e siga para o passo 2.

Para gerar você mesmo, no Ubuntu, na pasta do projeto:

```bash
mkdir -p target/saida
docker build -t workmode-rust-test -f tests/rust/Dockerfile .
docker run --rm -v "$PWD:/repo:ro" -v "$PWD/target/saida:/saida" workmode-rust-test sh -ec '
  cd /repo && cargo build --locked --release --target x86_64-pc-windows-gnu -p workmode
  cp "$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release/workmode.exe" /saida/'
```

Copie o `target/saida/workmode.exe` e o seu perfil para uma pasta do Windows. Abra o PowerShell **direto no
Windows**: de dentro do Ubuntu, o `off` se recusa, porque encerraria a si mesmo, mas um PowerShell aberto a partir do Ubuntu
pode escapar dessa conferência.

No Linux nativo, a CLI vem com a bandeja no [pacote `.deb`](usar-a-bandeja.md#no-linux-nativo). O perfil é o mesmo, e a seção `wsl` pode ficar de fora.

## 2. Criar o perfil e preparar o computador
Já tem um perfil e o ambiente instalado? Siga para o passo 3.

```powershell
workmode init               # só cria o perfil, por perguntas
workmode setup --dry-run    # mostra o que falta, sem alterar nada
workmode setup              # mostra, pergunta, instala no Windows e liga
```

No Linux nativo, `workmode setup` só confere Docker, Ollama e a extensão do GNOME, sem instalar nada, e liga o ambiente. O passo a passo está
em [instalar](instalar.md#o-caminho-curto). Para rodar sem perguntas, responda por opções:

```powershell
workmode init --yes --empresa "Minha Empresa" --areas "pessoal,trabalho" --gpu não
workmode setup --yes
```

O `--yes` não dispensa a permissão de administrador do Windows nem as senhas do Ubuntu e da chave SSH.

## 3. Dizer quais serviços subir
Opcional: sem serviços do Docker Compose para subir, pule este passo. No perfil, com o caminho completo dentro do Ubuntu:

```json
"lifecycle": {
  "composeFiles": ["/home/usuario/projetos/infra/compose.yaml"],
  "stopTimeoutSeconds": 30
}
```

No Linux nativo, o que roda fora do Docker também pode entrar, se já for um serviço `systemd` da sua conta. O `on` o liga, o `pause`
não mexe e o `off` o para:

```json
"lifecycle": {
  "composeFiles": ["/home/usuario/projetos/infra/compose.yaml"],
  "userServices": ["api.service"]
}
```

## 4. No dia a dia
Em um PowerShell, na pasta em que está o executável:

```powershell
.\workmode.exe status --profile primary.json
.\workmode.exe on     --profile primary.json
.\workmode.exe pause  --profile primary.json
.\workmode.exe off    --profile primary.json --dry-run   # só mostra
.\workmode.exe off    --profile primary.json
```

**Antes de confirmar o `off`**, salve o que estiver aberto no Ubuntu, inclusive o que for pessoal. Ele fecha terminais,
editores e agentes, mesmo os que não aparecem na lista. Volumes, imagens, contêineres e arquivos salvos ficam.

**No Linux nativo** os comandos são os mesmos, com `workmode` no lugar de `.\workmode.exe`, e o `off` só para o que é do perfil:
terminais, editores, agentes e outros contêineres continuam abertos. Detalhes na
[referência](../referencia/cli.md#no-linux-nativo).

## 5. Ver e liberar memória
O `status` mostra quem mais ocupa memória no ambiente e no resto do computador. Para recuperar uma parte **sem fechar nada**:

```powershell
.\workmode.exe reclaim --profile primary.json --dry-run   # só mostra
.\workmode.exe reclaim --profile primary.json
```

Ele descarrega os modelos do Ollama, libera o cache do Linux e enxuga os aplicativos da sua conta do Windows. Os dois primeiros devolvem
memória de fato. O terceiro só leva as páginas paradas para a espera ou para o arquivo de paginação: elas voltam quando você usa o
aplicativo, que pode demorar um instante. No Linux nativo, o cache já conta como disponível, e o número quase não muda.
Para liberar a memória do ambiente todo, use o `off`. Etapa por etapa: [referência](../referencia/cli.md#o-que-o-reclaim-faz).

## 6. Ver projetos e abrir o lazygit ou o terminal
Com o ambiente ligado, liste os repositórios Git de `~/projetos` e abra um deles direto no lazygit ou em um terminal:

```powershell
.\workmode.exe projects --profile primary.json
.\workmode.exe lazygit loja --profile primary.json
.\workmode.exe terminal loja --profile primary.json
```

O projeto pode ser o caminho (`trabalho/cliente-a/loja`) ou só o nome (`loja`), se não houver outro igual. No Linux nativo, use `workmode` no
lugar de `.\workmode.exe`; lá, não é preciso ligar nada antes. Detalhes: [referência](../referencia/cli.md#os-projetos).

## 7. Saber se há versão nova
```powershell
.\workmode.exe check-update
```

Mostra a sua versão, o que mudou nela e se há uma mais nova no GitHub. Não baixa nem instala:
[baixar e conferir](baixar-e-conferir.md#saber-se-há-versão-nova).

## Se algo falhar
Rode o `status`: ele mostra como o ambiente ficou e o que fazer. Repetir o comando é seguro, porque ele confere tudo de novo e
só faz o que falta.

| Mensagem | O que fazer |
|---|---|
| `não parou em 30 s e continua rodando` | O contêiner ignorou o pedido. Veja `docker logs <nome>`. Aumente o `stopTimeoutSeconds` ou, se não houver dado a perder, `docker kill <nome>` |
| `há contêiner rodando de novo` | Algo subiu no meio do `off`. Rode o `off` outra vez |
| `O ambiente mudou desde a lista` | Algo abriu ou fechou enquanto você decidia. Rode de novo e confira a lista |
| `outra operação do Workmode está em andamento` | Espere ela terminar e repita. O `status` funciona enquanto isso |
| `o Docker não ficou pronto` | No Ubuntu, veja `systemctl status docker` |
| `nada mantém a distro ligada` | Ela foi aberta por um terminal, ou o `on` parou no começo. Rode o `on` |
| `a VM do WSL ainda ocupa` | Espere 1 minuto e veja o `status`. Se continuar, confira se há outra distro ligada |
| `parte da liberação falhou` | As linhas que começam com "Falha ao" dizem o que e por quê. O resto foi feito; repetir é seguro |
| `o Ollama não respondeu` | Feche e abra o Ollama pela bandeja |
| `está rodando dentro da distro` | Use um terminal do Windows |
| `aqui dentro do WSL` | O programa do Linux foi aberto no WSL. Use o `workmode.exe`, em um terminal do Windows |
| `o Docker não está instalado` | No Linux nativo, instale o Docker Engine; o Workmode não o instala |
| `não foi possível consultar os serviços da sua conta` | O `systemd` da conta não respondeu. Rode em um terminal da sua sessão, sem `sudo` |
| `ele ligou e caiu`, `ele continua rodando` | Veja `journalctl --user -u <serviço>`, corrija e repita o comando |
| `sua conta não tem acesso ao Docker` | Peça a quem administra a máquina. Entrar no grupo `docker` equivale a ter acesso de administrador |
