//! Reading a directory into a panel listing.

#[cfg(any(not(windows), test))]
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::entry::{self, EntryKind, FileEntry};
use crate::sort::{sort_entries, SortSpec};

/// Which items with the hidden/system attributes a panel shows. Like
/// Explorer, an item that is both hidden and system needs both enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visibility {
    pub hidden: bool,
    pub system: bool,
}

impl Visibility {
    pub const ALL: Visibility = Visibility { hidden: true, system: true };

    /// Whether a panel shows `e`.
    pub fn shows(self, e: &FileEntry) -> bool {
        (self.hidden || e.attrs & entry::ATTR_HIDDEN == 0) && (self.system || e.attrs & entry::ATTR_SYSTEM == 0)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Listing {
    pub path: PathBuf,
    pub entries: Vec<FileEntry>,
    /// Number of entries that could not be stat'ed (still listed, with zero size).
    pub unreadable: usize,
}

// on Windows the listing has the attributes already (find_files); the
// test comparing it with std's listing builds entries this way
#[cfg(all(windows, test))]
fn attrs_of(md: &fs::Metadata, _name: &std::ffi::OsStr) -> u32 {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes()
}

/// Outside Windows: attributes made up from the metadata and the name
/// (a leading dot hides a file).
#[cfg(not(windows))]
fn attrs_of(md: &fs::Metadata, name: &std::ffi::OsStr) -> u32 {
    let mut a = 0;
    if md.is_dir() {
        a |= entry::ATTR_DIRECTORY;
    }
    if md.permissions().readonly() {
        a |= entry::ATTR_READONLY;
    }
    if md.file_type().is_symlink() {
        a |= entry::ATTR_REPARSE_POINT;
    }
    if name.as_encoded_bytes().first() == Some(&b'.') {
        a |= entry::ATTR_HIDDEN;
    }
    a
}

/// An entry from std's metadata (the listing outside Windows).
#[cfg(any(not(windows), test))]
fn from_metadata(path: PathBuf, md: &fs::Metadata) -> FileEntry {
    let attrs = attrs_of(md, path.file_name().unwrap_or_default());
    let is_dir = attrs & entry::ATTR_DIRECTORY != 0 || (md.file_type().is_symlink() && path.is_dir());
    let kind = if is_dir { EntryKind::Dir } else { EntryKind::File };
    let size = if is_dir { 0 } else { md.len() };
    FileEntry::new(path, kind, size, md.modified().ok(), attrs)
}

/// Make `p` absolute without resolving symlinks or adding a `\\?\` prefix.
pub fn absolute(p: &Path) -> PathBuf {
    // a folder called `dir.` is read as such, not as `dir` (what Windows
    // makes of it), when it is there
    if let std::borrow::Cow::Owned(e) = crate::fileops::exact(p) {
        if std::fs::symlink_metadata(&e).is_ok() {
            return p.components().collect();
        }
    }
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Read a folder (or a UNC server's shares) into a sorted listing with
/// `..` first, leaving out what `vis` hides.
pub fn read_dir(path: &Path, vis: Visibility, sort: SortSpec) -> io::Result<Listing> {
    // `\\server` is not a directory: list its shares instead
    if let Some(server) = crate::location::unc_server(path) {
        let mut entries = crate::location::share_entries(&server, vis.hidden)?;
        sort_entries(&mut entries, sort);
        return Ok(Listing { path: crate::location::server_path(&server), entries, unreadable: 0 });
    }
    let path = absolute(path);
    let mut entries = Vec::new();
    // only counted where entries are read one by one (not on Windows)
    #[allow(unused_mut)]
    let mut unreadable = 0;
    if let Some((parent, _)) = crate::location::parent_of(&path) {
        entries.push(FileEntry::up_dir(parent));
    }
    #[cfg(windows)]
    for e in find_files(&path)? {
        if vis.shows(&e) {
            entries.push(e);
        }
    }
    #[cfg(not(windows))]
    for de in fs::read_dir(&path)? {
        let de = match de {
            Ok(de) => de,
            Err(_) => {
                unreadable += 1;
                continue;
            }
        };
        let e = match de.metadata() {
            Ok(md) => from_metadata(de.path(), &md),
            Err(_) => {
                unreadable += 1;
                FileEntry::new(de.path(), EntryKind::File, 0, None, 0)
            }
        };
        if e.kind != EntryKind::UpDir && !vis.shows(&e) {
            continue;
        }
        entries.push(e);
    }
    sort_entries(&mut entries, sort);
    Ok(Listing { path, entries, unreadable })
}

/// The items of the folder `dir`, read with `FindFirstFileExW` asking for
/// large batches (`FIND_FIRST_EX_LARGE_FETCH`, as `cmd`'s `dir` does). On a
/// network share that means a few round trips instead of one per small
/// batch: about three times faster on a large folder than `fs::read_dir`.
/// Name, size, date and attributes all come with the listing.
#[cfg(windows)]
fn find_files(dir: &Path) -> io::Result<Vec<FileEntry>> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::time::{Duration, UNIX_EPOCH};
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW, FIND_FIRST_EX_LARGE_FETCH, WIN32_FIND_DATAW,
    };

    // the verbatim form lifts the 260-character limit
    let s = dir.as_os_str().to_string_lossy();
    let verbatim = if s.starts_with(r"\\?\") {
        dir.as_os_str().to_owned()
    } else if let Some(unc) = s.strip_prefix(r"\\") {
        std::ffi::OsString::from(format!(r"\\?\UNC\{unc}"))
    } else {
        let mut v = std::ffi::OsString::from(r"\\?\");
        v.push(dir.as_os_str());
        v
    };
    let mut pattern: Vec<u16> = verbatim.encode_wide().collect();
    if pattern.last() != Some(&(b'\\' as u16)) {
        pattern.push(b'\\' as u16);
    }
    pattern.extend([b'*' as u16, 0]);

    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let h = unsafe {
        FindFirstFileExW(pattern.as_ptr(), FindExInfoBasic, (&mut data as *mut WIN32_FIND_DATAW).cast(), FindExSearchNameMatch, std::ptr::null(), FIND_FIRST_EX_LARGE_FETCH)
    };
    if h == INVALID_HANDLE_VALUE {
        return match unsafe { GetLastError() } {
            ERROR_FILE_NOT_FOUND => Ok(Vec::new()), // an empty drive root
            code => Err(io::Error::from_raw_os_error(code as i32)),
        };
    }
    let mut out = Vec::new();
    loop {
        let len = data.cFileName.iter().position(|&c| c == 0).unwrap_or(data.cFileName.len());
        let name = std::ffi::OsString::from_wide(&data.cFileName[..len]);
        if name != "." && name != ".." {
            let attrs = data.dwFileAttributes;
            let path = dir.join(&name);
            // a link to a folder is shown as a folder, as Salamander does
            const REPARSE: u32 = 0x400;
            let is_dir = attrs & entry::ATTR_DIRECTORY != 0 || (attrs & REPARSE != 0 && path.is_dir());
            let size = if is_dir { 0 } else { (u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow) };
            let ft = (u64::from(data.ftLastWriteTime.dwHighDateTime) << 32) | u64::from(data.ftLastWriteTime.dwLowDateTime);
            // FILETIME counts 100 ns from 1601
            let modified = ft.checked_sub(116_444_736_000_000_000).map(|t| UNIX_EPOCH + Duration::from_nanos(t * 100));
            out.push(FileEntry::new(path, if is_dir { EntryKind::Dir } else { EntryKind::File }, size, modified, attrs));
        }
        if unsafe { FindNextFileW(h, &mut data) } == 0 {
            let code = unsafe { GetLastError() };
            unsafe { FindClose(h) };
            return if code == ERROR_NO_MORE_FILES { Ok(out) } else { Err(io::Error::from_raw_os_error(code as i32)) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder `dir.` beside `dir` shows its own items.
    #[cfg(windows)]
    #[test]
    fn odd_folder_lists_its_own_items() {
        let t = tempfile::tempdir().unwrap();
        for d in ["dir", "dir."] {
            let real = PathBuf::from(format!(r"\\?\{}\{d}", t.path().display()));
            fs::create_dir(&real).unwrap();
            fs::write(real.join(format!("in {d}x")), "").unwrap();
            let l = read_dir(&t.path().join(d), Visibility::ALL, SortSpec::default()).unwrap();
            assert_eq!(l.path, t.path().join(d));
            assert_eq!(l.entries.last().unwrap().name, format!("in {d}x"));
            fs::remove_dir_all(&real).unwrap();
        }
        // typed with a dot, but no such folder there: as Windows reads it
        fs::create_dir(t.path().join("plain")).unwrap();
        assert_eq!(absolute(&t.path().join("plain.")).file_name().unwrap(), "plain");
    }

    /// The fast Windows listing reports what `fs::read_dir` and
    /// `fs::metadata` do, for Unicode names, folders and long paths.
    #[cfg(windows)]
    #[test]
    fn large_fetch_listing_matches_std() {
        let t = tempfile::tempdir().unwrap();
        let deep = t.path().join("a".repeat(120)).join("b".repeat(120)).join("složka 日本 🦎");
        fs::create_dir_all(deep.join("podsložka")).unwrap();
        fs::write(deep.join("soubor 🦎.txt"), vec![1u8; 12345]).unwrap();
        fs::write(deep.join(".skrytý"), "x").unwrap();
        assert!(deep.as_os_str().len() > 260, "a long path");
        let mut ours: Vec<(String, EntryKind, u64, Option<std::time::SystemTime>, u32)> =
            find_files(&deep).unwrap().into_iter().map(|e| (e.name.clone(), e.kind, e.size, e.modified, e.attrs)).collect();
        ours.sort_by(|a, b| a.0.cmp(&b.0));
        let mut std_list: Vec<(String, EntryKind, u64, Option<std::time::SystemTime>, u32)> = fs::read_dir(&deep)
            .unwrap()
            .map(|d| {
                let d = d.unwrap();
                let e = from_metadata(d.path(), &d.metadata().unwrap());
                (e.name.clone(), e.kind, e.size, e.modified, e.attrs)
            })
            .collect();
        std_list.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(ours, std_list);
        assert_eq!(ours.len(), 3);
        assert!(find_files(&t.path().join("chybí")).is_err());
    }

    #[test]
    fn lists_unicode_and_long_names() {
        let dir = tempfile::tempdir().unwrap();
        let names = ["日本語.txt", "Ελληνικά.md", "emoji 🦎.rs", "čeština-ěščřžýáíé.doc", "عربي.txt"];
        for n in names {
            fs::write(dir.path().join(n), n.as_bytes()).unwrap();
        }
        // a path well beyond the old MAX_PATH (260) limit
        let mut deep = dir.path().to_path_buf();
        for i in 0..12 {
            deep.push(format!("hluboký-adresář-číslo-{i:02}-ñandú-🦎"));
        }
        fs::create_dir_all(&deep).unwrap();
        assert!(deep.as_os_str().len() > 300);
        fs::write(deep.join("konec.txt"), b"ok").unwrap();

        let l = read_dir(dir.path(), Visibility::ALL, SortSpec::default()).unwrap();
        for n in names {
            let e = l.entries.iter().find(|e| e.name == n).expect(n);
            assert_eq!(fs::read(&e.path).unwrap(), n.as_bytes());
            assert!(!e.name_lossy);
        }
        let l = read_dir(&deep, Visibility::ALL, SortSpec::default()).unwrap();
        assert_eq!(l.entries[0].kind, EntryKind::UpDir);
        assert_eq!(l.entries[1].name, "konec.txt");
        assert_eq!(l.entries[1].size, 2);
    }

    #[cfg(windows)]
    #[test]
    fn hidden_and_system_are_separate() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        // FILE_ATTRIBUTE_HIDDEN = 2, FILE_ATTRIBUTE_SYSTEM = 4
        for (name, attrs) in [("plain.txt", 0x80), ("hidden.txt", 2), ("system.txt", 4), ("both.txt", 6)] {
            fs::OpenOptions::new().write(true).create(true).attributes(attrs).open(dir.path().join(name)).unwrap();
        }
        let names = |vis| {
            let mut v: Vec<String> = read_dir(dir.path(), vis, SortSpec::default()).unwrap().entries.into_iter().skip(1).map(|e| e.name).collect();
            v.sort();
            v
        };
        assert_eq!(names(Visibility::ALL), ["both.txt", "hidden.txt", "plain.txt", "system.txt"]);
        assert_eq!(names(Visibility { hidden: true, system: false }), ["hidden.txt", "plain.txt"]);
        assert_eq!(names(Visibility { hidden: false, system: true }), ["plain.txt", "system.txt"]);
        assert_eq!(names(Visibility { hidden: false, system: false }), ["plain.txt"]);
    }
}
