//! O assistente contra um computador falso, que muda conforme as etapas são aplicadas.

use super::*;
use std::collections::BTreeMap;
use std::fs;

const EMPTY: &str = "\
Windows | perfil primary | modo DryRun | usuário
[ausente]     wsl            falta ativar o recurso VirtualMachinePlatform
    [simulação] ativar o recurso VirtualMachinePlatform
[ok]          vcredist       14.52
[divergente]  edge           StartupBoostEnabled=1
[ausente]     distro         falta a distribuição Ubuntu nesta conta
[ausente]     linux          depende da distribuição
    Aguardando a distribuição
Resumo: 0 alterado(s), 4 pendente(s), 0 com erro
";

fn profile(mode: &str) -> Profile {
    let text = include_str!("../../../config/primary.example.json").replace("\"primary\"", &format!("\"{mode}\""));
    Profile::parse(&text.replace("11434", if mode == "secondary" { "11435" } else { "11434" })).unwrap()
}

/// Componentes que faltam ou diferem. Aplicar um deles o resolve, salvo os que estão em `fails`.
#[derive(Default)]
struct Pc {
    state: BTreeMap<&'static str, (Found, &'static str)>,
    fails: Vec<&'static str>,
    denies: bool,
    elevated: bool,
    manual: bool,
    user: bool,
    creates_user: bool,
    cannot_schedule: bool,
    scheduled: bool,
    did: Vec<String>,
}

impl Pc {
    fn new(items: &[(&'static str, Found, &'static str)]) -> Self {
        let state = items.iter().map(|(name, state, detail)| (*name, (*state, *detail))).collect();
        Self { state, user: true, creates_user: true, ..Self::default() }
    }
    fn fix(&mut self, names: &[String]) {
        for name in names {
            if let Some(item) = self.state.get_mut(name.as_str())
                && !self.fails.contains(&name.as_str())
            {
                item.0 = Found::Ok;
            }
        }
    }
    fn did(&self, text: &str) -> bool {
        self.did.iter().any(|item| item.contains(text))
    }
}

impl Host for Pc {
    fn simulate(&self) -> Result<Report, String> {
        let items = self.state.iter().map(|(name, (state, detail))| Item::new(name, *state, detail)).collect();
        Ok(Report { items, elevated: self.elevated, manual: self.manual })
    }
    fn linux_user_exists(&self) -> Result<bool, String> {
        Ok(self.user)
    }
    fn lock(&self) -> Result<Lock, String> {
        Ok(Box::new(()))
    }
    fn apply_machine(&mut self, only: &[String], overwrite: &[String]) -> Result<Elevated, String> {
        self.did.push(format!("máquina {} trocando {}", only.join(","), overwrite.join(",")));
        if self.denies {
            return Ok(Elevated::Denied);
        }
        self.fix(only);
        let failed = |name: &&String| self.fails.contains(&name.as_str());
        let errors: String = only.iter().filter(failed).map(|name| format!("    ERRO em {name}: sem rede\n")).collect();
        Ok(Elevated::Ran(Ok(format!("{errors}Resumo: fim"))))
    }
    fn apply_account(&mut self, only: &[String], overwrite: &[String]) -> Result<(), String> {
        self.did.push(format!("conta {} trocando {}", only.join(","), overwrite.join(",")));
        self.fix(only);
        Ok(())
    }
    fn create_linux_user(&mut self) -> Result<(), String> {
        self.did.push("usuário".into());
        self.user = self.creates_user;
        Ok(())
    }
    fn open_ollama(&mut self) -> Result<(), String> {
        self.did.push("ollama".into());
        self.state.insert("ollama-models", (Found::Absent, "faltam: bge-m3"));
        Ok(())
    }
    fn schedule(&mut self) -> Result<(), String> {
        if self.cannot_schedule {
            return Err("registro bloqueado".into());
        }
        self.scheduled = true;
        Ok(())
    }
    fn unschedule(&mut self) -> Result<(), String> {
        self.scheduled = false;
        Ok(())
    }
}

/// Pessoa que aceita os diferentes de `agrees` e desiste na etapa de número `gives_up`, se houver.
#[derive(Default)]
struct Person {
    agrees: Option<Vec<String>>,
    gives_up: Option<usize>,
    steps: Vec<String>,
}
impl Talk for Person {
    fn step(&mut self, text: &str) {
        self.steps.push(text.into());
    }
    fn review(&mut self, _: &Report) -> Option<Vec<String>> {
        self.agrees.clone()
    }
    fn cancelled(&self) -> bool {
        self.gives_up.is_some_and(|step| self.steps.len() >= step)
    }
}
fn accepts(agrees: &[&str]) -> Person {
    Person { agrees: Some(agrees.iter().map(|name| name.to_string()).collect()), ..Person::default() }
}
fn go(pc: &mut Pc, person: &mut Person) -> End {
    prepare(pc, person, &profile("primary")).unwrap()
}
fn new_pc() -> Pc {
    Pc::new(&[
        ("wsl", Found::Absent, ""),
        ("edge", Found::Different, "StartupBoostEnabled=1"),
        ("distro", Found::Absent, ""),
        ("linux", Found::Absent, ""),
        ("vscode", Found::Absent, ""),
    ])
}

#[test]
fn as_listas_de_componentes_sao_as_do_setup() {
    let folder = |name: &str| {
        let path = format!("{}/../components/{name}", env!("CARGO_MANIFEST_DIR"));
        let files = fs::read_dir(path).unwrap().map(|file| file.unwrap().path());
        let mut names: Vec<String> = files.map(|file| file.file_stem().unwrap().to_str().unwrap().into()).collect();
        names.sort();
        names
    };
    let sorted = |list: &[&str]| {
        let mut list: Vec<String> = list.iter().map(|name| name.to_string()).collect();
        list.sort();
        list
    };
    assert_eq!(folder("windows/machine"), sorted(&MACHINE));
    assert_eq!(folder("windows/user"), sorted(&ACCOUNT));
    for name in folder("linux/steps").iter().chain(&sorted(&MACHINE)).chain(&sorted(&ACCOUNT)) {
        assert!(!title(name).is_empty(), "{name} não tem nome para a pessoa");
    }
}
#[test]
fn le_a_simulacao() {
    let report = Report::parse(EMPTY).unwrap();
    assert!(!report.elevated && !report.manual);
    assert_eq!(report.items.len(), 5);
    assert_eq!(report.items[0].changes, ["ativar o recurso VirtualMachinePlatform"]);
    assert_eq!((report.items[1].state, report.items[1].detail.as_str()), (Found::Ok, "14.52"));
    assert_eq!(report.items[2].state, Found::Different);
    assert!(Report::parse(&EMPTY.replace("usuário\n", "administrador\n")).unwrap().elevated);
}
#[test]
fn le_o_log_com_hora_erro_e_conferido() {
    let log = "10:20:30 [ausente]     wsl            faltava\r\n10:20:31     -> ativar\r\n10:20:32     Conferido: 3.0.5\r\n\
               10:20:33 [ausente]     edge           políticas\r\n10:20:34     ERRO em edge: acesso negado\r\n\
               10:20:35 Resumo: 1 alterado(s), 0 pendente(s), 1 com erro\r\n";
    let report = Report::parse(log).unwrap();
    assert_eq!(report.items.len(), 2);
    assert_eq!((report.items[0].state, report.items[0].detail.as_str()), (Found::Ok, "3.0.5"));
    assert_eq!((report.items[1].state, report.items[1].detail.as_str()), (Found::Failed, "acesso negado"));
}
#[test]
fn saida_pela_metade_e_erro_e_diz_o_motivo() {
    assert_eq!(Report::parse("ERRO: Perfil ilegível: x\n").unwrap_err(), "Perfil ilegível: x");
    assert!(Report::parse("[ok]  wsl  3\n").unwrap_err().contains("antes do fim"));
}

#[test]
fn computador_limpo_pede_reinicio_e_depois_chega_ao_fim() {
    let mut pc = new_pc();
    pc.user = false;
    assert_eq!(go(&mut pc, &mut accepts(&[])), End::Restart { not_scheduled: None });
    assert_eq!(pc.did, ["máquina wsl trocando "]);
    assert!(pc.scheduled);
    pc.did.clear();
    // Depois de reiniciar: o Ubuntu entra antes do que fica dentro dele, e o que a pessoa manteve só aparece no resumo
    let End::Ready { left } = go(&mut pc, &mut accepts(&[])) else { panic!("{:?}", pc.did) };
    assert_eq!(pc.did, ["conta distro,vscode trocando ", "usuário", "conta linux trocando "]);
    assert_eq!(left.iter().map(|item| item.name.as_str()).collect::<Vec<_>>(), ["edge"]);
    assert!(!pc.scheduled);
}
#[test]
fn com_tudo_certo_nao_pergunta_nem_altera() {
    let mut pc = Pc::new(&[("wsl", Found::Ok, "3"), ("distro", Found::Ok, "Ubuntu")]);
    assert_eq!(go(&mut pc, &mut Person::default()), End::Ready { left: vec![] });
    assert!(pc.did.is_empty());
}
#[test]
fn diferente_so_muda_se_a_pessoa_escolher() {
    let items = [("edge", Found::Different, ""), ("distro", Found::Ok, "")];
    let mut pc = Pc::new(&items);
    assert!(matches!(go(&mut pc, &mut accepts(&[])), End::Ready { left } if left.len() == 1));
    assert!(pc.did.is_empty());
    let mut pc = Pc::new(&items);
    assert_eq!(go(&mut pc, &mut accepts(&["edge"])), End::Ready { left: vec![] });
    assert_eq!(pc.did, ["máquina edge trocando edge"]);
}
#[test]
fn desistir_em_qualquer_ponto_nao_deixa_retomada() {
    let mut pc = new_pc();
    pc.scheduled = true; // de uma tentativa anterior
    assert_eq!(go(&mut pc, &mut Person::default()), End::Cancelled);
    assert!(pc.did.is_empty() && !pc.scheduled);
    for step in 1..8 {
        for after_restart in [false, true] {
            let mut pc = new_pc();
            if after_restart {
                pc.state.insert("wsl", (Found::Ok, ""));
            }
            let end = go(&mut pc, &mut Person { gives_up: Some(step), ..accepts(&[]) });
            let finished = matches!(end, End::Ready { .. } | End::Restart { .. });
            assert!(finished || end == End::Cancelled, "{step}: {end:?}");
            assert!(!pc.scheduled || matches!(end, End::Restart { .. }), "{step}: sobrou retomada");
        }
    }
}
#[test]
fn negar_a_permissao_ou_falhar_para_e_explica_sem_agendar() {
    let mut pc = Pc { denies: true, ..new_pc() };
    let End::Stuck { why, .. } = go(&mut pc, &mut accepts(&[])) else { panic!() };
    assert!(why.contains("não foi concedida") && !pc.scheduled && !pc.did("conta"));
    let mut pc = Pc { fails: vec!["wsl"], ..new_pc() };
    let End::Stuck { why, .. } = go(&mut pc, &mut accepts(&[])) else { panic!() };
    assert!(why.contains("sem rede") && !pc.scheduled && !pc.did("conta"));
    let mut pc = Pc { fails: vec!["distro"], ..new_pc() };
    pc.state.insert("wsl", (Found::Ok, ""));
    assert!(matches!(go(&mut pc, &mut accepts(&[])), End::Stuck { .. }));
    // Falha em algo dispensável não impede ligar, e aparece no resumo
    let mut pc = Pc { fails: vec!["vscode"], ..Pc::new(&[("vscode", Found::Absent, ""), ("distro", Found::Ok, "")]) };
    assert!(matches!(go(&mut pc, &mut accepts(&[])), End::Ready { left } if left[0].name == "vscode"));
    assert_eq!(pc.did.len(), 1, "não repete o que acabou de falhar");
}
#[test]
fn sem_conseguir_agendar_o_motivo_aparece() {
    let mut pc = Pc { cannot_schedule: true, ..new_pc() };
    assert_eq!(go(&mut pc, &mut accepts(&[])), End::Restart { not_scheduled: Some("registro bloqueado".into()) });
}
#[test]
fn conta_secundaria_nunca_pede_administrador() {
    let mut pc = new_pc();
    let end = prepare(&mut pc, &mut accepts(&["edge"]), &profile("secondary")).unwrap();
    assert!(matches!(end, End::Stuck { why, .. } if why.contains("conta principal")));
    pc.state.insert("wsl", (Found::Ok, ""));
    assert!(matches!(prepare(&mut pc, &mut accepts(&["edge"]), &profile("secondary")).unwrap(), End::Ready { .. }));
    assert!(!pc.did("máquina"));
}
#[test]
fn ollama_fechado_e_aberto_antes_de_baixar_os_modelos() {
    let mut pc = Pc::new(&[
        ("distro", Found::Ok, ""),
        ("ollama", Found::Ok, ""),
        ("ollama-models", Found::Absent, "o Ollama não responde na porta 11434"),
    ]);
    assert_eq!(go(&mut pc, &mut accepts(&[])), End::Ready { left: vec![] });
    assert_eq!(pc.did, ["ollama", "conta ollama-models trocando "]);
}
#[test]
fn systemd_recem_ativado_pede_reinicio_em_vez_de_encerrar_o_wsl() {
    let mut pc = Pc::new(&[("distro", Found::Ok, ""), ("linux", Found::Absent, ""), ("wsl-conf", Found::Absent, "")]);
    assert_eq!(go(&mut pc, &mut accepts(&[])), End::Restart { not_scheduled: None });
    assert_eq!(pc.did, ["conta wsl-conf trocando "]);
}
#[test]
fn sem_criar_o_usuario_do_ubuntu_nao_insiste() {
    let mut pc =
        Pc { user: false, creates_user: false, ..Pc::new(&[("distro", Found::Ok, ""), ("linux", Found::Failed, "")]) };
    assert!(matches!(go(&mut pc, &mut accepts(&[])), End::Stuck { why, .. } if why.contains("usuário")));
    assert_eq!(pc.did, ["usuário"]);
}
#[test]
fn aberto_como_administrador_recusa_antes_de_perguntar() {
    let mut pc = Pc { elevated: true, ..new_pc() };
    let mut person = accepts(&[]);
    assert_eq!(prepare(&mut pc, &mut person, &profile("primary")), Err(ELEVATED.into()));
    assert!(pc.did.is_empty());
}
#[test]
fn no_linux_nativo_so_confere() {
    let mut pc = Pc { manual: true, ..Pc::new(&[("docker", Found::Failed, ""), ("icone", Found::Absent, "")]) };
    assert!(matches!(go(&mut pc, &mut accepts(&[])), End::Stuck { .. }));
    pc.state.insert("docker", (Found::Ok, ""));
    assert!(matches!(go(&mut pc, &mut accepts(&[])), End::Ready { left } if left.len() == 1));
    assert!(pc.did.is_empty());
}

/// O caso real: o Ubuntu pronto, com diferenças e faltas dentro dele.
const INNER: &str = "\
Windows | perfil primary | modo DryRun | usuário
[ok]          distro         Ubuntu
[ausente]     linux          2 pendências no Ubuntu: git (diferente do perfil: user.name); ollama-link (faltam modelos: bge-m3)
WSL | perfil primary | modo dry-run
[ok]        docker        versão 29.1
[divergente] git           diferente do perfil: user.name\u{20}
    Mantido como está. Para trocar: --overwrite git
[ausente]   ollama-link   faltam modelos: bge-m3\u{20}
    Resolva no Windows: abra o Ollama ou rode o setup.ps1
Resumo: 0 alterado(s), 2 pendente(s), 0 com erro
Resumo: 0 alterado(s), 1 pendente(s), 0 com erro
";

#[test]
fn pendencias_do_ubuntu_aparecem_uma_a_uma_com_o_motivo() {
    let report = Report::parse(INNER).unwrap();
    assert!(report.is("linux", Found::Absent), "o resumo continua no JSON e no plano");
    let end = crate::text::setup_end(&End::Ready { left: report.left() }).join("\n");
    assert!(end.contains("- Ubuntu: Nome e e-mail do Git (git): diferente do perfil: user.name\n"), "{end}");
    assert!(end.contains("- Ubuntu: Acesso ao Ollama (ollama-link): faltam modelos: bge-m3"), "{end}");
    assert!(!end.contains("Programas dentro"), "{end}");
    let found = crate::text::found(&report).join("\n");
    assert!(found.contains("Ubuntu: Nome e e-mail do Git") && !found.contains("Programas dentro"), "{found}");
}
#[test]
fn sem_a_lista_de_dentro_o_resumo_do_ubuntu_fica() {
    let names = |items: &[Item]| shown(items).into_iter().map(|item| item.title).collect::<Vec<_>>();
    let linux = |state| Item::new("linux", state, "depende da distribuição");
    for state in [Found::Ok, Found::Absent, Found::Failed] {
        assert_eq!(names(&[linux(state)]), ["Programas dentro do Ubuntu"]);
    }
    assert_eq!(
        names(&[linux(Found::Ok), Item::new("docker", Found::Ok, "")]),
        ["Programas dentro do Ubuntu", "Docker"]
    );
    // Um erro na própria conferência nunca some
    assert_eq!(names(&[linux(Found::Failed), Item::new("git", Found::Different, "")])[0], "Programas dentro do Ubuntu");
    // No Linux nativo não há Ubuntu dentro de outro sistema
    assert_eq!(names(&[Item::new("docker", Found::Failed, "")]), ["Docker"]);
}
#[test]
fn diferenca_mantida_no_ubuntu_nao_reaplica_tudo() {
    let items = [("distro", Found::Ok, ""), ("linux", Found::Absent, ""), ("git", Found::Different, "")];
    let mut pc = Pc::new(&items);
    assert!(matches!(go(&mut pc, &mut accepts(&[])), End::Ready { left } if left.len() == 2));
    assert!(pc.did.is_empty(), "{:?}", pc.did);
    let mut pc = Pc::new(&items);
    go(&mut pc, &mut accepts(&["git"]));
    assert_eq!(pc.did[0], "conta git trocando git");
}
