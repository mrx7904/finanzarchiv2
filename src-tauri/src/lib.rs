//! The core of Finanzarchiv 2.0. Every rule of the archive lives here, the window only shows and asks.

pub mod account_months;
pub mod accounts;
pub mod archive;
pub mod background;
pub mod balances;
pub mod categorize;
pub mod chat;
pub mod checks;
pub mod commands;
pub mod corrections;
pub mod dates;
pub mod days;
pub mod depot;
pub mod documents;
pub mod downloads;
pub mod evaluations;
pub mod export;
mod fixed;
pub mod folders;
pub mod hand;
pub mod hints;
pub mod intake;
pub mod invoices;
pub mod joined;
pub mod kinds;
pub mod links;
pub mod log;
pub mod mail;
pub mod measured;
pub mod menu;
pub mod money;
pub mod moves;
pub mod naming;
pub mod ollama;
pub mod orders;
pub mod pages;
pub mod paid_by;
pub mod paid_outside;
pub mod parties;
pub mod payments;
pub mod pdf;
pub mod previews;
pub mod readers;
pub mod recurring;
pub mod review;
pub mod salary;
pub mod search;
pub mod statements;
pub mod taxes;
#[cfg(test)]
mod testing;
pub mod tray;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::Timestamp;
use rusqlite::Connection;
use tauri::{DragDropEvent, Manager, WindowEvent};
use tauri_specta::Event;

use archive::Opened;
use commands::documents::IntakeChanged;
use intake::Intake;

/// How often the icon in the tray says what waits in "Prüfen".
const TRAY_EVERY: Duration = Duration::from_secs(30);
/// Every this many rounds of the tray, once an hour, the daily snapshot is taken when it is due.
const ROUNDS_PER_SNAPSHOT_LOOK: u32 = 120;
/// How long the end of the app waits for a job of the intake that still runs.
const END_WAIT: Duration = Duration::from_secs(5);

/// Starts the app and returns how it ended, so `main` needs no `expect`.
pub fn run() -> ExitCode {
    if let Some(code) = probe_pdf(&std::env::args().collect::<Vec<_>>()) {
        return code;
    }
    let commands = commands::builder();
    let builder = tauri::Builder::default()
        // First of all plugins, as its documentation asks (`knowledge/decision-app-shell.md`).
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            second_start(app, &args);
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(commands.invoke_handler())
        .setup(move |app| {
            commands.mount_events(app);
            set_up(app)
        })
        .on_window_event(on_window_event);
    // The menu bar of the Mac. Windows shows none.
    #[cfg(target_os = "macos")]
    let builder = builder.menu(menu::build).on_menu_event(|app, event| {
        if let Some(entry) = menu::MenuEntry::of(event.id().as_ref()) {
            let _ = menu::MenuChosen { entry }.emit(app);
        }
    });
    let result = builder.build(tauri::generate_context!());
    match result {
        Ok(app) => {
            app.run(|handle, event| match event {
                tauri::RunEvent::Exit => end_in_order(handle),
                // A click on the icon in the Dock shows the window the tray kept hidden.
                #[cfg(target_os = "macos")]
                tauri::RunEvent::Reopen { .. } => tray::open_window(handle),
                // Files dropped on the icon in the Dock, or opened with the app, go into the intake as a drop.
                #[cfg(target_os = "macos")]
                tauri::RunEvent::Opened { urls } => {
                    let paths: Vec<PathBuf> = urls
                        .iter()
                        .filter_map(|url| url.to_file_path().ok())
                        .filter(|path| path.is_file())
                        .collect();
                    if !paths.is_empty() {
                        let intake = handle.state::<Arc<Intake>>();
                        let files = commands::documents::enqueue_dropped(&intake, &paths);
                        let _ = commands::documents::Dropped { files }.emit(handle);
                    }
                }
                _ => {}
            });
            ExitCode::SUCCESS
        }
        Err(error) => {
            // Only the kind of the failure, never a value of the archive (knowledge/conventions.md). Without a window
            // the log may not be set yet, so the line goes to the console too.
            log::problem("Finanzarchiv konnte nicht starten");
            #[expect(
                clippy::print_stderr,
                reason = "an app that cannot start has no window and maybe no log to say so"
            )]
            {
                eprintln!("Finanzarchiv konnte nicht starten: {error}");
            }
            ExitCode::FAILURE
        }
    }
}

/// `--probe-pdf <file>…`: binds PDFium from the app's own resources and counts the pages of each PDF, then ends,
/// before any window, any archive and the hand-over to a running app. `scripts/release.mjs` starts the built app
/// so, to prove that the bundle as signed binds its library and reads PDFs.
fn probe_pdf(args: &[String]) -> Option<ExitCode> {
    use std::io::Write as _;
    // A line the console does not take changes nothing of the answer, which is the exit code.
    let at = args.iter().position(|arg| arg == "--probe-pdf")?;
    let files = &args[at + 1..];
    let program = std::env::current_exe().ok()?;
    let dir = program.parent()?;
    // The resources of a bundle lie in Contents/Resources on the Mac and beside the program on Windows.
    let folders = [dir.join("../Resources/pdfium"), dir.join("pdfium")];
    let Ok(pdfium) = pdf::init(&folders) else {
        let _ = writeln!(
            std::io::stderr(),
            "PDFium fehlt: {}",
            pdf::missing_kind(&folders)
        );
        return Some(ExitCode::FAILURE);
    };
    let mut failed = 0;
    for file in files {
        let pages = match std::fs::read(file).map(|bytes| pdf::check(pdfium, &bytes)) {
            Ok(pdf::PdfCheck::Readable { pages }) => pages,
            _ => 0,
        };
        if pages == 0 {
            failed += 1;
            let _ = writeln!(std::io::stderr(), "ohne Seite: {file}");
        }
    }
    let _ = writeln!(
        std::io::stdout(),
        "PDFium gebunden, {} von {} PDFs mit Seiten",
        files.len() - failed,
        files.len()
    );
    Some(if failed == 0 && !files.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// A second start shows the window of the app that runs and hands it its files.
fn second_start(app: &tauri::AppHandle, args: &[String]) {
    tray::open_window(app);
    let files = handed_files(args, std::env::current_exe().ok().as_deref());
    if !files.is_empty()
        && let Some(intake) = app.try_state::<Arc<Intake>>()
    {
        commands::documents::enqueue_dropped(&intake, &files);
    }
}

/// The files a second start was handed, such as files dropped on the icon of the app: every argument that is a file,
/// the program itself left out.
pub fn handed_files(args: &[String], program: Option<&std::path::Path>) -> Vec<PathBuf> {
    args.iter()
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .filter(|path| program.is_none_or(|program| !same_file(path, program)))
        .collect()
}

fn same_file(one: &std::path::Path, other: &std::path::Path) -> bool {
    match (one.canonicalize(), other.canonicalize()) {
        (Ok(one), Ok(other)) => one == other,
        _ => one == other,
    }
}

fn set_up(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let folder = app.path().app_data_dir()?;
    // The log beside the archive, before the archive can fail and before PDFium is looked for.
    log::to_file(&folder);
    log::on_panic();
    let pdfium = bound_pdfium(app.handle());
    let path = folder.join(archive::FILE_NAME);
    let opened = archive::open(&path, Timestamp::now())?;
    // The window may load the cached pages and nothing else of the disk.
    if app
        .asset_protocol_scope()
        .allow_directory(previews::folder_of(&path), false)
        .is_err()
    {
        log::problem("Der Ordner der Vorschau ließ sich nicht freigeben");
    }
    let settings = match &opened {
        Opened::Ready(ready) => {
            catch_up(ready, pdfium);
            Settings {
                workers: intake::jobs::workers(ready.connection()),
                model_name: readers::model::configured(ready.connection()),
            }
        }
        _ => Settings {
            workers: 0,
            model_name: String::new(),
        },
    };
    let archive = Arc::new(Mutex::new(opened));
    let parts = start_parts(app, &archive, pdfium, &settings);
    // The window reads on a connection of its own, beside the writers of the intake.
    let ready = archive
        .lock()
        .is_ok_and(|opened| matches!(&*opened, Opened::Ready(_)));
    let reader = if ready {
        archive::open_reader(&path).ok()
    } else {
        None
    };
    run_in_background(app, &archive, &parts.intake)?;
    app.manage(commands::Reading(Mutex::new(reader)));
    app.manage(archive);
    app.manage(parts.intake);
    app.manage(commands::settings::ModelChoice(parts.chosen));
    app.manage(commands::export::Exports::default());
    app.manage(commands::folders::PendingFolder::default());
    app.manage(parts.watcher);
    app.manage(parts.mail_reader);
    Ok(())
}

fn bound_pdfium(app: &tauri::AppHandle) -> Option<&'static pdf::Pdfium> {
    let folders = pdfium_folders(app);
    let pdfium = pdf::init(&folders).ok();
    if pdfium.is_none() {
        log::problem_of(
            "PDFium fehlt, PDFs werden nicht angenommen",
            pdf::missing_kind(&folders),
        );
    }
    pdfium
}

/// The library ships as a resource of the app. A debug build also finds it where
/// `scripts/fetch-pdfium.mjs` unpacked it.
fn pdfium_folders(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let bundled = app
        .path()
        .resource_dir()
        .map(|dir| dir.join("pdfium"))
        .into_iter();
    // Only in a debug build, so a release carries no path of the build machine.
    #[cfg(debug_assertions)]
    let bundled = bundled.chain(std::iter::once(pdf::platform_folder(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdfium"),
    )));
    bundled.collect()
}

/// What a start brings up to date in an archive: what an older version read, checked or named otherwise, and what
/// can only be settled once every document is in. A step that fails is logged and the next one runs. The order
/// holds rules, each named at its step.
fn catch_up(ready: &archive::Archive, pdfium: Option<&'static pdf::Pdfium>) {
    let conn = ready.connection();
    let root = documents::archive_root(ready.path());
    catch_up_reading(conn, &root, pdfium);
    catch_up_checks(conn, &root);
    catch_up_mail(conn, &root);
    catch_up_parties(conn);
    catch_up_payments(conn, &root);
}

fn catch_up_reading(conn: &Connection, root: &Path, pdfium: Option<&'static pdf::Pdfium>) {
    if documents::classify_missing(conn).is_err() {
        log::problem("Die Art älterer Dokumente ließ sich nicht bestimmen");
    }
    if let Some(pdfium) = pdfium {
        // Files of a watched folder refused while PDFium was missing are taken now.
        if folders::forget_refused_without_pdf(conn).is_err() {
            log::problem("Ohne PDFium abgelehnte Dateien ließen sich nicht erneut vormerken");
        }
        if readers::e_invoice::extract_missing(conn, root, pdfium).is_err() {
            log::problem("E-Rechnungen älterer Dokumente ließen sich nicht suchen");
        }
    }
    if readers::read_outdated(conn, Timestamp::now()).is_err() {
        log::problem("Ältere Dokumente ließen sich nicht neu lesen");
    }
}

fn catch_up_checks(conn: &Connection, root: &Path) {
    if parties::refold(conn, Timestamp::now()).is_err() {
        log::problem("Die Partner ließen sich nicht neu zusammenfassen");
    }
    if statements::overlap::join_all(conn).is_err() {
        log::problem("Überlappende Kontoauszüge ließen sich nicht abgleichen");
    }
    if moves::find(conn, Timestamp::now()).is_err() {
        log::problem("Umbuchungen zwischen eigenen Konten ließen sich nicht suchen");
    }
    if checks::supersede_statement_rule(conn, Timestamp::now()).is_err() {
        log::problem("Die Kontoauszüge ließen sich nicht neu prüfen");
    }
    if checks::recheck_payslips_once(conn).is_err() {
        log::problem("Die Gehaltsabrechnungen ließen sich nicht neu prüfen");
    }
    if dates::recheck_once(conn, Timestamp::now()).is_err() {
        log::problem("Die Daten der Dokumente ließen sich nicht prüfen");
    }
    if checks::requeue_unchecked(conn, root, Timestamp::now()).is_err() {
        log::problem("Ungeprüfte Dokumente ließen sich nicht in den Eingang legen");
    }
}

fn catch_up_mail(conn: &Connection, root: &Path) {
    if mail::reader::replace_mail_pdfs(conn, root).is_err() {
        log::problem("Die PDFs von Mails ließen sich nicht ersetzen");
    }
    if mail::reader::apply_hints(conn, Timestamp::now()).is_err() {
        log::problem("Dokumente aus Mails ließen sich nicht neu einordnen");
    }
    if checks::recheck_missing_tax(conn, Timestamp::now()).is_err() {
        log::problem("Wartende Belege ließen sich nicht neu prüfen");
    }
}

fn catch_up_parties(conn: &Connection) {
    if parties::payees(conn, Timestamp::now()).is_err() {
        log::problem("Die Empfänger von PayPal-Buchungen ließen sich nicht zuordnen");
    }
    // A document belongs to its sender as read now, before the payees follow the documents: the other way round a
    // booking would go to the party of a stale sender.
    if parties::follow_senders(conn, Timestamp::now()).is_err() {
        log::problem("Doppelte Partner ließen sich nicht zusammenführen");
    }
    if parties::payees_by_documents(conn).is_err() {
        log::problem("Die Empfänger aus verknüpften Belegen ließen sich nicht zuordnen");
    }
    if parties::near::name_by_use(conn).is_err()
        || parties::near::name_chains(conn).is_err()
        || parties::near::merge_alike(conn, Timestamp::now()).is_err()
    {
        log::problem("Doppelte Partner ließen sich nicht zusammenführen");
    }
    // After the payees, so a fee moved to its own party does not look like the shop's.
    if categorize::rules_over_model(conn).is_err() {
        log::problem("Die Kategorien nach Regeln ließen sich nicht setzen");
    }
    if categorize::ask_again_once(conn).is_err() {
        log::problem("Partner ohne Kategorie ließen sich nicht erneut vormerken");
    }
    if categorize::ask_other_again_once(conn).is_err() {
        log::problem("Partner unter Sonstige Ausgaben ließen sich nicht erneut vormerken");
    }
}

fn catch_up_payments(conn: &Connection, root: &Path) {
    if payments::merge_twins(conn, root, Timestamp::now()).is_err()
        || payments::recheck(conn, Timestamp::now()).is_err()
        || payments::pair(conn, Timestamp::now()).is_err()
        || orders::match_invoices(conn).is_err()
    {
        log::problem("PayPal und Bestellungen ließen sich nicht abgleichen");
    }
    if links::find(conn, Timestamp::now()).is_err() {
        log::problem("Dokumente ließen sich nicht ihren Buchungen zuordnen");
    }
}

/// What the archive says of how the parts of the core start.
struct Settings {
    /// 0 for an archive that is not open: no part works on it.
    workers: usize,
    model_name: String,
}

/// The parts of the core that work beside the window.
struct Parts {
    intake: Arc<Intake>,
    /// The model the owner chose, switched by "Modell" in Einstellungen while the app runs.
    chosen: Option<Arc<ollama::Chosen>>,
    watcher: Arc<folders::Watcher>,
    mail_reader: Arc<mail::reader::Reader>,
}

/// Makes the intake, the watcher of the folders and the reader of the mailboxes, and starts them where the archive
/// is open.
fn start_parts(
    app: &tauri::App,
    archive: &Arc<Mutex<Opened>>,
    pdfium: Option<&'static pdf::Pdfium>,
    settings: &Settings,
) -> Parts {
    let workers = settings.workers;
    let handle = app.handle().clone();
    let intake = Intake::new(
        Arc::clone(archive),
        Box::new(move || {
            // The window reloads what it shows. A closed window misses nothing it needs.
            let _ = IntakeChanged.emit(&handle);
        }),
    );
    let chosen = chosen_model(&intake, &settings.model_name);
    if workers > 0 {
        intake.start(workers, pdfium);
    }
    make_inbox(app, archive);
    let watcher = folders::Watcher::new(
        Arc::clone(archive),
        Arc::clone(&intake),
        pdfium,
        intake.model(),
    );
    let mail_reader = mail::reader::Reader::new(
        Arc::clone(archive),
        Arc::clone(&intake),
        intake.model(),
        Box::new(mail::secrets::Keychain),
    );
    if workers > 0 {
        watcher.start();
        mail_reader.start();
    }
    if workers > 0
        && let Some(model) = intake.model()
    {
        categorize::start(Arc::clone(archive), model);
    }
    Parts {
        intake,
        chosen,
        watcher,
        mail_reader,
    }
}

fn chosen_model(intake: &Intake, model_name: &str) -> Option<Arc<ollama::Chosen>> {
    match ollama::Ollama::from_env(model_name) {
        Ok(ollama) => {
            let chosen = Arc::new(ollama::Chosen::new(ollama));
            intake.set_model(Arc::clone(&chosen) as Arc<dyn ollama::LocalModel>);
            Some(chosen)
        }
        Err(_) => {
            log::problem("Das lokale Modell ließ sich nicht einrichten");
            None
        }
    }
}

fn make_inbox(app: &tauri::App, archive: &Mutex<Opened>) {
    if let Ok(documents_dir) = app.path().document_dir()
        && let Opened::Ready(ready) = &*archive::lock(archive)
        && folders::ensure_inbox(ready.connection(), &documents_dir, Timestamp::now()).is_err()
    {
        log::problem("Der Eingangsordner ließ sich nicht anlegen");
    }
}

/// The archive fills while the window is closed: started with the computer the app opens no window, and the icon in
/// the tray stands while "Beim Schließen weiterlaufen" is on. Both are off at the start.
fn run_in_background(
    app: &tauri::App,
    archive: &Arc<Mutex<Opened>>,
    intake: &Arc<Intake>,
) -> tauri::Result<()> {
    app.handle().plugin(tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        Some(vec![background::START_HIDDEN]),
    ))?;
    let hidden = background::started_hidden(&std::env::args().collect::<Vec<_>>());
    if hidden && let Some(window) = app.get_webview_window("main") {
        // A window that does not hide stays open, which only shows more than was asked for.
        let _ = window.hide();
    }
    tray::show(app.handle(), hidden || keeps_running(archive));
    background_rounds(
        app.handle().clone(),
        Arc::clone(archive),
        Arc::clone(intake),
    );
    Ok(())
}

/// Whether the owner switched "Beim Schließen weiterlaufen" on.
fn keeps_running(archive: &Mutex<Opened>) -> bool {
    matches!(&*archive::lock(archive), Opened::Ready(ready) if background::keep_running(ready.connection()))
}

/// Every `TRAY_EVERY` the icon in the tray says what waits in "Prüfen", and once an hour the daily snapshot is
/// taken when it is due, so an app that runs for days keeps one a day.
fn background_rounds(app: tauri::AppHandle, archive: Arc<Mutex<Opened>>, intake: Arc<Intake>) {
    std::thread::spawn(move || {
        let mut round: u32 = 0;
        loop {
            std::thread::sleep(TRAY_EVERY);
            round = round.wrapping_add(1);
            let waiting = {
                let opened = archive::lock(&archive);
                let Opened::Ready(ready) = &*opened else {
                    continue;
                };
                if round.is_multiple_of(ROUNDS_PER_SNAPSHOT_LOOK)
                    && archive::daily(ready, Timestamp::now()).is_err()
                {
                    log::problem("Die tägliche Sicherung ließ sich nicht anlegen");
                }
                // A count that cannot be read shows as nothing waiting until the next round.
                background::waiting(ready.connection()).unwrap_or(0)
            };
            tray::update(&app, waiting, intake.is_paused());
        }
    });
}

fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    // An event the window does not take changes nothing in the core: the next one tells it again.
    // With "Beim Schließen weiterlaufen" the window hides and the app goes on in the tray.
    if let WindowEvent::CloseRequested { api, .. } = event
        && keeps_running(&window.app_handle().state::<Arc<Mutex<Opened>>>())
    {
        api.prevent_close();
        let _ = window.hide();
    }
    // The window draws "Hier ablegen" while files are over it and says how many a drop took.
    if let WindowEvent::DragDrop(drag) = event {
        let handle = window.app_handle();
        match drag {
            DragDropEvent::Enter { .. } => {
                let _ = commands::documents::DropHover { over: true }.emit(handle);
            }
            DragDropEvent::Leave => {
                let _ = commands::documents::DropHover { over: false }.emit(handle);
            }
            DragDropEvent::Drop { paths, .. } => {
                let _ = commands::documents::DropHover { over: false }.emit(handle);
                let intake = handle.state::<Arc<Intake>>();
                let files = commands::documents::enqueue_dropped(&intake, paths);
                let _ = commands::documents::Dropped { files }.emit(handle);
            }
            _ => {}
        }
    }
}

/// The end of the app: the workers take no new job, the reading connection is closed, and the archive writes its
/// log into the file and closes.
fn end_in_order(handle: &tauri::AppHandle) {
    if let Some(intake) = handle.try_state::<Arc<Intake>>()
        && !intake.end(END_WAIT)
    {
        log::problem("Ein Auftrag des Eingangs lief beim Ende noch");
    }
    if let Some(reading) = handle.try_state::<commands::Reading>()
        && let Ok(mut reader) = reading.0.lock()
    {
        reader.take();
    }
    if let Some(archive) = handle.try_state::<Arc<Mutex<Opened>>>()
        && archive::close(&mut archive::lock(&archive)).is_err()
    {
        log::problem("Das Archiv ließ sich beim Ende nicht abschließen");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_hands_over_its_files_and_not_the_program_or_a_flag() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("finanzarchiv2.exe");
        let invoice = dir.path().join("rechnung.pdf");
        std::fs::write(&program, b"x").unwrap();
        std::fs::write(&invoice, b"%PDF").unwrap();
        let args = [
            program.display().to_string(),
            "--flag".to_owned(),
            invoice.display().to_string(),
            dir.path().join("fehlt.pdf").display().to_string(),
            dir.path().display().to_string(),
        ];
        assert_eq!(handed_files(&args, Some(&program)), [invoice]);
        assert_eq!(
            handed_files(&args, None).len(),
            2,
            "without the program known it counts as a file"
        );
    }
}
