// A entrada da página: junta as telas de cada janela e liga a página ao programa
import { Tabs } from "./componentes.js";
import { enviar } from "./janela.js";
import { telas as configuracoes } from "./configuracoes.js";
import { telas as detalhes } from "./detalhes.js";
import { telas as preparar } from "./preparar.js";
import { telas as projetos } from "./projetos.js";

const telas = { ...preparar, ...detalhes, ...configuracoes, ...projetos };

// As duas únicas funções globais: o programa as chama
window.mostrar = (dados) => telas[dados.kind](dados);
window.irPara = Tabs.open;

enviar("ready");
