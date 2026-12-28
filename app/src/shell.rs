//! A ligação com o Tauri: ícone, menu e diálogos. Nenhuma decisão aqui; elas estão em `desk`.

use auto_launch::{AutoLaunch, WindowsEnableMode};
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu as TrayMenu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, RunEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult};
use workmode_bandeja::desk::{Click, Desk, Menu, Screen};
use workmode_core::Command;

const TITLE: &str = "Workmode";
const CONFIRM_OFF: &str = "Desligar";
const REFRESH: Duration = Duration::from_secs(60);

struct Tray {
    app: AppHandle,
    icon: TrayIcon,
}

pub fn run() {
    tauri::Builder::default()
        // Precisa ser o primeiro plugin
        .plugin(tauri_plugin_single_instance::init(|app, _, _| say(app, "O Workmode já está na bandeja do sistema.")))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let (send, clicks) = channel();
            let icon = TrayIconBuilder::new()
                .icon(tauri::include_image!("icons/icon.png"))
                .tooltip(TITLE)
                .show_menu_on_left_click(true)
                .on_menu_event(move |_, event| forward(event.id().as_ref(), &send))
                .build(app)?;
            let settings = app.path().app_config_dir()?.join("bandeja.json");
            let tray = Tray { app: app.handle().clone(), icon };
            // Consultas e diálogos demoram: fora da thread que desenha o menu
            thread::spawn(move || Desk::new(tray, Box::new(workmode_platform::open), settings).run(&clicks, REFRESH));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("o Tauri não iniciou")
        .run(|_, event| {
            // Sem janela, fechar um diálogo não pode encerrar a bandeja; só o "Sair" encerra
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}

fn forward(id: &str, clicks: &Sender<Click>) {
    let click = match id {
        "on" => Click::Run(Command::On),
        "pause" => Click::Run(Command::Pause),
        "off" => Click::Run(Command::Off),
        "details" => Click::Details,
        "profile" => Click::ChooseProfile,
        "startup" => Click::ToggleOpenWithWindows,
        "quit" => Click::Quit,
        _ => return,
    };
    clicks.send(click).ok();
}

fn say(app: &AppHandle, text: &str) {
    app.dialog().message(text).title(TITLE).kind(MessageDialogKind::Info).show(|_| {});
}

/// A entrada em `HKCU\...\Run` aponta para o executável que está aberto agora.
fn startup_entry() -> Result<AutoLaunch, String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(AutoLaunch::new(TITLE, &program.to_string_lossy(), WindowsEnableMode::CurrentUser, &[] as &[&str]))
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
        items.push(Box::new(item("on", "Ligar ambiente", ready)?));
        items.push(Box::new(item("pause", "Pausar", ready)?));
        items.push(Box::new(item("off", "Desligar ambiente…", ready)?));
        items.push(Box::new(line()?));
        items.push(Box::new(item("details", "Ver detalhes…", ready)?));
        items.push(Box::new(item("profile", "Trocar perfil…", free)?));
        let startup = "Abrir com o Windows";
        items.push(Box::new(CheckMenuItem::with_id(
            app,
            "startup",
            startup,
            free,
            menu.opens_with_windows,
            None::<&str>,
        )?));
        items.push(Box::new(item("quit", "Sair (o ambiente continua como está)", free)?));
        let items: Vec<&dyn IsMenuItem<_>> = items.iter().map(AsRef::as_ref).collect();
        self.icon.set_menu(Some(TrayMenu::with_items(app, &items)?))?;
        // O Windows aceita até 127 caracteres
        self.icon.set_tooltip(Some(format!("{TITLE}: {}", menu.headline).chars().take(120).collect::<String>()))
    }
}

impl Screen for Tray {
    fn show(&self, menu: &Menu) {
        // Falha ao desenhar não tem a quem avisar; a próxima atualização tenta de novo
        self.draw(menu).ok();
    }

    fn tell(&self, text: &str) {
        say(&self.app, text);
    }

    fn confirm_off(&self, text: &str) -> bool {
        // O primeiro botão é o do Enter: por isso "Cancelar" vem antes, e só o nome exato do outro confirma
        let buttons = MessageDialogButtons::OkCancelCustom("Cancelar".into(), CONFIRM_OFF.into());
        let dialog = self.app.dialog().message(text).title("Desligar o ambiente?").kind(MessageDialogKind::Warning);
        dialog.buttons(buttons).blocking_show_with_result() == MessageDialogResult::Custom(CONFIRM_OFF.into())
    }

    fn pick_profile(&self) -> Option<PathBuf> {
        let dialog = self.app.dialog().file().set_title("Escolha o perfil do Workmode").add_filter("Perfil", &["json"]);
        dialog.blocking_pick_file()?.into_path().ok()
    }

    fn opens_with_windows(&self) -> bool {
        startup_entry().is_ok_and(|entry| entry.is_enabled().unwrap_or(false))
    }

    fn open_with_windows(&self, on: bool) -> Result<(), String> {
        let entry = startup_entry()?;
        if on { entry.enable() } else { entry.disable() }.map_err(|e| e.to_string())
    }

    fn quit(&self) {
        self.app.exit(0);
    }
}
