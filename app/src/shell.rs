//! A ligação com o Tauri: ícone, menu e diálogos. Nenhuma decisão aqui; elas estão em `desk`.

use auto_launch::AutoLaunch;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::menu::{IsMenuItem, Menu as TrayMenu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use workmode_bandeja::desk::{Click, Desk, Face, Menu, Screen, read_profile};
use workmode_bandeja::details::{CHANGED, DETAILS, Details};
use workmode_bandeja::pane::{Page, Pane};
use workmode_bandeja::preferences::{AUTOMATION, Preferences, SETTINGS, System};
use workmode_bandeja::projects::{self, PROJECTS};
use workmode_bandeja::settings;
use workmode_bandeja::wizard::{self, CREATE, PREPARE, RESUME, Start, Wizard};
use workmode_core::{Command, Platform, Releases, Server, environment::ollama};

const TITLE: &str = "Workmode";
const ASK_OFF: &str = "Desligar o ambiente?";
const CONFIRM_OFF: &str = "Desligar";
/// Argumento da abertura automática: ali ninguém pediu nada, então nada abre diálogo sem necessidade.
const AT_LOGIN: &str = "--ao-entrar";
const REFRESH: Duration = Duration::from_secs(60);

/// Abertura que vem depois da preparação: atualiza a bandeja que já existe, sem aviso.
const PREPARED: &str = "--preparado";
/// Nome interno da janela: cada processo só tem uma.
const WINDOW: &str = "janela";

/// O que muda de uma janela para outra.
#[derive(Clone, Copy)]
struct Kind {
    title: &'static str,
    /// Outro nome para cada uma, para a bandeja e as janelas não se tomarem por uma segunda abertura uma da outra.
    identifier: &'static str,
    /// Com a barra de tarefas, cabem em telas de 768 pixels de altura.
    size: (f64, f64),
    smallest: (f64, f64),
    /// O que fazer em um terminal se ela não abrir.
    instead: &'static str,
}

const PREPARATION: Kind = Kind {
    title: "Preparar este computador",
    identifier: "dev.workmode.preparar",
    size: (560.0, 600.0),
    smallest: (480.0, 500.0),
    instead: "workmode setup",
};
const DETAILS_WINDOW: Kind = Kind {
    title: "Workmode — Detalhes",
    identifier: "dev.workmode.detalhes",
    size: (820.0, 640.0),
    smallest: (640.0, 520.0),
    instead: "workmode status",
};
const SETTINGS_WINDOW: Kind = Kind {
    title: "Workmode — Configurações",
    identifier: "dev.workmode.configuracoes",
    size: (640.0, 640.0),
    smallest: (540.0, 460.0),
    instead: "workmode --help",
};
const PROJECTS_WINDOW: Kind = Kind {
    title: "Workmode — Projetos",
    identifier: "dev.workmode.projetos",
    size: (860.0, 640.0),
    smallest: (660.0, 500.0),
    instead: "workmode projects",
};

struct Tray {
    app: AppHandle,
    icon: TrayIcon,
}

/// Para outra abertura do programa falar com a bandeja.
struct Clicks(Mutex<Sender<Click>>);

/// Respostas da página.
struct Answers(Mutex<Sender<Value>>);

pub fn run() {
    let asked = |argument: &str| std::env::args().any(|arg| arg == argument);
    if asked(PREPARE) || asked(RESUME) || asked(CREATE) {
        let begin = match () {
            () if asked(RESUME) => Start::Resume,
            () if asked(CREATE) => Start::Create,
            () => Start::Welcome,
        };
        window(PREPARATION, move |app, pane, settings| {
            Wizard::new(pane, wizard::Real, settings.clone()).run(begin);
            // Mostra o que mudou na bandeja que está aberta ou, se não houver, abre uma
            if settings::load(&settings).is_some() {
                start(app, PREPARED);
            }
        });
    } else if asked(DETAILS) {
        window(DETAILS_WINDOW, |app, pane, settings| {
            let starter = app.clone();
            let start = Box::new(move |argument: &str| start(&starter, argument));
            Details::new(pane, Box::new(workmode_platform::open), settings, profiles(), start).run();
        });
    } else if asked(PROJECTS) {
        window(PROJECTS_WINDOW, |app, pane, settings| {
            let starter = app.clone();
            let start = Box::new(move |argument: &str| start(&starter, argument));
            projects::Window::new(pane, Box::new(workmode_platform::open), settings, start).run();
        });
    } else if asked(SETTINGS) || asked(AUTOMATION) {
        let tab = if asked(AUTOMATION) { "automation" } else { "general" };
        window(SETTINGS_WINDOW, move |app, pane, settings| {
            Preferences::new(pane, Account(app.clone()), settings, tab).run();
        });
    } else {
        tray();
    }
}

fn context() -> tauri::Context {
    tauri::generate_context!()
}

fn tray() {
    tauri::Builder::default()
        // Precisa ser o primeiro plugin
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if args.iter().any(|arg| arg == PREPARED || arg == CHANGED) {
                app.state::<Clicks>().0.lock().expect("ninguém para no meio").send(Click::Prepared).ok();
            } else if !args.iter().any(|arg| arg == AT_LOGIN) {
                say(app, "O Workmode já está na bandeja do sistema.");
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Era só um aviso, e não há bandeja para recebê-lo
            if std::env::args().any(|arg| arg == CHANGED) {
                app.handle().exit(0);
                return Ok(());
            }
            let (send, clicks) = channel();
            let settings = app.path().app_config_dir()?.join("bandeja.json");
            app.manage(Clicks(Mutex::new(send.clone())));
            let icon = TrayIconBuilder::new()
                .icon(picture(Face::Off))
                .tooltip(TITLE)
                .show_menu_on_left_click(true)
                .on_menu_event(move |_, event| forward(event.id().as_ref(), &send))
                .build(app)?;
            let tray = Tray { app: app.handle().clone(), icon };
            // Consultas e diálogos demoram: fora da thread que desenha o menu
            thread::spawn(move || {
                #[cfg(target_os = "linux")]
                let app = tray.app.clone();
                let mut desk = Desk::new(tray, Box::new(workmode_platform::open), settings.clone());
                let at_login = std::env::args().any(|arg| arg == AT_LOGIN);
                // Antes de procurar onde mostrar o ícone: quem escolheu ligar ao iniciar não depende dele
                if at_login {
                    desk.turn_on_if_asked();
                }
                #[cfg(target_os = "linux")]
                {
                    let refusal = workmode_platform::supported().err();
                    if refusal.is_some() || !icons::wait(at_login) {
                        // Sem suporte ou sem ícone não há menu: ficar aberto só gastaria memória
                        if refusal.is_none() && !at_login && settings::load(&settings).is_none() {
                            start(&app, PREPARE);
                        } else if !at_login {
                            let text = refusal.unwrap_or_else(|| desk.without_icon());
                            app.dialog().message(text).title(TITLE).blocking_show();
                        }
                        app.exit(0);
                        return;
                    }
                }
                desk.run(&clicks, REFRESH);
            });
            Ok(())
        })
        .build(context())
        .expect("o Tauri não iniciou")
        .run(|_, event| {
            // Sem janela, fechar um diálogo não pode encerrar a bandeja; só o "Sair" encerra
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}

/// Abre outro processo do Workmode.
fn start(app: &AppHandle, argument: &str) {
    let child = std::env::current_exe().and_then(|program| std::process::Command::new(program).arg(argument).spawn());
    match child {
        // Sem ninguém esperando, no Linux ele continuaria na lista de processos depois de terminar
        Ok(mut child) => _ = thread::spawn(move || child.wait()),
        Err(error) => say(app, &format!("Não foi possível abrir o Workmode de novo: {error}")),
    }
}

/// Uma janela, em um processo só dela: ao terminar, toda a memória da página volta, o que não acontece quando a janela é da bandeja.
fn window(kind: Kind, run: impl FnOnce(&AppHandle, Pane<Window>, PathBuf) + Send + 'static) {
    let (send, messages) = channel();
    let mut context = context();
    let settings_folder = std::mem::replace(&mut context.config_mut().identifier, kind.identifier.into());
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(window) = app.get_webview_window(WINDOW) {
                if args.iter().any(|arg| arg == AUTOMATION) {
                    window.eval("irPara('automation')").ok();
                }
                window.unminimize().ok();
                window.set_focus().ok();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![pedir])
        .manage(Answers(Mutex::new(send.clone())))
        .setup(move |app| {
            let app = app.handle().clone();
            let settings = app.path().config_dir()?.join(settings_folder).join("bandeja.json");
            // Diálogo e perguntas ao sistema demoram: fora da thread que desenha
            thread::spawn(move || {
                let opened = workmode_platform::supported().and_then(|()| open_window(&app, kind));
                let window = match opened {
                    Ok(window) => window,
                    Err(text) => {
                        app.dialog().message(text).title(TITLE).blocking_show();
                        app.exit(0);
                        return;
                    }
                };
                let closed = Arc::new(AtomicBool::new(false));
                let flag = closed.clone();
                window.on_window_event(move |event| {
                    if matches!(event, WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed) {
                        flag.store(true, Ordering::Relaxed);
                        send.send(serde_json::json!({ "kind": "close" })).ok();
                    }
                });
                run(&app, Pane::new(Window(window), messages, closed), settings);
                app.exit(0);
            });
            Ok(())
        })
        .build(context)
        .expect("o Tauri não iniciou")
        .run(|_, event| {
            // Fechada no meio de uma etapa, espera ela terminar: é este processo que impede outra operação ao mesmo tempo
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}

fn open_window(app: &AppHandle, kind: Kind) -> Result<WebviewWindow, String> {
    let window = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html".into()))
        .title(kind.title)
        .inner_size(kind.size.0, kind.size.1)
        .min_inner_size(kind.smallest.0, kind.smallest.1)
        .center()
        // Só aparece com a página criada: no Windows, fechar antes disso prenderia o programa, e a janela não abriria de novo
        .visible(false)
        .build()
        .map_err(|e| {
            format!("Não foi possível abrir a janela: {e}\n\nEm um terminal, \"{}\" faz o mesmo.", kind.instead)
        })?;
    window.show().and_then(|()| window.set_focus()).ok();
    Ok(window)
}

/// A única coisa que a página pode pedir. Quem decide o que fazer com o pedido é o módulo de cada janela.
#[tauri::command]
fn pedir(pedido: Value, answers: tauri::State<Answers>) {
    answers.0.lock().expect("ninguém para no meio").send(pedido).ok();
}

struct Window(WebviewWindow);

impl Page for Window {
    fn show(&self, screen: &Value) {
        self.0.eval(format!("mostrar({screen})")).ok();
    }
    fn pick_profile(&self) -> Option<PathBuf> {
        pick(self.0.app_handle())
    }
    fn close(&self) {
        self.0.destroy().ok();
    }
}

fn pick(app: &AppHandle) -> Option<PathBuf> {
    let dialog = app.dialog().file().set_title("Escolha o perfil do Workmode").add_filter("Perfil", &["json"]);
    dialog.blocking_pick_file()?.into_path().ok()
}

fn forward(id: &str, clicks: &Sender<Click>) {
    let click = match id {
        "on" => Click::Run(Command::On),
        "pause" => Click::Run(Command::Pause),
        "off" => Click::Run(Command::Off),
        "terminal" => Click::Terminal,
        "projects" => Click::Projects,
        "details" => Click::Details,
        "settings" => Click::Settings,
        "prepare" => Click::Prepare,
        "quit" => Click::Quit,
        _ => return,
    };
    clicks.send(click).ok();
}

fn say(app: &AppHandle, text: &str) {
    app.dialog().message(text).title(TITLE).kind(MessageDialogKind::Info).show(|_| {});
}

/// A conta, para a janela de configurações.
struct Account(AppHandle);

impl System for Account {
    fn opens_at_login(&self) -> bool {
        startup_entry().is_ok_and(|entry| entry.is_enabled().unwrap_or(false))
    }

    fn open_at_login(&self, on: bool) -> Result<(), String> {
        let entry = startup_entry()?;
        if on { entry.enable() } else { entry.disable() }.map_err(|e| e.to_string())
    }

    fn profiles(&self) -> Option<PathBuf> {
        profiles()
    }

    fn ollama(&self) -> Result<Option<Server>, String> {
        let Ok(platform) = self.platform() else { return Ok(None) };
        platform.server()
    }

    fn control_ollama(&self, managed: bool) -> Result<(), String> {
        ollama::control(self.platform()?.as_mut(), managed)
    }

    fn releases(&self) -> Box<dyn Releases> {
        workmode_platform::releases()
    }

    fn start(&self, argument: &str) {
        start(&self.0, argument);
    }
}

impl Account {
    fn platform(&self) -> Result<Box<dyn Platform>, String> {
        let file = workmode_platform::settings::file()?;
        let (_, profile) = read_profile(&file).map_err(|problem| problem.or("Escolha um perfil."))?;
        workmode_platform::open(&profile)
    }
}

/// Pasta em que o assistente grava os perfis.
fn profiles() -> Option<PathBuf> {
    workmode_platform::default_profile().ok()?.parent().map(PathBuf::from)
}

/// Aponta para o executável que está aberto agora, em `HKCU\...\Run` ou em `~/.config/autostart`.
fn startup_entry() -> Result<AutoLaunch, String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let program = program.to_string_lossy();
    #[cfg(windows)]
    let entry = AutoLaunch::new(TITLE, &program, auto_launch::WindowsEnableMode::CurrentUser, &[AT_LOGIN]);
    #[cfg(target_os = "linux")]
    let entry = AutoLaunch::new(TITLE, &program, auto_launch::LinuxLaunchMode::XdgAutostart, &[AT_LOGIN]);
    Ok(entry)
}

/// Desenhos de `docs/design`, refeitos por `packaging/icones.sh`. O Windows reduz 32 para 16 sem borrar, e o GNOME usa 22 ou 44.
fn picture(face: Face) -> tauri::image::Image<'static> {
    #[cfg(windows)]
    {
        use tauri::include_image;
        match face {
            Face::On => include_image!("icons/bandeja/ligado-32.png"),
            Face::Paused => include_image!("icons/bandeja/pausado-32.png"),
            // Os outros dois têm traço cinza, que some em uma barra clara
            Face::Off if workmode_platform::light_taskbar() => include_image!("icons/bandeja/desligado-claro-32.png"),
            Face::Off => include_image!("icons/bandeja/desligado-32.png"),
            Face::Problem if workmode_platform::light_taskbar() => include_image!("icons/bandeja/erro-claro-32.png"),
            Face::Problem => include_image!("icons/bandeja/erro-32.png"),
        }
    }
    // O painel do GNOME é escuro nos dois temas
    #[cfg(target_os = "linux")]
    match face {
        Face::On => tauri::include_image!("icons/bandeja/ligado-44.png"),
        Face::Paused => tauri::include_image!("icons/bandeja/pausado-44.png"),
        Face::Off => tauri::include_image!("icons/bandeja/desligado-44.png"),
        Face::Problem => tauri::include_image!("icons/bandeja/erro-44.png"),
    }
}

impl Tray {
    fn draw(&self, menu: &Menu) -> tauri::Result<()> {
        let app = &self.app;
        let item = |id: &str, text: &str, enabled| MenuItem::with_id(app, id, text, enabled, None::<&str>);
        let line = || PredefinedMenuItem::separator(app);
        let mut items: Vec<Box<dyn IsMenuItem<_>>> = vec![Box::new(item("headline", &menu.headline, false)?)];
        for note in &menu.notes {
            items.push(Box::new(item("note", &format!("Atenção: {note}"), false)?));
        }
        let free = !menu.busy;
        let ready = menu.ready && free;
        items.push(Box::new(line()?));
        for command in menu.offers {
            let (id, text) = match command {
                Command::On => ("on", "Ligar ambiente"),
                Command::Pause => ("pause", "Pausar"),
                Command::Off => ("off", "Desligar ambiente…"),
            };
            items.push(Box::new(item(id, text, ready)?));
        }
        if !menu.offers.is_empty() {
            items.push(Box::new(line()?));
        }
        items.push(Box::new(item("terminal", "Abrir terminal nos projetos", ready && menu.terminal)?));
        items.push(Box::new(item("projects", "Projetos…", ready)?));
        items.push(Box::new(item("details", "Ver detalhes…", ready)?));
        items.push(Box::new(item("settings", "Configurações…", free)?));
        items.push(Box::new(item("prepare", "Preparar este computador…", free)?));
        items.push(Box::new(line()?));
        items.push(Box::new(item("quit", "Sair (o ambiente continua como está)", free)?));
        let items: Vec<&dyn IsMenuItem<_>> = items.iter().map(AsRef::as_ref).collect();
        self.icon.set_menu(Some(TrayMenu::with_items(app, &items)?))?;
        self.icon.set_icon(Some(picture(menu.face)))?;
        // O Windows aceita até 127 caracteres. O Linux não mostra a dica: lá, tudo está no menu
        self.icon.set_tooltip(Some(format!("{TITLE}: {}", menu.headline).chars().take(120).collect::<String>()))
    }
}

impl Screen for Tray {
    fn show(&self, menu: &Menu) -> bool {
        self.draw(menu).is_ok()
    }

    fn tell(&self, text: &str) {
        say(&self.app, text);
    }

    #[cfg(windows)]
    fn confirm_off(&self, text: &str) -> bool {
        use tauri_plugin_dialog::{MessageDialogButtons, MessageDialogResult};
        // O primeiro botão é o do Enter: por isso "Cancelar" vem antes, e só o nome exato do outro confirma
        let buttons = MessageDialogButtons::OkCancelCustom("Cancelar".into(), CONFIRM_OFF.into());
        let dialog = self.app.dialog().message(text).title(ASK_OFF).kind(MessageDialogKind::Warning);
        dialog.buttons(buttons).blocking_show_with_result() == MessageDialogResult::Custom(CONFIRM_OFF.into())
    }

    /// Direto no GTK: pelo plugin, Esc e fechar voltam iguais ao segundo botão, que aqui seria o "Desligar".
    #[cfg(target_os = "linux")]
    fn confirm_off(&self, text: &str) -> bool {
        use gtk::ResponseType;
        use gtk::prelude::*;
        let (send, answer) = channel();
        let text = text.to_owned();
        let shown = self.app.run_on_main_thread(move || {
            let (flags, kind) = (gtk::DialogFlags::empty(), gtk::MessageType::Warning);
            let dialog = gtk::MessageDialog::new(None::<&gtk::Window>, flags, kind, gtk::ButtonsType::None, ASK_OFF);
            dialog.set_title(TITLE);
            dialog.set_secondary_text(Some(&text));
            dialog.add_button("Cancelar", ResponseType::Cancel);
            dialog.add_button(CONFIRM_OFF, ResponseType::Accept);
            dialog.set_default_response(ResponseType::Cancel);
            dialog.connect_response(move |dialog, response| {
                send.send(response == ResponseType::Accept).ok();
                // Fechar pela janela já a destrói
                if response != ResponseType::DeleteEvent {
                    dialog.close();
                }
            });
            dialog.show_all();
            dialog.present();
        });
        shown.is_ok() && answer.recv().unwrap_or(false)
    }

    fn open(&self, window: &str) {
        start(&self.app, window);
    }

    fn quit(&self) {
        self.app.exit(0);
    }
}

/// O GNOME só mostra ícones com uma extensão. Quem os mostra se registra no D-Bus.
#[cfg(target_os = "linux")]
mod icons {
    use gtk::gio::{self, prelude::*};
    use std::thread;
    use std::time::{Duration, Instant};

    /// Ao entrar na conta, a barra pode demorar mais do que o Workmode para abrir.
    pub fn wait(at_login: bool) -> bool {
        let limit = Duration::from_secs(if at_login { 60 } else { 2 });
        let start = Instant::now();
        loop {
            if shown() == Some(true) {
                return true;
            }
            if start.elapsed() >= limit {
                return false;
            }
            thread::sleep(Duration::from_millis(500));
        }
    }

    fn shown() -> Option<bool> {
        const WATCHER: &str = "org.kde.StatusNotifierWatcher";
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
        let property = (WATCHER, "IsStatusNotifierHostRegistered").to_variant();
        let answer = bus.call_sync(
            Some(WATCHER),
            "/StatusNotifierWatcher",
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&property),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            2000,
            gio::Cancellable::NONE,
        );
        answer.ok()?.child_value(0).as_variant()?.get()
    }
}
