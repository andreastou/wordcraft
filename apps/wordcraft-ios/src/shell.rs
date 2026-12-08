//! The iPhone shell: settings, the file service, the UI runtime and the eframe runner.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::dialogs::service::{FilePanels, FileService};
use craft::host::target::ShellInfo;
use craft::host::{Host, Wake};
use craft::platform::appearance::SystemReader;
use craft::platform::clipboard::{Clipboard, MemoryClipboard};
use craft::platform::open::FileIntake;
use craft::settings::{Location, OpenOptions, SettingsStore, SharedSettings};
use craft::ui::InstallSpec;
use craft::ui::shell::embed;
use craft::window::system::NoWindows;
use wordcraft_engine::Session;
use wordcraft_ui_egui::prefs::Prefs;
use wordcraft_ui_egui::{Services, WordApp};

use crate::paths;

/// Starts WordCraft: never returns while the app runs (UIKit owns the main thread).
pub fn run() -> eframe::Result {
    let home = paths::home();
    let settings_dir = home.as_deref().map(paths::settings);
    let documents = home.as_deref().map(paths::documents);
    for dir in settings_dir.iter().chain(documents.iter()) {
        if let Err(e) = std::fs::create_dir_all(dir) {
            log::warn!("cannot create {}: {e}", dir.display());
        }
    }
    // The file chooser starts where the process is: the folder the Files app shows.
    if let Some(dir) = &documents
        && let Err(e) = std::env::set_current_dir(dir)
    {
        log::warn!("cannot start in {}: {e}", dir.display());
    }
    if let Some(dir) = &settings_dir {
        load_user_fonts(dir);
    }
    let first_run = settings_dir.as_ref().is_none_or(|dir| !dir.join("config.toml").exists());
    let settings = open_settings(settings_dir.clone());

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("WordCraft"),
        // One window for everything: document windows are drawn inside it, as in the browser.
        ..Default::default()
    };
    eframe::run_native(
        "WordCraft",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let wake = waker(&ctx);
            let lang = wordcraft_ui_egui::i18n::Lang::from_pref(&settings.lock().get().language);
            let (file_service, panels) = FileService::new(Wake::new(wake.clone()));
            let host = Arc::new(
                Host::builder(wordcraft_ui_egui::APP)
                    .i18n(wordcraft_ui_egui::i18n::catalogs())
                    .files(Arc::new(file_service))
                    .settings(Arc::new(settings.clone()))
                    .lang(lang.craft_lang())
                    .build(),
            );
            let spec = InstallSpec::new(ShellInfo::current(), Arc::new(NoWindows))
                .app_id("wordcraft")
                .system(SystemReader::start(wake.clone()))
                .clipboard(Clipboard::new(MemoryClipboard::default()));
            embed::install(&ctx, spec, &wordcraft_ui_egui::ui_fonts(lang)).map_err(|e| format!("the runtime could not be installed: {e}"))?;

            let (intake, _sender) = FileIntake::new(Wake::new(wake));
            let mut session = Session::new(wordcraft_engine::doc::Document::new());
            session.system_region = wordcraft_ui_egui::i18n::system_region();
            session.normal_store = settings_dir
                .as_deref()
                .map(|dir| -> Arc<dyn wordcraft_engine::normal_template::NormalStore> { wordcraft_engine::normal_template::FileStore::in_dir(dir) });
            let services = Services { templates_dir: settings_dir.as_ref().map(|d| d.join("Templates")), intake: Some(intake), ..Default::default() };
            // There is no system file panel on iOS: WordCraft's own chooser answers every pick.
            let mut app = WordApp::new(session, services).with_host(host).with_settings(settings.clone()).with_fallback_chooser(true);
            if let Some(dir) = &settings_dir {
                let path = dir.join(Session::USER_DICT_FILE);
                app.session.default_user_dict_path = Some(path.clone());
                app.session.user_dict_path = Some(path);
                let ctx = ctx.clone();
                if let Err(e) = app.session.enable_recovery(dir.join("recovery"), Arc::new(move || ctx.request_repaint())) {
                    log::warn!("local recovery unavailable: {e}");
                }
            }
            let doc = app.session.normal_document();
            app.replace_startup_document(doc);
            app.tell_about_font_downloads();
            // A phone screen is narrower than a page: show the whole width, and give the rulers' room to the
            // page until the person turns them on.
            if let Err(e) = app.run("view.pageWidth", serde_json::json!({})) {
                log::warn!("page width: {e}");
            }
            if first_run && let Err(e) = app.run("view.ruler", serde_json::json!({"value": false})) {
                log::warn!("rulers: {e}");
            }
            app.start_screen();
            Ok(Box::new(Phone { app, panels, settings, touch: crate::touch::Touch::default() }))
        }),
    )
}

/// The app and what the shell pumps for it each frame.
struct Phone {
    app: WordApp,
    /// The file service's chooser; on iOS it always draws WordCraft's own.
    panels: FilePanels,
    settings: SharedSettings<Prefs>,
    /// Turns finger input into taps, swipes, holds and pinches.
    touch: crate::touch::Touch,
}

impl eframe::App for Phone {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if self.touch.filter(raw) {
            // A finger is resting: look again soon, so it becomes a hold without moving.
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(crate::touch::HOLD / 4.0));
        }
        embed::before_input(ctx, |out| self.app.frame_input(out));
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.logic(ctx);
        self.panels.pump_with(self.app.dialog_host_mut(), Some(&*frame));
        embed::logic(ctx, || self.app.close_decision());
        // iOS may end a backgrounded app without warning: preferences are written as they change.
        self.settings.lock().tick(web_time::Instant::now());
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        embed::before_ui(ui.ctx(), frame);
        self.app.ui(ui);
        self.panels.pump_with(self.app.dialog_host_mut(), Some(&*frame));
    }

    fn on_exit(&mut self) {
        self.app.session.finish_recovery();
        if let Err(e) = self.settings.lock().flush() {
            log::warn!("preferences: {e}");
        }
    }
}

/// The settings store in the settings folder, or in memory when there is none.
fn open_settings(dir: Option<PathBuf>) -> SharedSettings<Prefs> {
    let options = match dir {
        Some(dir) => OpenOptions::new(Location::Dir(dir)),
        None => OpenOptions::new(Location::Memory),
    };
    let (store, report) = SettingsStore::<Prefs>::open_with(options);
    if report.has_problems() {
        log::warn!("preferences: {report:?}");
    }
    SharedSettings::new(store)
}

/// Fonts the user added, kept in `fonts` in the settings folder.
fn load_user_fonts(settings_dir: &Path) {
    let dir = settings_dir.join("fonts");
    let (loaded, skipped) = wordcraft_fonts::FontDb::global().load_user_fonts(&dir);
    if !loaded.is_empty() || !skipped.is_empty() {
        log::info!("user fonts: {} loaded, {} skipped from {}", loaded.len(), skipped.len(), dir.display());
    }
}

/// A wake that asks `ctx` for a frame; callable from any thread.
fn waker(ctx: &egui::Context) -> impl Fn() + Send + Sync + Clone + 'static {
    let ctx = ctx.clone();
    move || ctx.request_repaint()
}
