//! Self-extracting payload: files appended to the installer executable.
//!
//! Layout: `<exe bytes><entries...><u64 payload offset LE><MAGIC>`.
//! Entry: `u32 path len, path (UTF-8, '/' separated), u32 mode, u64 len, data`.
//! No compression and no third-party archive crate on purpose.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"FRGBPAY1";

pub struct Entry {
    pub path: String,
    #[cfg_attr(windows, allow(dead_code))]
    pub mode: u32,
    pub offset: u64,
    pub len: u64,
}

/// Packs every file below `dir` behind a copy of `stub`, writing `out`.
pub fn pack(stub: &Path, dir: &Path, out: &Path) -> io::Result<usize> {
    let mut files = Vec::new();
    collect(dir, dir, &mut files)?;
    files.sort();
    let mut writer = io::BufWriter::new(File::create(out)?);
    let offset = io::copy(&mut File::open(stub)?, &mut writer)?;
    for rel in &files {
        let full = dir.join(rel);
        let meta = fs::metadata(&full)?;
        let name = rel.to_string_lossy().replace('\\', "/");
        writer.write_all(&(name.len() as u32).to_le_bytes())?;
        writer.write_all(name.as_bytes())?;
        writer.write_all(&mode_of(&meta).to_le_bytes())?;
        writer.write_all(&meta.len().to_le_bytes())?;
        io::copy(&mut File::open(&full)?, &mut writer)?;
    }
    writer.write_all(&offset.to_le_bytes())?;
    writer.write_all(MAGIC)?;
    writer.flush()?;
    drop(writer);
    set_executable(out)?;
    Ok(files.len())
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for item in fs::read_dir(dir)? {
        let path = item?.path();
        if path.is_dir() {
            collect(root, &path, out)?;
        } else if let Ok(rel) = path.strip_prefix(root) {
            out.push(rel.to_path_buf());
        }
    }
    Ok(())
}

#[cfg(unix)]
fn mode_of(meta: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o777
}
#[cfg(not(unix))]
fn mode_of(_meta: &fs::Metadata) -> u32 {
    0o755
}

#[cfg(unix)]
pub fn set_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}
#[cfg(not(unix))]
pub fn set_executable(_path: &Path) -> io::Result<()> {
    Ok(())
}

/// Reads the entry table of `exe`; `Ok(None)` when no payload is attached.
pub fn read_index(exe: &Path) -> io::Result<Option<Vec<Entry>>> {
    let mut file = File::open(exe)?;
    let size = file.metadata()?.len();
    if size < 16 {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(size - 16))?;
    let mut trailer = [0u8; 16];
    file.read_exact(&mut trailer)?;
    if &trailer[8..] != MAGIC {
        return Ok(None);
    }
    let mut pos = u64::from_le_bytes(trailer[..8].try_into().unwrap_or([0; 8]));
    let end = size - 16;
    let mut entries = Vec::new();
    let bad = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "beschädigtes Installationspaket",
        )
    };
    while pos < end {
        file.seek(SeekFrom::Start(pos))?;
        let mut u32b = [0u8; 4];
        file.read_exact(&mut u32b)?;
        let name_len = u32::from_le_bytes(u32b) as usize;
        if name_len > 4096 {
            return Err(bad());
        }
        let mut name = vec![0u8; name_len];
        file.read_exact(&mut name)?;
        file.read_exact(&mut u32b)?;
        let mode = u32::from_le_bytes(u32b);
        let mut u64b = [0u8; 8];
        file.read_exact(&mut u64b)?;
        let len = u64::from_le_bytes(u64b);
        let path = String::from_utf8(name).map_err(|_| bad())?;
        if path.split('/').any(|part| part == ".." || part.is_empty())
            || path.starts_with('/')
            || path.contains(':')
        {
            return Err(bad());
        }
        let offset = pos + 4 + name_len as u64 + 4 + 8;
        pos = offset.checked_add(len).ok_or_else(bad)?;
        if pos > end {
            return Err(bad());
        }
        entries.push(Entry {
            path,
            mode,
            offset,
            len,
        });
    }
    Ok(Some(entries))
}

/// Extracts one entry from `exe` to `dest`.
pub fn extract(exe: &Path, entry: &Entry, dest: &Path) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = File::open(exe)?;
    file.seek(SeekFrom::Start(entry.offset))?;
    // Write next to the target first so a running old binary is not half-overwritten.
    let tmp = dest.with_extension("frgb-new");
    {
        let mut out = File::create(&tmp)?;
        io::copy(&mut (&mut file).take(entry.len), &mut out)?;
        out.flush()?;
    }
    if dest.exists() {
        fs::remove_file(dest)?;
    }
    fs::rename(&tmp, dest)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dest, fs::Permissions::from_mode(entry.mode & 0o777))?;
    }
    Ok(())
}
