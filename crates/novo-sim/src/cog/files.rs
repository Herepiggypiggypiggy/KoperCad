//! Reading a model from a folder. The folder is the model's own: `program=`
//! may name a file inside it and nothing else. Symbolic links are refused on
//! the way, sizes are capped before anything is parsed, and what the disk
//! resolves to is checked against the folder again after the text check.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::model::{Cog, MAX_ST_BYTES};
use super::spec::{CogError, CogSpec, MAX_TOML_BYTES, err, validate_path};

/// Most model files one folder listing reads.
pub const MAX_LISTED: usize = 256;

/// A plain file name that ends in `.cog.toml`.
pub fn valid_file_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    name.len() <= 96
        && lower.len() > ".cog.toml".len()
        && lower.ends_with(".cog.toml")
        && !name.contains('/')
        && validate_path(&format!("{}.st", &name[..name.len() - ".cog.toml".len()])).is_ok()
}

/// Opens `path` as a plain file and proves the open handle is that file: not a link, not a second
/// name for another file (a hard link), and not swapped for something else between the check and
/// the read. The size and kind are taken from the handle, never from the path.
fn open_plain(path: &Path, what: &str) -> Result<File, CogError> {
    let bad = |e: std::io::Error| CogError(format!("{what}: cannot be read ({e})"));
    let before = std::fs::symlink_metadata(path).map_err(bad)?;
    if !before.file_type().is_file() {
        return err(format!("{what}: not a plain file"));
    }
    let file = File::open(path).map_err(bad)?;
    let held = file.metadata().map_err(bad)?;
    if !held.is_file() {
        return err(format!("{what}: not a plain file"));
    }
    // The path must still name what was opened (a swap for a link or another file shows here).
    let after = std::fs::symlink_metadata(path).map_err(bad)?;
    if !after.file_type().is_file() || !same_file(&held, &after) || !same_file(&held, &before) {
        return err(format!("{what}: changed while it was being read"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if held.nlink() > 1 {
            return err(format!("{what}: has more than one name (a hard link)"));
        }
    }
    #[cfg(windows)]
    {
        match link_count(&file) {
            Ok(1) => {}
            Ok(_) => return err(format!("{what}: has more than one name (a hard link)")),
            Err(e) => return err(format!("{what}: cannot be checked ({e})")),
        }
    }
    Ok(file)
}

/// How many names (directory entries) the open file has.
#[cfg(windows)]
#[allow(unsafe_code)]
fn link_count(file: &File) -> std::io::Result<u32> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION {
        dwFileAttributes: 0,
        ftCreationTime: zero,
        ftLastAccessTime: zero,
        ftLastWriteTime: zero,
        dwVolumeSerialNumber: 0,
        nFileSizeHigh: 0,
        nFileSizeLow: 0,
        nNumberOfLinks: 0,
        nFileIndexHigh: 0,
        nFileIndexLow: 0,
    };
    // SAFETY: the handle comes from a live `File` that outlives the call, and `info` is a valid,
    // writable BY_HANDLE_FILE_INFORMATION; the call only fills it in.
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle() as _, &mut info) };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(info.nNumberOfLinks)
    }
}

#[cfg(unix)]
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.dev() == b.dev() && a.ino() == b.ino()
}

/// Without file ids in the standard library, size and modification time have to agree.
#[cfg(not(unix))]
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    a.len() == b.len() && a.modified().ok() == b.modified().ok()
}

fn read_capped(path: &Path, cap: usize, what: &str) -> Result<String, CogError> {
    let file = open_plain(path, what)?;
    let len = file
        .metadata()
        .map_err(|e| CogError(format!("{what}: cannot be read ({e})")))?
        .len();
    if len > cap as u64 {
        return err(format!("{what}: over {cap} bytes"));
    }
    let mut bytes = Vec::new();
    file.take(cap as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| CogError(format!("{what}: cannot be read ({e})")))?;
    if bytes.len() > cap {
        return err(format!("{what}: over {cap} bytes"));
    }
    String::from_utf8(bytes).map_err(|_| CogError(format!("{what}: not UTF-8 text")))
}

/// The program file `relative` names inside `folder`, after every rule.
fn resolve(folder: &Path, relative: &str) -> Result<PathBuf, CogError> {
    validate_path(relative)?;
    let root = folder
        .canonicalize()
        .map_err(|e| CogError(format!("model folder: {e}")))?;
    let mut path = folder.to_path_buf();
    for part in relative.split('/') {
        path.push(part);
        // No link anywhere on the way: a link could lead out of the folder.
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_symlink() => {
                return err("program= goes through a symbolic link");
            }
            Ok(_) => {}
            Err(_) => return err(format!("program file `{relative}` was not found")),
        }
    }
    let real = path
        .canonicalize()
        .map_err(|e| CogError(format!("program file: {e}")))?;
    if !real.starts_with(&root) {
        return err("program= leaves the model's folder");
    }
    Ok(real)
}

/// Loads `folder/file` (a `.cog.toml` file) with its program.
pub fn load_cog(folder: &Path, file: &str) -> Result<Cog, CogError> {
    if !valid_file_name(file) {
        return err(format!("`{file}` is not a model file name"));
    }
    let toml = read_capped(&folder.join(file), MAX_TOML_BYTES, file)?;
    let spec = CogSpec::parse(&toml)?;
    let program = resolve(folder, &spec.program)?;
    let st = read_capped(&program, MAX_ST_BYTES, &spec.program)?;
    Cog::from_texts(file, &toml, &st)
}

/// Every `.cog.toml` cog of a folder, in name order: the model or why it
/// cannot be used. A missing folder lists nothing.
pub fn list_cogs(folder: &Path) -> Vec<(String, Result<Cog, CogError>)> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.to_ascii_lowercase().ends_with(".cog.toml"))
        .collect();
    names.sort();
    names.truncate(MAX_LISTED);
    names
        .into_iter()
        .map(|n| {
            let model = load_cog(folder, &n);
            (n, model)
        })
        .collect()
}
