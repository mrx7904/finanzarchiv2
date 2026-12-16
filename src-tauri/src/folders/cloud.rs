//! Files a cloud keeps away from the disk: iCloud Drive leaves a "dataless" placeholder, OneDrive one to "recall on
//! data access". The size and the time of change are those of the file, its content is not there to read.

use std::path::Path;

/// The cloud as the watcher needs it, played in the tests: no test can make a placeholder of the system.
pub trait Cloud: Send + Sync {
    /// Whether the content of the file is not on the disk.
    fn holds(&self, path: &Path) -> bool;
    /// Asks for the content. It may come later: the file is on the disk once `holds` says no.
    fn ask_for(&self, path: &Path) -> std::io::Result<()>;
}

pub struct SystemCloud;

impl Cloud for SystemCloud {
    fn holds(&self, path: &Path) -> bool {
        std::fs::metadata(path).is_ok_and(|meta| is_placeholder(&meta))
    }

    /// iCloud is asked and answers at once. Reading the file would wait for the download, and after a connection that
    /// broke it waited without end.
    #[cfg(target_os = "macos")]
    fn ask_for(&self, path: &Path) -> std::io::Result<()> {
        use objc2_foundation::{NSFileManager, NSURL};
        let url = NSURL::from_file_path(path).ok_or(std::io::ErrorKind::InvalidInput)?;
        NSFileManager::defaultManager()
            .startDownloadingUbiquitousItemAtURL_error(&url)
            .map_err(|_| std::io::ErrorKind::Other.into())
    }

    /// Reading a placeholder makes the system fetch it.
    #[cfg(not(target_os = "macos"))]
    fn ask_for(&self, path: &Path) -> std::io::Result<()> {
        std::io::copy(&mut std::fs::File::open(path)?, &mut std::io::sink()).map(|_| ())
    }
}

#[cfg(target_os = "macos")]
fn is_placeholder(meta: &std::fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt as _;
    const SF_DATALESS: u32 = 0x4000_0000;
    meta.st_flags() & SF_DATALESS != 0
}

#[cfg(windows)]
fn is_placeholder(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    meta.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}

#[cfg(not(any(target_os = "macos", windows)))]
fn is_placeholder(_: &std::fs::Metadata) -> bool {
    false
}

/// Whether a placeholder is worth its download, by its ending. The type of a file is told by its first bytes, which a
/// placeholder does not have, and a film in a watched folder is not to be downloaded to find out.
pub fn worth_fetching(path: &Path) -> bool {
    path.extension()
        .and_then(|ending| ending.to_str())
        .is_some_and(|ending| {
            crate::documents::EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(ending))
        })
}
