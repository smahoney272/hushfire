//! Reads a game pack's files from a folder or a zip, for the pack compiler.
//!
//! [`read`] gives a pack's files by path within the pack, as `hushfire_games::pack::compile_files`
//! and `hushfire_games::catalog::Catalog::install` take them. It keeps to the compiler's
//! [`Limits`] while it reads, so a huge folder, or a small zip that unpacks to a huge one, is
//! refused before it fills the memory. Nothing is ever unpacked to disk.
//!
//! What the files say is the compiler's to check, their names included. Reading is apart from
//! compiling because the crates that compile and play packs do no I/O.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Seek, Write};
use std::path::{Path, PathBuf};

pub use hushfire_schema::compile::Limits;
use thiserror::Error;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// A pack's files, by path within the pack, with `/` between folders.
pub type PackFiles = BTreeMap<String, Vec<u8>>;

/// Why a pack's files couldn't be read.
#[derive(Debug, Error)]
pub enum ReadError {
    /// A file or folder couldn't be read.
    #[error("{} can't be read: {error}", path.display())]
    Io {
        /// Which.
        path: PathBuf,
        /// What went wrong.
        error: io::Error,
    },
    /// The file isn't a zip, or it's damaged or uses something packs don't, such as a password.
    #[error("the zip can't be read: {0}")]
    Zip(#[from] ZipError),
    /// A file's name isn't UTF-8.
    #[error("{} has a name that isn't UTF-8", .0.display())]
    Name(PathBuf),
    /// A link, which could lead outside the pack.
    #[error("{0} is a link, and a pack holds only files and folders")]
    Link(String),
    /// Two files in the zip end up with the same path.
    #[error("the zip holds {0} twice")]
    Twice(String),
    /// There are more files than a pack may hold.
    #[error("the pack holds more than {0} files")]
    TooMany(usize),
    /// The files are larger than a pack may be.
    #[error("the pack is larger than {0} bytes")]
    TooLarge(usize),
}

/// Reads the pack at `path`: a folder, or else a zip.
///
/// # Errors
///
/// Returns a [`ReadError`] if it can't be read, or holds more than `limits` allow.
pub fn read(path: &Path, limits: &Limits) -> Result<PackFiles, ReadError> {
    let found = fs::metadata(path).map_err(at(path))?;
    if found.is_dir() {
        return read_folder(path, limits);
    }
    // The zip's own list of files is read whole, so the zip can't be much larger than a pack.
    let most = limits.max_pack_bytes.saturating_mul(2);
    if usize::try_from(found.len()).map_or(true, |size| size > most) {
        return Err(ReadError::TooLarge(limits.max_pack_bytes));
    }
    read_zip(File::open(path).map_err(at(path))?, limits)
}

/// Reads a pack from its folder.
fn read_folder(folder: &Path, limits: &Limits) -> Result<PackFiles, ReadError> {
    let mut reading = Reading::new(limits);
    // The folders still to read, each with its path within the pack.
    let mut folders = vec![(folder.to_owned(), String::new())];
    while let Some((folder, within)) = folders.pop() {
        for entry in fs::read_dir(&folder).map_err(at(&folder))? {
            let entry = entry.map_err(at(&folder))?;
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_str().ok_or_else(|| ReadError::Name(path.clone()))?;
            let inside = format!("{within}{name}");
            if is_clutter(name) {
                continue;
            }
            // The entry's own kind, which doesn't follow links.
            let kind = entry.file_type().map_err(at(&path))?;
            if kind.is_symlink() {
                return Err(ReadError::Link(inside));
            } else if kind.is_dir() {
                folders.push((path, format!("{inside}/")));
            } else {
                let mut file = File::open(&path).map_err(at(&path))?;
                let bytes = reading.next(&mut file)?.map_err(at(&path))?;
                reading.files.insert(inside, bytes);
            }
        }
    }
    Ok(reading.files)
}

/// Reads a pack from a zip of its folder, or of what's in it.
///
/// # Errors
///
/// Returns a [`ReadError`] if it can't be read, or holds more than `limits` allow.
pub fn read_zip(zip: impl Read + Seek, limits: &Limits) -> Result<PackFiles, ReadError> {
    let mut zip = ZipArchive::new(zip)?;
    let mut reading = Reading::new(limits);
    for index in 0..zip.len() {
        let mut file = zip.by_index(index)?;
        let name = file.name()?.into_owned();
        if file.is_dir() || name.split('/').any(is_clutter) {
            continue;
        }
        if file.is_symlink() {
            return Err(ReadError::Link(name));
        }
        let bytes = reading.next(&mut file)?.map_err(ZipError::Io)?;
        if reading.files.insert(name.clone(), bytes).is_some() {
            return Err(ReadError::Twice(name));
        }
    }
    Ok(without_outer_folder(reading.files))
}

/// Writes a pack's files as a zip, which [`read_zip`] reads back the same. The same files always give the same zip.
///
/// # Errors
///
/// Returns a [`ZipError`] if a file's path is too long for a zip.
pub fn write_zip(files: &PackFiles) -> Result<Vec<u8>, ZipError> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (path, bytes) in files {
        zip.start_file(path, SimpleFileOptions::default())?;
        zip.write_all(bytes).map_err(ZipError::Io)?;
    }
    Ok(zip.finish()?.into_inner())
}

/// What's been read so far, and how much more may be.
struct Reading {
    files: PackFiles,
    limits: Limits,
    left: usize,
}

impl Reading {
    fn new(limits: &Limits) -> Self {
        Self {
            files: PackFiles::new(),
            limits: *limits,
            left: limits.max_pack_bytes,
        }
    }

    /// Reads the next file, if the pack may hold it. The size a zip claims isn't trusted: reading
    /// stops one byte past what's left.
    fn next(&mut self, file: &mut impl Read) -> Result<io::Result<Vec<u8>>, ReadError> {
        if self.files.len() >= self.limits.max_files {
            return Err(ReadError::TooMany(self.limits.max_files));
        }
        let mut bytes = Vec::new();
        let most = u64::try_from(self.left)
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        if let Err(error) = file.take(most).read_to_end(&mut bytes) {
            return Ok(Err(error));
        }
        self.left = self
            .left
            .checked_sub(bytes.len())
            .ok_or(ReadError::TooLarge(self.limits.max_pack_bytes))?;
        Ok(Ok(bytes))
    }
}

/// Files that systems, editors and archivers add, such as `.DS_Store`, `.git` and `__MACOSX`,
/// which the compiler leaves out too.
fn is_clutter(name: &str) -> bool {
    name.starts_with('.') && name != "." && name != ".." || name == "__MACOSX"
}

/// The files without the one folder they're all in, if they are: what zipping a pack's folder,
/// rather than what's in it, gives.
fn without_outer_folder(files: PackFiles) -> PackFiles {
    let outer = files
        .keys()
        .next()
        .and_then(|path| path.split_once('/'))
        .map(|(folder, _)| format!("{folder}/"));
    let Some(outer) = outer.filter(|outer| files.keys().all(|path| path.starts_with(outer))) else {
        return files;
    };
    let inside = |path: String| {
        path.strip_prefix(&outer)
            .map_or(path.clone(), str::to_owned)
    };
    files
        .into_iter()
        .map(|(path, bytes)| (inside(path), bytes))
        .collect()
}

fn at(path: &Path) -> impl FnOnce(io::Error) -> ReadError {
    let path = path.to_owned();
    move |error| ReadError::Io { path, error }
}
