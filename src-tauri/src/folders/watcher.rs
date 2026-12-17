//! The watcher of the running app: the system's notifications of the folders, a list of files
//! waiting for their size to stand still, and a round that hands the settled ones to the intake.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use rusqlite::Connection;

use super::cloud::{Cloud, SystemCloud, worth_fetching};
use super::{
    Folder, GONE, Noted, OTHER_KIND, PORTION, SETTLE, Stamp, access_problem, folder_of,
    is_new_or_changed, list, mark_seen, note_verdict, readable, seen_of, set_problem, stamp,
    unseen, wanted,
};
use crate::archive::Opened;
use crate::changes::Action;
use crate::documents::Source;
use crate::downloads::Verdict;
use crate::intake::Intake;

const ROUND_EVERY: Duration = Duration::from_millis(700);
/// How often the cloud is asked for the files it still keeps: a connection that was away is there again by itself.
const ASK_CLOUD_EVERY: Duration = Duration::from_secs(5);
/// The lock is not fair: taken again at once, a command that waits for it would lose every time. So a round lets
/// go of the archive for this long between two portions.
const BETWEEN_PORTIONS: Duration = Duration::from_millis(2);

/// A file waiting for its size to stand still.
struct Waiting {
    /// What it was at the last look, `None` before the first.
    last: Option<Stamp>,
    since: Instant,
}

/// A settled file with what was told of it outside the lock. `None` for a file that is taken without a verdict.
struct Looked {
    path: PathBuf,
    verdict: Option<Verdict>,
}

/// What became of one portion of settled files.
enum Portion {
    Handed(usize),
    /// The jobs or the marks could not be written. The portion waits again, the next one is tried.
    Lost,
    ArchiveAway,
}

/// A lock of its own that a panic poisoned is skipped: the next reading of the folders fills what it guards anew.
pub struct Watcher {
    archive: Arc<Mutex<Opened>>,
    intake: Arc<Intake>,
    pending: Mutex<HashMap<PathBuf, Waiting>>,
    cloud: Box<dyn Cloud>,
    /// The files whose content a cloud still keeps.
    in_cloud: Mutex<BTreeSet<PathBuf>>,
    pdfium: Option<&'static crate::pdf::Pdfium>,
    model: Option<Arc<dyn crate::ollama::LocalModel>>,
    system: Mutex<Option<notify::RecommendedWatcher>>,
    /// Whether the system's watcher runs. The tests give its reports themselves.
    listens: bool,
    /// Each watched folder as kept and as the system resolves it (behind a link, as the temporary folder of macOS).
    roots: Mutex<Vec<(PathBuf, PathBuf)>>,
}

/// A reported path in the spelling of its watched folder: the system may report a folder reached through a link in
/// its resolved form, which `folder_of` and `seen_files` would not know.
pub fn own_spelling(path: &Path, roots: &[(PathBuf, PathBuf)]) -> PathBuf {
    for (kept, resolved) in roots {
        if !path.starts_with(kept)
            && let Ok(rest) = path.strip_prefix(resolved)
        {
            return kept.join(rest);
        }
    }
    path.to_owned()
}

impl Watcher {
    pub fn new(
        archive: Arc<Mutex<Opened>>,
        intake: Arc<Intake>,
        pdfium: Option<&'static crate::pdf::Pdfium>,
        model: Option<Arc<dyn crate::ollama::LocalModel>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            listens: true,
            ..Self::unheard(archive, intake, pdfium, model)
        })
    }

    /// A seam for the tests: a watcher without the system's reports. A test gives them by [`Watcher::reported`].
    pub fn without_reports(
        archive: Arc<Mutex<Opened>>,
        intake: Arc<Intake>,
        pdfium: Option<&'static crate::pdf::Pdfium>,
        model: Option<Arc<dyn crate::ollama::LocalModel>>,
    ) -> Arc<Self> {
        Arc::new(Self::unheard(archive, intake, pdfium, model))
    }

    /// A seam for the tests: a watcher without the system's reports whose cloud is played.
    #[cfg(test)]
    pub(super) fn with_cloud(
        archive: Arc<Mutex<Opened>>,
        intake: Arc<Intake>,
        cloud: Box<dyn Cloud>,
    ) -> Arc<Self> {
        Arc::new(Self {
            cloud,
            ..Self::unheard(archive, intake, None, None)
        })
    }

    fn unheard(
        archive: Arc<Mutex<Opened>>,
        intake: Arc<Intake>,
        pdfium: Option<&'static crate::pdf::Pdfium>,
        model: Option<Arc<dyn crate::ollama::LocalModel>>,
    ) -> Self {
        Self {
            archive,
            intake,
            pending: Mutex::new(HashMap::new()),
            cloud: Box::new(SystemCloud),
            in_cloud: Mutex::new(BTreeSet::new()),
            pdfium,
            model,
            system: Mutex::new(None),
            listens: false,
            roots: Mutex::new(Vec::new()),
        }
    }

    /// Runs the rounds until the app ends.
    pub fn start(self: &Arc<Self>) {
        let me = Arc::clone(self);
        // The first reading runs on the watcher's own thread, so the first view never waits for it.
        std::thread::spawn(move || {
            me.refresh();
            loop {
                std::thread::sleep(ROUND_EVERY);
                me.tick();
            }
        });
        let me = Arc::clone(self);
        // A thread of its own: where asking means reading, it waits for the download.
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(ASK_CLOUD_EVERY);
                me.ask_the_cloud();
            }
        });
    }

    /// What the system reports of new or changed files. A file already waiting keeps its wait: a late report must not
    /// start it again, the stamp of each round tells a real change.
    pub fn reported(&self, paths: impl IntoIterator<Item = PathBuf>) {
        let roots = self
            .roots
            .lock()
            .map(|roots| roots.clone())
            .unwrap_or_default();
        self.await_settling(
            paths
                .into_iter()
                .map(|path| own_spelling(&path, &roots))
                .filter(|path| wanted(path)),
        );
    }

    /// A file on the disk waits for its size to stand still, one a cloud keeps waits for its content.
    fn await_settling(&self, paths: impl IntoIterator<Item = PathBuf>) {
        let (away, here): (Vec<_>, Vec<_>) =
            paths.into_iter().partition(|path| self.cloud.holds(path));
        if let Ok(mut in_cloud) = self.in_cloud.lock() {
            in_cloud.extend(away.into_iter().filter(|path| worth_fetching(path)));
        }
        if let Ok(mut pending) = self.pending.lock() {
            for path in here {
                pending.entry(path).or_insert(Waiting {
                    last: None,
                    since: Instant::now(),
                });
            }
        }
    }

    /// Asks the cloud for each file it still keeps and hands on those whose content came. What cannot be asked for now
    /// stays counted in "Ordner" and is asked for again.
    pub(super) fn ask_the_cloud(&self) {
        let waiting = self
            .in_cloud
            .lock()
            .map(|in_cloud| in_cloud.clone())
            .unwrap_or_default();
        for path in waiting {
            if self.cloud.holds(&path) {
                let _ = self.cloud.ask_for(&path);
            }
            if self.cloud.holds(&path) {
                continue;
            }
            if let Ok(mut in_cloud) = self.in_cloud.lock() {
                in_cloud.remove(&path);
            }
            self.await_settling([path]);
        }
    }

    /// How many files of a folder still wait for their content from a cloud.
    pub fn in_cloud(&self, folder: &Path) -> usize {
        self.in_cloud.lock().map_or(0, |in_cloud| {
            in_cloud
                .iter()
                .filter(|path| path.starts_with(folder))
                .count()
        })
    }

    /// An archive that is closed or cannot be read has no folder to watch for now.
    fn folders(&self) -> Vec<Folder> {
        let guard = crate::archive::lock(&self.archive);
        let Opened::Ready(ready) = &*guard else {
            return Vec::new();
        };
        list(ready.connection()).unwrap_or_default()
    }

    /// Watches the folders as they are now: at start and after every change of the list. Every
    /// folder is read once, so what came while the app was closed is found too.
    pub fn refresh(self: &Arc<Self>) {
        let folders = self.folders();
        let Some(seen) = self.seen_of_each(&folders) else {
            return;
        };
        self.keep_roots(&folders);
        // Found anew below, without those of a folder no longer watched.
        if let Ok(mut in_cloud) = self.in_cloud.lock() {
            in_cloud.clear();
        }
        let mut system = self.system_watcher();
        let mut problems = Vec::new();
        for folder in &folders {
            let problem = access_problem(&folder.path);
            let reachable = problem.is_none();
            let watched = reachable && (!self.listens || watch(system.as_mut(), folder));
            problems.push((folder.id, problem.or((!watched).then_some(GONE))));
            if reachable && let Some(seen) = seen.get(&folder.id) {
                self.await_settling(unseen(folder, seen));
            }
        }
        self.note_problems(problems);
        if let Ok(mut kept) = self.system.lock() {
            *kept = system;
        }
    }

    /// What was seen of each folder, read in one short hold of the lock, so the walk of the disk runs without it.
    /// `None` while the archive is not open. A folder whose rows cannot be read is left out: counted as never seen,
    /// every file of it would be handed in again. Its new files still come by the reports of the system, the rest at
    /// the next reading of the folders.
    fn seen_of_each(&self, folders: &[Folder]) -> Option<HashMap<i64, HashMap<String, Stamp>>> {
        let guard = crate::archive::lock(&self.archive);
        let Opened::Ready(ready) = &*guard else {
            return None;
        };
        let mut each = HashMap::new();
        for folder in folders {
            match seen_of(ready.connection(), folder.id) {
                Ok(seen) => {
                    each.insert(folder.id, seen);
                }
                Err(_) => crate::log::problem(
                    "Die gesehenen Dateien eines Ordners ließen sich nicht lesen",
                ),
            }
        }
        Some(each)
    }

    fn keep_roots(&self, folders: &[Folder]) {
        if let Ok(mut roots) = self.roots.lock() {
            *roots = folders
                .iter()
                .filter_map(|folder| {
                    Some((
                        folder.path.clone(),
                        std::fs::canonicalize(&folder.path).ok()?,
                    ))
                })
                .collect();
        }
    }

    /// The watcher of the system that reports to this one, `None` in a test and where the system gives none.
    fn system_watcher(self: &Arc<Self>) -> Option<notify::RecommendedWatcher> {
        if !self.listens {
            return None;
        }
        let me = Arc::clone(self);
        notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event
                && (event.kind.is_create() || event.kind.is_modify())
            {
                me.reported(event.paths);
            }
        })
        .ok()
    }

    fn note_problems(&self, problems: Vec<(i64, Option<&'static str>)>) {
        if let Opened::Ready(ready) = &*crate::archive::lock(&self.archive) {
            for (folder, problem) in problems {
                // A problem that cannot be noted is found again at the next reading of the folders.
                let _ = set_problem(ready.connection(), folder, problem);
            }
        }
    }

    /// One round: the files whose size and time stood still since the last round go to the intake. Returns how many.
    pub fn tick(&self) -> usize {
        let settled = self.settled();
        if settled.is_empty() {
            return 0;
        }
        let folders = self.folders();
        let looked = self.look_at(settled, &folders);
        let mut taken = 0;
        // In portions, so a first reading of many files never holds the archive long. What could not be handed in
        // waits again, so a later round tries it and it is not forgotten until the folders are read again.
        let mut portions = looked.chunks(PORTION);
        while let Some(portion) = portions.next() {
            match self.hand_in(portion, &folders) {
                Portion::Handed(files) => taken += files,
                Portion::Lost => self.await_again(portion),
                Portion::ArchiveAway => {
                    self.await_again(portion);
                    portions.for_each(|rest| self.await_again(rest));
                    break;
                }
            }
            std::thread::sleep(BETWEEN_PORTIONS);
        }
        if taken > 0 {
            self.intake.wake();
        }
        taken
    }

    fn await_again(&self, portion: &[Looked]) {
        self.await_settling(portion.iter().map(|looked| looked.path.clone()));
    }

    /// Takes the files that stood still for `SETTLE` out of the waiting ones, and those that are gone with them. One
    /// the cloud took back from the disk meanwhile waits for its content again.
    fn settled(&self) -> Vec<PathBuf> {
        let (away, settled): (Vec<_>, Vec<_>) = self
            .standing_still()
            .into_iter()
            .partition(|path| self.cloud.holds(path));
        self.await_settling(away);
        settled
    }

    fn standing_still(&self) -> Vec<PathBuf> {
        let Ok(mut pending) = self.pending.lock() else {
            return Vec::new();
        };
        let mut settled = Vec::new();
        pending.retain(|path, waiting| {
            let now = stamp(path);
            if now.is_none() {
                return false;
            }
            if waiting.last == now && waiting.since.elapsed() >= SETTLE {
                settled.push(path.clone());
                return false;
            }
            if waiting.last != now {
                waiting.last = now;
                waiting.since = Instant::now();
            }
            true
        });
        settled
    }

    /// The files are looked at outside the lock: reading a PDF or asking the model takes time. A file of a type the
    /// archive does not read makes no job, the downloads keep their own choice.
    fn look_at(&self, settled: Vec<PathBuf>, folders: &[Folder]) -> Vec<Looked> {
        settled
            .into_iter()
            .map(|path| {
                let verdict = match folder_of(folders, &path) {
                    Some(folder) if folder.is_downloads => Some(crate::downloads::select(
                        self.pdfium,
                        self.model.as_deref(),
                        &path,
                    )),
                    _ if !readable(&path) => Some(Verdict {
                        take: false,
                        reason: OTHER_KIND.to_owned(),
                    }),
                    _ => None,
                };
                Looked { path, verdict }
            })
            .collect()
    }

    /// One transaction per portion: a commit per file would wait for the disk each time. The jobs are written with
    /// the marks, so a file marked as seen always has its job, also when the app ends before the last portion.
    fn hand_in(&self, portion: &[Looked], folders: &[Folder]) -> Portion {
        let guard = crate::archive::lock(&self.archive);
        let Opened::Ready(ready) = &*guard else {
            return Portion::ArchiveAway;
        };
        let Ok(tx) = crate::archive::atomic(ready.connection()) else {
            return Portion::ArchiveAway;
        };
        let noted = crate::changes::by_rule(&tx, Action::NoteFiles, "folder.seen", |tx| {
            note_seen(tx, portion, folders)
        });
        let Ok(taken) = noted else {
            crate::log::problem("Die gesehenen Dateien eines Ordners ließen sich nicht merken");
            return Portion::Lost;
        };
        if !taken.is_empty()
            && crate::intake::jobs::enqueue(&tx, &taken, Source::Folder, Timestamp::now()).is_err()
        {
            crate::log::problem("Dateien eines Ordners kamen nicht in den Eingang");
            return Portion::Lost;
        }
        if tx.commit().is_err() {
            crate::log::problem("Die gesehenen Dateien eines Ordners ließen sich nicht merken");
            return Portion::Lost;
        }
        Portion::Handed(taken.len())
    }
}

/// Whether the system now reports what changes in the folder.
fn watch(system: Option<&mut notify::RecommendedWatcher>, folder: &Folder) -> bool {
    use notify::Watcher as _;
    let mode = if folder.recursive {
        notify::RecursiveMode::Recursive
    } else {
        notify::RecursiveMode::NonRecursive
    };
    system.is_some_and(|system| system.watch(&folder.path, mode).is_ok())
}

/// Marks the files of a portion as seen, each with its verdict, and returns those that go to the intake. A file
/// handed in before and unchanged since is left out. An error leaves the transaction to be rolled back, so no file
/// gets its job without its mark.
fn note_seen(
    conn: &Connection,
    portion: &[Looked],
    folders: &[Folder],
) -> rusqlite::Result<Vec<PathBuf>> {
    let mut taken = Vec::new();
    for looked in portion {
        let Some(folder) = folder_of(folders, &looked.path) else {
            continue;
        };
        if !is_new_or_changed(conn, folder, &looked.path)? {
            continue;
        }
        let noted = Noted {
            reason: looked
                .verdict
                .as_ref()
                .map(|verdict| verdict.reason.as_str()),
            taken: looked.verdict.as_ref().is_none_or(|verdict| verdict.take),
        };
        mark_seen(conn, folder.id, &looked.path, Timestamp::now())?;
        note_verdict(conn, folder.id, &looked.path, &noted)?;
        if noted.taken {
            taken.push(looked.path.clone());
        }
    }
    Ok(taken)
}
