# 0022: compactar o disco do WSL sem administrador

- **Situação:** aceita
- **Data:** 2027-01-01
- **Quem decidiu:** o responsável pelo projeto (DEM-024); os detalhes técnicos são da implementação

## Contexto
A distro guarda tudo em um arquivo `.vhdx` que cresce com o uso. Apagar imagens e arquivos lá dentro libera espaço para o Linux, mas o
arquivo continua do mesmo tamanho no `C:`. Os caminhos conhecidos, `Optimize-VHD` e `diskpart`, pedem administrador, e o primeiro só vem
com o Hyper-V.

## Decisão
- **`workmode compact` e a aba "Disco & Manutenção"** compactam o disco da distro do perfil e mostram o tamanho antes e depois.
- **Só com o ambiente desligado.** Ligado ou pausado, recusa e diz por quê. Nunca desliga sozinho: na janela, o botão leva ao "Desligar"
  de sempre, com a pergunta dele.
- **Pela API de discos virtuais do Windows** (`CompactVirtualDisk`), a mesma que os dois programas usam por baixo. Ela aceita a conta dona
  do arquivo, e por isso **não há pedido de administrador**. Foi provado com um disco de teste em uma conta comum do Windows 11 e, em um Windows descartável, com um disco
  usado e apagado, que foi de 420 para 132 MB com os arquivos intactos.
- **O disco não é montado, e nenhum arquivo de dentro muda.** A compactação só tira do `.vhdx` os blocos que o Linux já avisou estarem
  livres, o que o WSL faz ao apagar.
- **Usa a mesma trava** do começo ao fim. Se a VM ainda segurar o disco, espera até 2 minutos e desiste.
- **Onde está o disco** vem do registro do WSL na conta. A pasta da pessoa aparece como `%USERPROFILE%`.
- **Não roda sozinha,** nem pela automação: pode levar minutos, e a distro não abre enquanto isso.
- **`unsafe`** também em `platform/src/disk.rs`, só para essa chamada.

## Alternativas descartadas
- `Optimize-VHD` e `diskpart`: pediriam administrador sem necessidade.
- `wsl --manage --set-sparse`: faz o Windows devolver sozinho, mas muda o disco de forma permanente e há relatos de perda de dados.
- `fstrim` antes de desligar: o WSL já avisa os blocos livres ao apagar, e pediria `root` na distro.

## Consequências
- O quanto volta só se sabe depois. Se nada foi apagado, pode ser zero.
- Abrir o Ubuntu por fora do Workmode durante a compactação falha até ela terminar.
- Disco do tipo esparso é recusado: nele o Windows já devolve o espaço.
