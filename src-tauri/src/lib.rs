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

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use tauri::{DragDropEvent, Manager, WindowEvent};
use tauri_specta::Event;

use commands::documents::IntakeChanged;
use intake::Intake;

/// `--probe-pdf <file>…`: binds PDFium from the app's own resources and counts the pages of each PDF, then ends,
/// before any window, any archive and the hand-over to a running app (#82). `scripts/release.mjs` starts the built app
/// so, to prove that the bundle as signed binds its library and reads PDFs.
fn probe_pdf(args: &[String]) -> Option<ExitCode> {
    use std::io::Write as _;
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

/// Starts the app and returns how it ended, so `main` needs no `expect`.
pub fn run() -> ExitCode {
    if let Some(code) = probe_pdf(&std::env::args().collect::<Vec<_>>()) {
        return code;
    }
    let commands = commands::builder();
    let builder = tauri::Builder::default()
        // First of all plugins, as its documentation asks (v2.tauri.app/plugin/single-instance, read 2026-11-29).
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
            let files = handed_files(&args, std::env::current_exe().ok().as_deref());
            if !files.is_empty()
                && let Some(intake) = app.try_state::<Arc<Intake>>()
            {
                commands::documents::enqueue_dropped(&intake, &files);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(commands.invoke_handler())
        .setup(move |app| {
            commands.mount_events(app);
            let folder = app.path().app_data_dir()?;
            // The log beside the archive, before anything can fail (#70), also before PDFium is looked for (#146).
            log::to_file(&folder);
            log::on_panic();
            let pdfium_at = pdfium_folders(app.handle());
            let pdfium = pdf::init(&pdfium_at).ok();
            if pdfium.is_none() {
                log::problem_of(
                    "PDFium fehlt, PDFs werden nicht angenommen",
                    pdf::missing_kind(&pdfium_at),
                );
            }
            let path = folder.join(archive::FILE_NAME);
            let opened = archive::open(&path, jiff::Timestamp::now())?;
            // The window may load the cached pages and nothing else of the disk (#60).
            if app
                .asset_protocol_scope()
                .allow_directory(previews::folder_of(&path), false)
                .is_err()
            {
                log::problem("Der Ordner der Vorschau ließ sich nicht freigeben");
            }
            let (workers, model) = match &opened {
                archive::Opened::Ready(ready) => {
                    if documents::classify_missing(ready.connection()).is_err() {
                        log::problem("Die Art älterer Dokumente ließ sich nicht bestimmen");
                    }
                    if let Some(pdfium) = pdfium {
                        // Files of a watched folder refused while PDFium was missing are taken now (#82).
                        if folders::forget_refused_without_pdf(ready.connection()).is_err() {
                            log::problem(
                                "Ohne PDFium abgelehnte Dateien ließen sich nicht erneut vormerken",
                            );
                        }
                        let root = documents::archive_root(ready.path());
                        if readers::e_invoice::extract_missing(ready.connection(), &root, pdfium)
                            .is_err()
                        {
                            log::problem("E-Rechnungen älterer Dokumente ließen sich nicht suchen");
                        }
                    }
                    if readers::read_outdated(ready.connection(), jiff::Timestamp::now()).is_err() {
                        log::problem("Ältere Dokumente ließen sich nicht neu lesen");
                    }
                    if parties::refold(ready.connection(), jiff::Timestamp::now()).is_err() {
                        log::problem("Die Partner ließen sich nicht neu zusammenfassen");
                    }
                    if statements::overlap::join_all(ready.connection()).is_err() {
                        log::problem("Überlappende Kontoauszüge ließen sich nicht abgleichen");
                    }
                    // The moves are looked for again once, with the rules of #108.
                    if moves::find(ready.connection(), jiff::Timestamp::now()).is_err() {
                        log::problem(
                            "Umbuchungen zwischen eigenen Konten ließen sich nicht suchen",
                        );
                    }
                    if checks::supersede_statement_rule(ready.connection(), jiff::Timestamp::now())
                        .is_err()
                    {
                        log::problem("Die Kontoauszüge ließen sich nicht neu prüfen");
                    }
                    if checks::recheck_payslips_once(ready.connection()).is_err() {
                        log::problem("Die Gehaltsabrechnungen ließen sich nicht neu prüfen");
                    }
                    // #169: the documents already filed are checked once for a plausible date.
                    if dates::recheck_once(ready.connection(), jiff::Timestamp::now()).is_err() {
                        log::problem("Die Daten der Dokumente ließen sich nicht prüfen");
                    }
                    let root = documents::archive_root(ready.path());
                    if checks::requeue_unchecked(ready.connection(), &root, jiff::Timestamp::now())
                        .is_err()
                    {
                        log::problem("Ungeprüfte Dokumente ließen sich nicht in den Eingang legen");
                    }
                    // #31: mails taken as a PDF are taken again as their text, files of mails get
                    // the kind of their mail where code could not tell.
                    if mail::reader::replace_mail_pdfs(ready.connection(), &root).is_err() {
                        log::problem("Die PDFs von Mails ließen sich nicht ersetzen");
                    }
                    if mail::reader::apply_hints(ready.connection(), jiff::Timestamp::now())
                        .is_err()
                    {
                        log::problem("Dokumente aus Mails ließen sich nicht neu einordnen");
                    }
                    if checks::recheck_missing_tax(ready.connection(), jiff::Timestamp::now())
                        .is_err()
                    {
                        log::problem("Wartende Belege ließen sich nicht neu prüfen");
                    }
                    // #43: a booking of PayPal and the like belongs to its payee.
                    if parties::payees(ready.connection(), jiff::Timestamp::now()).is_err() {
                        log::problem(
                            "Die Empfänger von PayPal-Buchungen ließen sich nicht zuordnen",
                        );
                    }
                    // #117: a document belongs to its sender as read now, before the payees follow the
                    // documents (#148): the other way round a booking went to the party of a stale sender.
                    if parties::follow_senders(ready.connection(), jiff::Timestamp::now()).is_err()
                    {
                        log::problem("Doppelte Partner ließen sich nicht zusammenführen");
                    }
                    // #111: a booking of PayPal without its payee takes the seller of its document.
                    if parties::payees_by_documents(ready.connection()).is_err() {
                        log::problem(
                            "Die Empfänger aus verknüpften Belegen ließen sich nicht zuordnen",
                        );
                    }
                    // A party is named by a spelling in use, the stores of a chain by the chain, names that are one
                    // are merged.
                    if parties::near::name_by_use(ready.connection()).is_err()
                        || parties::near::name_chains(ready.connection()).is_err()
                        || parties::near::merge_alike(ready.connection(), jiff::Timestamp::now())
                            .is_err()
                    {
                        log::problem("Doppelte Partner ließen sich nicht zusammenführen");
                    }
                    // After the payees, so a fee moved to its own party no longer looks like the shop's (#105).
                    if categorize::rules_over_model(ready.connection()).is_err() {
                        log::problem("Die Kategorien nach Regeln ließen sich nicht setzen");
                    }
                    // #111: parties the model answered none for are asked once more, with the better question.
                    if categorize::ask_again_once(ready.connection()).is_err() {
                        log::problem("Partner ohne Kategorie ließen sich nicht erneut vormerken");
                    }
                    // #116: parties the model put in "Sonstige Ausgaben" are asked once more, with it as the last choice.
                    if categorize::ask_other_again_once(ready.connection()).is_err() {
                        log::problem(
                            "Partner unter Sonstige Ausgaben ließen sich nicht erneut vormerken",
                        );
                    }
                    // #32: two mails of one PayPal payment are one, a PayPal mail finds its seller's
                    // invoice, an invoice its order.
                    if payments::merge_twins(ready.connection(), &root, jiff::Timestamp::now())
                        .is_err()
                        || payments::recheck(ready.connection(), jiff::Timestamp::now()).is_err()
                        || payments::pair(ready.connection(), jiff::Timestamp::now()).is_err()
                        || orders::match_invoices(ready.connection()).is_err()
                    {
                        log::problem("PayPal und Bestellungen ließen sich nicht abgleichen");
                    }
                    // #156: the open questions which booking paid a document are decided again
                    // with the rules of this version.
                    if links::find(ready.connection(), jiff::Timestamp::now()).is_err() {
                        log::problem("Dokumente ließen sich nicht ihren Buchungen zuordnen");
                    }
                    (
                        intake::jobs::workers(ready.connection()),
                        readers::model::configured(ready.connection()),
                    )
                }
                _ => (0, String::new()),
            };
            let archive = Arc::new(Mutex::new(opened));
            let handle = app.handle().clone();
            let intake = Intake::new(
                Arc::clone(&archive),
                Box::new(move || {
                    // The window reloads what it shows. A closed window misses nothing it needs.
                    let _ = IntakeChanged.emit(&handle);
                }),
            );
            // The model the owner chose, switched by "Modell" in Einstellungen while the app runs (#67).
            let chosen = match ollama::Ollama::from_env(&model) {
                Ok(ollama) => {
                    let chosen = Arc::new(ollama::Chosen::new(ollama));
                    intake.set_model(Arc::clone(&chosen) as Arc<dyn ollama::LocalModel>);
                    Some(chosen)
                }
                Err(_) => {
                    log::problem("Das lokale Modell ließ sich nicht einrichten");
                    None
                }
            };
            if workers > 0 {
                intake.start(workers, pdfium);
            }
            // The inbox folder and every watched folder (#27): made at start, read once, then watched.
            if let Ok(documents_dir) = app.path().document_dir()
                && let archive::Opened::Ready(ready) = &*archive::lock(&archive)
                && folders::ensure_inbox(ready.connection(), &documents_dir, jiff::Timestamp::now())
                    .is_err()
            {
                log::problem("Der Eingangsordner ließ sich nicht anlegen");
            }
            let watcher = folders::Watcher::new(
                Arc::clone(&archive),
                Arc::clone(&intake),
                pdfium,
                intake.model(),
            );
            if workers > 0 {
                watcher.start();
            }
            // The mailboxes (#31): a round a minute after start, then every 15 minutes.
            let mail_reader = mail::reader::Reader::new(
                Arc::clone(&archive),
                Arc::clone(&intake),
                intake.model(),
                Box::new(mail::secrets::Keychain),
            );
            if workers > 0 {
                mail_reader.start();
            }
            // Categories by the model for the parties without one (#43).
            if workers > 0
                && let Some(model) = intake.model()
            {
                categorize::start(Arc::clone(&archive), model);
            }
            // The window reads on a connection of its own, beside the writers of the intake (#60).
            let ready = archive
                .lock()
                .is_ok_and(|opened| matches!(&*opened, archive::Opened::Ready(_)));
            let reader = if ready {
                archive::open_reader(&path).ok()
            } else {
                None
            };
            // The archive fills while the window is closed (#71): started with the computer the app opens no window,
            // and the icon in the tray stands while "Beim Schließen weiterlaufen" is on. Both are off at the start.
            app.handle().plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                Some(vec![background::START_HIDDEN]),
            ))?;
            let hidden = background::started_hidden(&std::env::args().collect::<Vec<_>>());
            if hidden && let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
            tray::show(app.handle(), hidden || keeps_running(&archive));
            background_rounds(
                app.handle().clone(),
                Arc::clone(&archive),
                Arc::clone(&intake),
            );
            app.manage(commands::Reading(Mutex::new(reader)));
            app.manage(archive);
            app.manage(intake);
            app.manage(commands::settings::ModelChoice(chosen));
            app.manage(commands::export::Exports::default());
            app.manage(commands::folders::PendingFolder::default());
            app.manage(watcher);
            app.manage(mail_reader);
            Ok(())
        })
        .on_window_event(|window, event| {
            // With "Beim Schließen weiterlaufen" the window hides and the app goes on in the tray (#71).
            if let WindowEvent::CloseRequested { api, .. } = event
                && keeps_running(&window.app_handle().state::<Arc<Mutex<archive::Opened>>>())
            {
                api.prevent_close();
                let _ = window.hide();
            }
            // The window draws "Hier ablegen" while files are over it and says how many a drop took (#72).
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
        });
    // The menu bar of the Mac (#75); Windows shows none.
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
                // A click on the icon in the Dock shows the window the tray kept hidden (#71).
                #[cfg(target_os = "macos")]
                tauri::RunEvent::Reopen { .. } => tray::open_window(handle),
                // Files dropped on the icon in the Dock, or opened with the app, go into the intake as a drop (#75).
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
            #[allow(clippy::print_stderr)]
            {
                eprintln!("Finanzarchiv konnte nicht starten: {error}");
            }
            ExitCode::FAILURE
        }
    }
}

/// Whether the owner switched "Beim Schließen weiterlaufen" on (#71).
fn keeps_running(archive: &Mutex<archive::Opened>) -> bool {
    matches!(&*archive::lock(archive), archive::Opened::Ready(ready) if background::keep_running(ready.connection()))
}

/// Every 30 seconds the icon in the tray says what waits in "Prüfen", and once an hour the daily snapshot is taken
/// when it is due, so an app that runs for days keeps one a day (#71).
fn background_rounds(
    app: tauri::AppHandle,
    archive: Arc<Mutex<archive::Opened>>,
    intake: Arc<Intake>,
) {
    std::thread::spawn(move || {
        let mut round: u32 = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            round = round.wrapping_add(1);
            let waiting = {
                let opened = archive::lock(&archive);
                let archive::Opened::Ready(ready) = &*opened else {
                    continue;
                };
                if round.is_multiple_of(120)
                    && archive::daily(ready, jiff::Timestamp::now()).is_err()
                {
                    log::problem("Die tägliche Sicherung ließ sich nicht anlegen");
                }
                background::waiting(ready.connection()).unwrap_or(0)
            };
            tray::update(&app, waiting, intake.is_paused());
        }
    });
}

/// The library ships as a resource of the app. A debug build also finds it where
/// `scripts/fetch-pdfium.mjs` unpacked it.
/// The end of the app (#77, `RunEvent::Exit`, read at docs.rs/tauri on 2026-11-29): the workers take no new job, the
/// reading connection is closed, and the archive writes its log into the file and closes.
fn end_in_order(handle: &tauri::AppHandle) {
    if let Some(intake) = handle.try_state::<Arc<Intake>>()
        && !intake.end(std::time::Duration::from_secs(5))
    {
        log::problem("Ein Auftrag des Eingangs lief beim Ende noch");
    }
    if let Some(reading) = handle.try_state::<commands::Reading>()
        && let Ok(mut reader) = reading.0.lock()
    {
        reader.take();
    }
    if let Some(archive) = handle.try_state::<Arc<Mutex<archive::Opened>>>()
        && archive::close(&mut archive::lock(&archive)).is_err()
    {
        log::problem("Das Archiv ließ sich beim Ende nicht abschließen");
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
