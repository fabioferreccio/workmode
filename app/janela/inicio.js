// A entrada da página: junta as telas de cada janela e liga a página ao programa
import { enviar, irPara } from "./janela.js";
import { telas as configuracoes } from "./configuracoes.js";
import { telas as detalhes } from "./detalhes.js";
import { telas as preparar } from "./preparar.js";

const telas = { ...preparar, ...detalhes, ...configuracoes };

// As duas únicas funções globais: o programa as chama
window.mostrar = (dados) => telas[dados.kind](dados);
window.irPara = irPara;

enviar("ready");
