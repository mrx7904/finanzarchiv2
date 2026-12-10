//! The commands of the pages of "Einstellungen" that no other view had: where the archive lies with its counts and
//! snapshots, whether the local model is reached, the choice of the model, the number of workers and the Papierkorb.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::{CommandError, with_archive, with_ready};
use crate::archive::{Opened, snapshots};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotRow {
    pub name: String,
    /// UTC, ISO 8601.
    pub taken_at: String,
    /// "täglich", "vor einer Umstellung" or "nach einem Import".
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveInfo {
    pub folder: String,
    /// What the archive is, in one line: the file, the folder of the originals and the folder of the snapshots.
    pub parts: String,
    pub documents: u32,
    pub bookings: u32,
    pub accounts: u32,
    pub snapshots: Vec<SnapshotRow>,
    /// "bereit", or why PDFs are not read.
    pub pdf: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    pub name: String,
    pub address: String,
    pub reached: bool,
    pub installed: bool,
    /// Why it is not ready, German, when it is not.
    pub problem: Option<String>,
    /// The measured default (`decision-model.md`).
    pub default_name: String,
    /// Documents that wait for the model; they go on by themselves once it answers.
    pub waiting: u32,
    /// The workers of the intake as set, and the measured default (`decision-intake.md`). A change counts at the next
    /// start.
    pub workers: u32,
    pub default_workers: u32,
    /// The owner may set from one worker up to these.
    pub most_workers: u32,
    pub without_model: bool,
    /// The model the chat asks: the owner's choice for it, or the one that reads.
    pub chat_name: String,
    /// Whether the owner chose a model for the chat, so it no longer follows the one that reads.
    pub chat_own: bool,
}

/// The model the owner chose, `None` when `OLLAMA_HOST` names no address.
pub struct ModelChoice(pub Option<Arc<crate::ollama::Chosen>>);

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelRow {
    pub name: String,
    /// "7,6 GB".
    pub size: String,
    pub default: bool,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrashInfo {
    pub files: u32,
    pub size: String,
}

#[tauri::command(async)]
#[specta::specta]
pub fn archive_info(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<ArchiveInfo, CommandError> {
    with_archive(&archive, |ready| {
        let counts =
            crate::archive::counts::of(ready.connection()).map_err(|_| CommandError::internal())?;
        let snapshots = snapshot_rows(ready.path())?;
        Ok(ArchiveInfo {
            folder: ready
                .path()
                .parent()
                .map(|folder| folder.display().to_string())
                // The archive is a file, so it lies in a folder.
                .unwrap_or_default(),
            parts: format!(
                "{}, Ordner „{}“ und „{}“",
                crate::archive::FILE_NAME,
                crate::documents::ARCHIVE_FOLDER,
                crate::archive::snapshots::FOLDER
            ),
            documents: counts.documents,
            bookings: counts.bookings,
            accounts: counts.accounts,
            snapshots,
            pdf: if crate::pdf::engine().is_ok() {
                "bereit".to_owned()
            } else {
                crate::pdf::MISSING_LINE.to_owned()
            },
        })
    })
}

/// Whether the local model answers: "Verbindung testen" calls it again.
#[tauri::command]
#[specta::specta]
pub async fn model_status(
    archive: State<'_, Arc<Mutex<Opened>>>,
) -> Result<ModelStatus, CommandError> {
    let configured = with_ready(&archive, |conn| {
        model_settings(conn).map_err(|_| CommandError::internal())
    })?;
    let asked = configured.name.clone();
    let reached = tauri::async_runtime::spawn_blocking(move || ollama_answer(asked))
        .await
        .map_err(|_| CommandError::internal())?;
    Ok(ModelStatus {
        name: configured.name.clone(),
        address: reached.address,
        reached: reached.reached,
        installed: reached.installed,
        problem: reached.problem,
        default_name: crate::readers::model::default_model().to_owned(),
        waiting: configured.waiting,
        workers: configured.workers,
        default_workers: u32::try_from(crate::intake::jobs::DEFAULT_WORKERS).unwrap_or(0),
        most_workers: u32::try_from(crate::intake::jobs::MOST_WORKERS).unwrap_or(0),
        without_model: configured.without_model,
        chat_own: configured.chat_own.is_some(),
        chat_name: configured.chat_own.unwrap_or(configured.name),
    })
}

/// "Erneut prüfen": the jobs that rest for a missing model are asked again, once.
#[tauri::command(async)]
#[specta::specta]
pub fn recheck_model(intake: State<'_, Arc<crate::intake::Intake>>) {
    intake.recheck_model();
}

/// "Ohne Modell lesen": on, the documents that wait for the model go on with what code read.
#[tauri::command(async)]
#[specta::specta]
pub fn set_without_model(
    archive: State<'_, Arc<Mutex<Opened>>>,
    intake: State<'_, Arc<crate::intake::Intake>>,
    on: bool,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        crate::readers::model::set_without_model(conn, on).map_err(|_| CommandError::internal())
    })?;
    intake.recheck_model();
    Ok(())
}

/// The models installed in Ollama, by name. Ollama out of reach is a failure with its German reason.
#[tauri::command]
#[specta::specta]
pub async fn list_models() -> Result<Vec<ModelRow>, CommandError> {
    tauri::async_runtime::spawn_blocking(|| {
        let model = crate::ollama::Ollama::from_env(crate::readers::model::default_model())
            .map_err(|error| CommandError::refused(error.to_string()))?;
        Ok(model
            .models()
            .map_err(|error| CommandError::refused(error.to_string()))?
            .into_iter()
            .map(|installed| ModelRow {
                default: installed.name == crate::readers::model::default_model(),
                size: size_text(installed.bytes),
                name: installed.name,
            })
            .collect())
    })
    .await
    .map_err(|_| CommandError::internal())?
}

/// The owner's choice of the model: kept in the archive and asked from the next document on.
#[tauri::command(async)]
#[specta::specta]
pub fn choose_model(
    archive: State<'_, Arc<Mutex<Opened>>>,
    choice: State<'_, ModelChoice>,
    intake: State<'_, Arc<crate::intake::Intake>>,
    name: String,
) -> Result<(), CommandError> {
    let chosen_name = name.trim().to_owned();
    if chosen_name.is_empty() {
        return Err(CommandError::refused("Welches Modell?".into()));
    }
    held_to_this_machine(
        &chosen_name,
        crate::ollama::Ollama::from_env(&chosen_name).and_then(|asked| asked.models()),
    )?;
    with_ready(&archive, |conn| {
        crate::readers::model::choose(conn, &chosen_name).map_err(|_| CommandError::internal())
    })?;
    if let Some(chosen) = &choice.0 {
        let model = crate::ollama::Ollama::from_env(&chosen_name)
            .map_err(|error| CommandError::refused(error.to_string()))?;
        chosen.switch(model);
    }
    intake.recheck_model();
    Ok(())
}

/// The owner's choice of the chat's model, empty to follow the model that reads again. It counts from the next
/// question on, and holds to the models of this machine as `choose_model` does.
#[tauri::command(async)]
#[specta::specta]
pub fn choose_chat_model(
    archive: State<'_, Arc<Mutex<Opened>>>,
    name: String,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        keep_chat_choice(conn, &name, || {
            crate::ollama::Ollama::from_env(name.trim()).and_then(|asked| asked.models())
        })
    })
}

/// Keeps the chat's model where `local`, the models of this machine, holds it. An empty name asks nothing of Ollama.
fn keep_chat_choice(
    conn: &rusqlite::Connection,
    name: &str,
    local: impl FnOnce() -> Result<Vec<crate::ollama::Installed>, crate::ollama::ModelError>,
) -> Result<(), CommandError> {
    let name = name.trim();
    if !name.is_empty() {
        held_to_this_machine(name, local())?;
    }
    crate::readers::model::choose_chat(conn, name).map_err(|_| CommandError::internal())
}

/// The number of workers of the intake, 1 to 4. It counts at the next start of the app.
#[tauri::command(async)]
#[specta::specta]
pub fn set_workers(archive: State<'_, Arc<Mutex<Opened>>>, count: u32) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        let workers = usize::try_from(count).map_err(|_| CommandError::internal())?;
        match crate::intake::jobs::set_workers(conn, workers) {
            Ok(true) => Ok(()),
            Ok(false) => Err(CommandError::refused("1 bis 4 Arbeiter.".into())),
            Err(_) => Err(CommandError::internal()),
        }
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn trash_info(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<TrashInfo, CommandError> {
    let (files, bytes) = crate::documents::trash_contents(&archive_root(&archive)?)
        .map_err(|_| CommandError::internal())?;
    Ok(TrashInfo {
        files,
        size: size_text(bytes),
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn reveal_trash(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<(), CommandError> {
    let folder = crate::documents::trash_folder(&archive_root(&archive)?);
    if !folder.exists() {
        std::fs::create_dir_all(&folder).map_err(|_| CommandError::internal())?;
    }
    super::document_view::files::show_in_folder(&folder)
}

/// "Papierkorb leeren …": the files in it are deleted for good. Returns how many.
#[tauri::command(async)]
#[specta::specta]
pub fn empty_trash(archive: State<'_, Arc<Mutex<Opened>>>) -> Result<u32, CommandError> {
    crate::documents::empty_trash(&archive_root(&archive)?).map_err(|_| {
        CommandError::refused(
            "Der Papierkorb ließ sich nicht ganz leeren. Ist eine Datei darin geöffnet?".into(),
        )
    })
}

/// The reason of a snapshot, from the name of its file.
pub fn reason_of(name: &str) -> &'static str {
    if name.contains("vor-migration") {
        "vor einer Umstellung"
    } else if name.contains("nach-import") {
        "nach einem Import"
    } else {
        "täglich"
    }
}

/// "7,6 GB" of a size in bytes, "812 MB" below one GB.
pub fn size_text(bytes: u64) -> String {
    const GB: u64 = 1_000_000_000;
    const MB: u64 = 1_000_000;
    if bytes >= GB {
        let tenths = (bytes + GB / 20) / (GB / 10);
        format!("{},{} GB", tenths / 10, tenths % 10)
    } else {
        format!("{} MB", (bytes + MB / 2) / MB)
    }
}

/// Only a model of this machine: a remote one would send the text of documents away. The window offers only local
/// ones, the core holds to it as well and takes no name while Ollama cannot list the models of this machine
/// (`knowledge/decision-model.md`).
fn held_to_this_machine(
    name: &str,
    local: Result<Vec<crate::ollama::Installed>, crate::ollama::ModelError>,
) -> Result<(), CommandError> {
    match local {
        Ok(local) if local.iter().any(|model| model.name == name) => Ok(()),
        Ok(_) => Err(CommandError::refused(
            "Dieses Modell ist nicht auf diesem Rechner installiert.".into(),
        )),
        Err(error) => Err(CommandError::refused(format!(
            "{error} Ohne Antwort lässt sich nicht prüfen, ob das Modell auf diesem Rechner liegt."
        ))),
    }
}

fn snapshot_rows(archive: &std::path::Path) -> Result<Vec<SnapshotRow>, CommandError> {
    Ok(snapshots::list(archive)
        .map_err(|_| CommandError::internal())?
        .into_iter()
        .map(|snapshot| {
            let name = snapshot
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                // A snapshot is found by its file name, so it has one.
                .unwrap_or_default();
            SnapshotRow {
                reason: reason_of(&name).to_owned(),
                taken_at: snapshot.taken_at.to_string(),
                name,
            }
        })
        .collect())
}

struct ModelSettings {
    name: String,
    waiting: u32,
    workers: u32,
    without_model: bool,
    chat_own: Option<String>,
}

fn model_settings(conn: &rusqlite::Connection) -> rusqlite::Result<ModelSettings> {
    Ok(ModelSettings {
        name: crate::readers::model::configured(conn)?,
        chat_own: crate::readers::model::chat_own(conn)?,
        waiting: crate::intake::jobs::count_waiting_for_model(conn)?,
        // The workers are 1 to 4.
        workers: u32::try_from(crate::intake::jobs::workers(conn)?).unwrap_or(0),
        without_model: crate::readers::model::without_model(conn)?,
    })
}

struct OllamaAnswer {
    /// Empty where `OLLAMA_HOST` names no address.
    address: String,
    reached: bool,
    installed: bool,
    problem: Option<String>,
}

fn ollama_answer(name: String) -> OllamaAnswer {
    let model = match crate::ollama::Ollama::from_env(&name) {
        Ok(model) => model,
        Err(error) => {
            return OllamaAnswer {
                address: String::new(),
                reached: false,
                installed: false,
                problem: Some(error.to_string()),
            };
        }
    };
    let address = model.base().to_owned();
    match model.installed() {
        Ok(true) => OllamaAnswer {
            address,
            reached: true,
            installed: true,
            problem: None,
        },
        Ok(false) => OllamaAnswer {
            address,
            reached: true,
            installed: false,
            problem: Some(crate::ollama::ModelError::NotInstalled(name).to_string()),
        },
        Err(error) => OllamaAnswer {
            address,
            reached: false,
            installed: false,
            problem: Some(error.to_string()),
        },
    }
}

fn archive_root(archive: &Mutex<Opened>) -> Result<std::path::PathBuf, CommandError> {
    with_archive(archive, |ready| {
        Ok(crate::documents::archive_root(ready.path()))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_snapshot_says_why_it_was_taken() {
        assert_eq!(
            super::reason_of("finanzarchiv-20261127T080000Z-vor-migration.db"),
            "vor einer Umstellung"
        );
        assert_eq!(
            super::reason_of("finanzarchiv-20261127T080000Z-nach-import.db"),
            "nach einem Import"
        );
        assert_eq!(
            super::reason_of("finanzarchiv-20261127T080000Z-taeglich.db"),
            "täglich"
        );
    }

    #[test]
    fn a_size_reads_in_gigabytes_or_megabytes() {
        assert_eq!(super::size_text(8_149_000_000), "8,1 GB");
        assert_eq!(super::size_text(812_400_000), "812 MB");
        assert_eq!(super::size_text(0), "0 MB");
    }

    #[test]
    fn the_models_are_listed_and_the_choice_and_the_workers_hold_over_a_restart() {
        let (address, requests) = crate::testing::fake_server(crate::testing::http_response(
            "200 OK",
            "",
            r#"{"models":[{"name":"zweites:7b","size":4100000000},{"name":"beispiel:1b","size":812400000},{"name":"entfernt:cloud","size":0,"remote_model":"entfernt","remote_host":"https://beispiel.invalid"}]}"#,
        ));
        let model =
            crate::ollama::Ollama::new(&address, "fehlt:3b", std::time::Duration::from_secs(5))
                .unwrap();
        let found = model.models().unwrap();
        assert_eq!(
            found
                .iter()
                .map(|one| (one.name.as_str(), one.bytes))
                .collect::<Vec<_>>(),
            [("beispiel:1b", 812_400_000), ("zweites:7b", 4_100_000_000)]
        );
        assert!(requests.recv().unwrap().starts_with("GET /api/tags "));

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(crate::archive::FILE_NAME);
        {
            let crate::archive::Opened::Ready(ready) =
                crate::archive::open(&path, crate::testing::t0()).unwrap()
            else {
                panic!("not ready")
            };
            let conn = ready.connection();
            crate::readers::model::choose(conn, "beispiel:1b").unwrap();
            assert!(crate::intake::jobs::set_workers(conn, 3).unwrap());
            assert!(!crate::intake::jobs::set_workers(conn, 5).unwrap());
            assert!(!crate::intake::jobs::set_workers(conn, 0).unwrap());
        }
        let crate::archive::Opened::Ready(ready) =
            crate::archive::open(&path, crate::testing::t0()).unwrap()
        else {
            panic!("not ready")
        };
        let conn = ready.connection();
        assert_eq!(
            crate::readers::model::configured(conn).unwrap(),
            "beispiel:1b"
        );
        assert_eq!(crate::intake::jobs::workers(conn).unwrap(), 3);
        crate::readers::model::choose(conn, crate::readers::model::default_model()).unwrap();
        assert_eq!(
            crate::readers::model::configured(conn).unwrap(),
            crate::readers::model::default_model()
        );
    }

    #[test]
    fn a_model_not_listed_is_not_installed() {
        let (address, _) = crate::testing::fake_server(crate::testing::http_response(
            "200 OK",
            "",
            r#"{"models":[{"name":"beispiel:1b","size":1}]}"#,
        ));
        let model =
            crate::ollama::Ollama::new(&address, "fehlt:3b", std::time::Duration::from_secs(5))
                .unwrap();
        assert!(!model.installed().unwrap());
        use crate::ollama::LocalModel;
        let chosen = crate::ollama::Chosen::new(model);
        assert_eq!(chosen.name(), "fehlt:3b");
        chosen.switch(
            crate::ollama::Ollama::new(&address, "beispiel:1b", std::time::Duration::from_secs(5))
                .unwrap(),
        );
        assert_eq!(chosen.name(), "beispiel:1b");
    }

    #[test]
    fn jobs_that_cannot_be_counted_are_a_fault_and_not_0() {
        let (_dir, ready) = crate::testing::ready_archive();
        let conn = ready.connection();
        conn.execute_batch("ALTER TABLE intake_jobs RENAME TO intake_jobs_away")
            .unwrap();
        assert!(super::model_settings(conn).is_err());
    }

    #[test]
    fn a_model_is_refused_while_ollama_cannot_say_that_it_lies_on_this_machine() {
        let error =
            super::held_to_this_machine("entfernt:cloud", Err(crate::ollama::ModelError::Timeout))
                .unwrap_err();
        assert_eq!(error.kind, crate::commands::ErrorKind::Refused);
    }

    #[test]
    fn the_chat_keeps_only_a_model_of_this_machine_and_an_empty_choice_follows_the_reader() {
        let (_dir, ready) = crate::testing::ready_archive();
        let conn = ready.connection();
        let here = || {
            Ok(vec![crate::ollama::Installed {
                name: "fragt:4b".into(),
                bytes: 1,
            }])
        };
        super::keep_chat_choice(conn, " fragt:4b ", here).unwrap();
        assert_eq!(
            crate::readers::model::chat_own(conn).unwrap().as_deref(),
            Some("fragt:4b")
        );
        let remote = super::keep_chat_choice(conn, "entfernt:cloud", here).unwrap_err();
        assert_eq!(remote.kind, crate::commands::ErrorKind::Refused);
        let unanswered =
            super::keep_chat_choice(conn, "fragt:9b", || Err(crate::ollama::ModelError::Timeout))
                .unwrap_err();
        assert_eq!(unanswered.kind, crate::commands::ErrorKind::Refused);
        assert_eq!(
            crate::readers::model::chat_own(conn).unwrap().as_deref(),
            Some("fragt:4b")
        );
        super::keep_chat_choice(conn, "", || panic!("an empty choice asks no model")).unwrap();
        assert_eq!(crate::readers::model::chat_own(conn).unwrap(), None);
    }

    #[test]
    fn the_trash_is_counted_and_emptied() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(crate::documents::ARCHIVE_FOLDER);
        assert_eq!(crate::documents::trash_contents(&root).unwrap(), (0, 0));
        assert_eq!(crate::documents::empty_trash(&root).unwrap(), 0);
        let trash = crate::documents::trash_folder(&root);
        std::fs::create_dir_all(&trash).unwrap();
        std::fs::write(trash.join("a_rechnung.pdf"), [0_u8; 300]).unwrap();
        std::fs::write(trash.join("b_beleg.pdf"), [0_u8; 200]).unwrap();
        assert_eq!(crate::documents::trash_contents(&root).unwrap(), (2, 500));
        assert_eq!(crate::documents::empty_trash(&root).unwrap(), 2);
        assert_eq!(crate::documents::trash_contents(&root).unwrap(), (0, 0));
        assert!(trash.exists(), "the folder stays, only its files go");
    }
}
