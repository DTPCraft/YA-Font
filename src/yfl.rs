//! YA! Font's library file, `.yfl` ("YA! Font Library", asked for on 2026-12-28): a whole library
//! in one file, so every system shows it as a YA! Font document, with its own icon, that opens in
//! YA! Font (Linux and Windows showed the earlier `.fcl` libraries, which are folders, as folders).
//!
//! It is a ZIP archive holding `library.json` (format, version, name, when it was made) and the
//! fonts, each in a folder named after the first letter of its family (`A/`, `B/`, … `0-9/`, `#/`),
//! as in a `.fcl`. The fonts are stored as they are (fonts are compressed already), so YA! Font
//! reads them in place, straight from the file, without unpacking anything.
//!
//! - Inside YA! Font a font in a library has a path that goes on through the file:
//!   `~/YA! Font/Clients.yfl/A/Arial.ttf` (`split`, `member_path`).
//! - Fonts added are written at the end of the file and a new table of contents after them; a font
//!   deleted only leaves the table of contents (its bytes stay as unused room). The file is never
//!   rewritten or replaced while its fonts are read (Windows can't replace a file in use). When at
//!   least a third of a file is unused room, YA! Font writes it again without it when it starts,
//!   before it reads any font (`compact_if_worth_it`).
//! - The last complete table of contents counts: if writing stops halfway (a crash, a full disk),
//!   the library is as it was before.
//! - A font switched on is written out to YA! Font's data folder first (`materialize`): the systems
//!   only take fonts that are files of their own.
//! - A `.fcl` folder becomes a `.yfl` with `from_folder`.

use memmap2::{Mmap, MmapOptions};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The library file's extension.
pub const EXT: &str = "yfl";

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const END64: u32 = 0x0606_4b50;
const LOCATOR64: u32 = 0x0706_4b50;
/// UTF-8 names.
const FLAGS: u16 = 0x0800;

/// One file in a library.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Its path inside the library, with `/` (`A/Arial.ttf`).
    pub name: String,
    /// Where its local header starts and where its bytes start.
    pub header_offset: u64,
    pub data_offset: u64,
    /// Its size as stored and as it is (the same when stored, as YA! Font stores everything).
    pub stored_size: u64,
    pub size: u64,
    pub crc: u32,
    /// 0 = stored; 8 = deflated (a library zipped by another program).
    pub method: u16,
    pub time: u16,
    pub date: u16,
}

/// A library's table of contents.
#[derive(Debug, Default)]
pub struct Index {
    pub entries: Vec<Entry>,
    by_name: HashMap<String, usize>,
    /// How long the file is, and how many of its bytes are the files it lists.
    pub file_len: u64,
    pub live: u64,
}

impl Index {
    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.by_name.get(&name.to_lowercase()).map(|&i| &self.entries[i])
    }
}

fn has_ext(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(EXT))
}

/// Whether `p` is a YA! Font library file.
pub fn is_yfl(p: &Path) -> bool {
    has_ext(p) && p.is_file()
}

/// For a path through a library file (`…/Clients.yfl/A/Arial.ttf`): the library and the font's
/// place in it (`A/Arial.ttf`).
pub fn split(path: &Path) -> Option<(PathBuf, String)> {
    // Most paths have nothing to do with a library: no need to ask the disk about them.
    if !path.to_string_lossy().to_lowercase().contains(".yfl") {
        return None;
    }
    let mut a = path.parent();
    while let Some(dir) = a {
        if has_ext(dir) && dir.is_file() {
            let rest = path.strip_prefix(dir).ok()?;
            let member: Vec<String> = rest.iter().map(|c| c.to_string_lossy().to_string()).collect();
            return (!member.is_empty()).then(|| (dir.to_path_buf(), member.join("/")));
        }
        a = dir.parent();
    }
    None
}

/// The path of a font inside a library, as YA! Font names it.
pub fn member_path(library: &Path, member: &str) -> PathBuf {
    let mut p = library.to_path_buf();
    for part in member.split('/').filter(|s| !s.is_empty()) {
        p.push(part);
    }
    p
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3], b[i + 4], b[i + 5], b[i + 6], b[i + 7]])
}

fn bad(what: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, format!("not a YA! Font library: {what}"))
}

/// Where the table of contents is (offset, size, how many files), from the end record at `at`;
/// None when the record there isn't a whole one.
fn directory_at(b: &[u8], at: usize) -> Option<(u64, u64, u64)> {
    if at + 22 > b.len() || u32_at(b, at) != END {
        return None;
    }
    let (mut count, mut size, mut offset) = (u16_at(b, at + 10) as u64, u32_at(b, at + 12) as u64, u32_at(b, at + 16) as u64);
    let mut end_of_dir = at as u64;
    if count == 0xFFFF || size == 0xFFFF_FFFF || offset == 0xFFFF_FFFF {
        // ZIP64: the locator just before, and the record it points to.
        if at < 20 || u32_at(b, at - 20) != LOCATOR64 {
            return None;
        }
        let rec = u64_at(b, at - 20 + 8) as usize;
        if rec + 56 > b.len() || u32_at(b, rec) != END64 {
            return None;
        }
        count = u64_at(b, rec + 32);
        size = u64_at(b, rec + 40);
        offset = u64_at(b, rec + 48);
        end_of_dir = rec as u64;
    }
    // The directory ends where the end record (or the ZIP64 one) starts.
    if offset.checked_add(size)? != end_of_dir {
        return None;
    }
    if count > 0 && (offset as usize + 4 > b.len() || u32_at(b, offset as usize) != CENTRAL) {
        return None;
    }
    Some((offset, size, count))
}

/// Reads a library's table of contents: the last complete one in the file.
fn read_index(bytes: &[u8]) -> std::io::Result<Index> {
    let len = bytes.len();
    if len < 22 {
        return Err(bad("too short"));
    }
    // Usually the end record is the file's last 22 bytes; after an interrupted write it is
    // further back, so the file is searched backwards for the last whole one.
    let mut found = directory_at(bytes, len - 22).map(|d| (len - 22, d));
    if found.is_none() {
        let mut i = len - 22;
        while i > 0 {
            i -= 1;
            if bytes[i] == 0x50 && u32_at(bytes, i) == END {
                if let Some(d) = directory_at(bytes, i) {
                    found = Some((i, d));
                    break;
                }
            }
        }
    }
    let Some((_, (offset, size, count))) = found else { return Err(bad("no table of contents")) };
    let (mut p, end) = (offset as usize, (offset + size) as usize);
    let mut index = Index { file_len: len as u64, ..Default::default() };
    while p + 46 <= end && index.entries.len() < count as usize {
        if u32_at(bytes, p) != CENTRAL {
            return Err(bad("broken table of contents"));
        }
        let method = u16_at(bytes, p + 10);
        let (time, date, crc) = (u16_at(bytes, p + 12), u16_at(bytes, p + 14), u32_at(bytes, p + 16));
        let (mut stored_size, mut size, mut header_offset) = (u32_at(bytes, p + 20) as u64, u32_at(bytes, p + 24) as u64, u32_at(bytes, p + 42) as u64);
        let (n, e, c) = (u16_at(bytes, p + 28) as usize, u16_at(bytes, p + 30) as usize, u16_at(bytes, p + 32) as usize);
        if p + 46 + n + e + c > end {
            return Err(bad("broken table of contents"));
        }
        let name = String::from_utf8_lossy(&bytes[p + 46..p + 46 + n]).to_string();
        // ZIP64 sizes and offset, in that order, for the fields that didn't fit.
        let mut x = p + 46 + n;
        let extra_end = x + e;
        while x + 4 <= extra_end {
            let (id, l) = (u16_at(bytes, x), u16_at(bytes, x + 2) as usize);
            if id == 0x0001 {
                let mut q = x + 4;
                for field in [&mut size, &mut stored_size, &mut header_offset] {
                    if *field == 0xFFFF_FFFF && q + 8 <= x + 4 + l {
                        *field = u64_at(bytes, q);
                        q += 8;
                    }
                }
            }
            x += 4 + l;
        }
        p += 46 + n + e + c;
        let h = header_offset as usize;
        if h + 30 > len || u32_at(bytes, h) != LOCAL {
            return Err(bad("a file's header is missing"));
        }
        let data_offset = header_offset + 30 + u16_at(bytes, h + 26) as u64 + u16_at(bytes, h + 28) as u64;
        if data_offset + stored_size > len as u64 {
            return Err(bad("a file is cut short"));
        }
        if name.ends_with('/') {
            continue;
        }
        index.live += data_offset - header_offset + stored_size;
        index.by_name.insert(name.to_lowercase(), index.entries.len());
        index.entries.push(Entry { name, header_offset, data_offset, stored_size, size, crc, method, time, date });
    }
    Ok(index)
}

type Cached = (u64, Option<std::time::SystemTime>, Arc<Index>);

fn cache() -> &'static Mutex<HashMap<PathBuf, Cached>> {
    static C: std::sync::OnceLock<Mutex<HashMap<PathBuf, Cached>>> = std::sync::OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// A library's table of contents (read again only when the file changed).
pub fn index(library: &Path) -> std::io::Result<Arc<Index>> {
    let meta = std::fs::metadata(library)?;
    let (len, time) = (meta.len(), meta.modified().ok());
    if let Some((l, t, ix)) = cache().lock().unwrap().get(library) {
        if *l == len && *t == time {
            return Ok(ix.clone());
        }
    }
    let file = File::open(library)?;
    let map = unsafe { Mmap::map(&file)? };
    let ix = Arc::new(read_index(&map)?);
    cache().lock().unwrap().insert(library.to_path_buf(), (len, time, ix.clone()));
    Ok(ix)
}

fn forget(library: &Path) {
    cache().lock().unwrap().remove(library);
}

fn is_font_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".ttf", ".otf", ".ttc", ".otc"].iter().any(|e| lower.ends_with(e))
}

/// The fonts in a library, as paths through it, in name order.
pub fn list(library: &Path) -> Vec<PathBuf> {
    let Ok(ix) = index(library) else { return Vec::new() };
    let mut names: Vec<&str> = ix.entries.iter().map(|e| e.name.as_str()).filter(|n| is_font_name(n)).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.into_iter().map(|n| member_path(library, n)).collect()
}

/// A font's bytes, mapped from its own file or from inside its library (no copy).
pub fn map(path: &Path) -> std::io::Result<Mmap> {
    let Some((library, member)) = split(path) else {
        let f = File::open(path)?;
        return unsafe { Mmap::map(&f) };
    };
    let ix = index(&library)?;
    let e = ix.get(&member).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, format!("{member} is not in the library")))?;
    if e.size == 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "empty font"));
    }
    if e.method == 0 {
        let f = File::open(&library)?;
        return unsafe { MmapOptions::new().offset(e.data_offset).len(e.stored_size as usize).map(&f) };
    }
    // Compressed by another program: unpacked once into the cache, and read from there.
    let out = crate::paths::cache_dir().join("Libraries").join(folder_key(&library)).join(member_rel(&member));
    if std::fs::metadata(&out).map(|m| m.len()).ok() != Some(e.size) {
        let mut z = zip::ZipArchive::new(File::open(&library)?).map_err(|err| std::io::Error::other(err.to_string()))?;
        let mut inner = z.by_name(&e.name).map_err(|err| std::io::Error::other(err.to_string()))?;
        let mut bytes = Vec::with_capacity(e.size as usize);
        inner.read_to_end(&mut bytes)?;
        write_whole(&out, &bytes)?;
    }
    let f = File::open(&out)?;
    unsafe { Mmap::map(&f) }
}

/// A font's size in bytes (its own file, or inside its library).
pub fn size(path: &Path) -> Option<u64> {
    match split(path) {
        Some((library, member)) => index(&library).ok()?.get(&member).map(|e| e.size),
        None => std::fs::metadata(path).ok().map(|m| m.len()),
    }
}

/// Whether a font is there (its own file, or inside its library).
#[cfg_attr(not(test), allow(dead_code))]
pub fn exists(path: &Path) -> bool {
    match split(path) {
        Some((library, member)) => index(&library).is_ok_and(|ix| ix.get(&member).is_some()),
        None => path.exists(),
    }
}

/// Copies a font (its own file, or from inside its library) to a file of its own.
pub fn copy_out(from: &Path, to: &Path) -> std::io::Result<u64> {
    if split(from).is_none() {
        return std::fs::copy(from, to);
    }
    let bytes = map(from)?;
    std::fs::write(to, &bytes[..])?;
    Ok(bytes.len() as u64)
}

/// `member` as a relative path (its parts with the system's separator).
fn member_rel(member: &str) -> PathBuf {
    member.split('/').filter(|s| !s.is_empty() && *s != "..").collect()
}

/// A short name for a library's own folder in the data or cache folder (FNV-1a of its path).
fn folder_key(library: &Path) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in library.to_string_lossy().as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let name = library.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let name: String = name.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').take(40).collect();
    format!("{} {h:016x}", name.trim())
}

fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".part");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// The folder where fonts from libraries are written out while they are on.
fn in_use_dir() -> PathBuf {
    crate::paths::data_dir().join("Library fonts in use")
}

/// Where a font from a library is written out while it is on (whether it is there yet or not).
pub fn materialized(path: &Path) -> Option<PathBuf> {
    let (library, member) = split(path)?;
    Some(in_use_dir().join(folder_key(&library)).join(member_rel(&member)))
}

/// A font from a library written out as a file of its own (the systems only switch on files), or
/// the file already written. None when it can't be read or written.
pub fn materialize(path: &Path) -> Option<PathBuf> {
    let out = materialized(path)?;
    let want = size(path)?;
    if std::fs::metadata(&out).map(|m| m.len()).ok() != Some(want) {
        let bytes = map(path).ok()?;
        write_whole(&out, &bytes).ok()?;
    }
    Some(out)
}

/// Takes a written-out font away again (after it was switched off), with its folders if empty.
pub fn forget_materialized(file: &Path) {
    let _ = std::fs::remove_file(file);
    let root = in_use_dir();
    let mut d = file.parent();
    while let Some(dir) = d {
        if dir == root || !dir.starts_with(&root) || std::fs::remove_dir(dir).is_err() {
            break;
        }
        d = dir.parent();
    }
}

/// At start: written-out fonts that aren't among the fonts kept on (`keep`, paths through their
/// libraries) are left from an earlier session and go.
pub fn sweep_materialized(keep: &[PathBuf]) {
    let wanted: std::collections::HashSet<PathBuf> = keep.iter().filter_map(|p| materialized(p)).collect();
    let mut files = Vec::new();
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
    walk(&in_use_dir(), &mut files);
    for f in files {
        if !wanted.contains(&f) {
            forget_materialized(&f);
        }
    }
}

/// The day a font went into its library (year, month, day), as the library keeps it.
pub fn added_on(path: &Path) -> Option<(u16, u16, u16)> {
    let (library, member) = split(path)?;
    let date = index(&library).ok()?.get(&member)?.date;
    Some((1980 + (date >> 9), (date >> 5) & 0x0f, date & 0x1f)).filter(|(_, m, d)| (1..=12).contains(m) && (1..=31).contains(d))
}

/// MS-DOS date and time (as ZIP keeps them) of `when`, or of now, in UTC.
fn dos_time(when: Option<std::time::SystemTime>) -> (u16, u16) {
    let secs = when.unwrap_or_else(std::time::SystemTime::now).duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    let time = ((rem / 3600) << 11 | ((rem % 3600) / 60) << 5 | (rem % 60) / 2) as u16;
    let date = (((year - 1980).clamp(0, 127) as u16) << 9) | ((month as u16) << 5) | day as u16;
    (time, date)
}

/// Writes one stored file (local header and bytes) at `at`, dated `when` (else now); returns its
/// entry.
fn write_member(out: &mut File, at: u64, name: &str, bytes: &[u8], when: Option<std::time::SystemTime>) -> std::io::Result<Entry> {
    let size = bytes.len() as u64;
    let crc = crc32fast::hash(bytes);
    let (time, date) = dos_time(when);
    let big = size >= 0xFFFF_FFFF;
    let mut h = Vec::with_capacity(30 + name.len() + 20);
    h.extend_from_slice(&LOCAL.to_le_bytes());
    h.extend_from_slice(&(if big { 45u16 } else { 20 }).to_le_bytes());
    h.extend_from_slice(&FLAGS.to_le_bytes());
    h.extend_from_slice(&0u16.to_le_bytes());
    h.extend_from_slice(&time.to_le_bytes());
    h.extend_from_slice(&date.to_le_bytes());
    h.extend_from_slice(&crc.to_le_bytes());
    let small = if big { 0xFFFF_FFFF } else { size as u32 };
    h.extend_from_slice(&small.to_le_bytes());
    h.extend_from_slice(&small.to_le_bytes());
    h.extend_from_slice(&(name.len() as u16).to_le_bytes());
    h.extend_from_slice(&(if big { 20u16 } else { 0 }).to_le_bytes());
    h.extend_from_slice(name.as_bytes());
    if big {
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&16u16.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
    }
    out.seek(SeekFrom::Start(at))?;
    out.write_all(&h)?;
    out.write_all(bytes)?;
    Ok(Entry { name: name.to_string(), header_offset: at, data_offset: at + h.len() as u64, stored_size: size, size, crc, method: 0, time, date })
}

/// Writes the table of contents of `entries` at `at`, then its end record(s).
fn write_directory(out: &mut File, at: u64, entries: &[Entry]) -> std::io::Result<()> {
    let mut d = Vec::new();
    for e in entries {
        let mut extra = Vec::new();
        let size = if e.size >= 0xFFFF_FFFF { extra.extend_from_slice(&e.size.to_le_bytes()); 0xFFFF_FFFF } else { e.size as u32 };
        let stored = if e.stored_size >= 0xFFFF_FFFF { extra.extend_from_slice(&e.stored_size.to_le_bytes()); 0xFFFF_FFFF } else { e.stored_size as u32 };
        let offset = if e.header_offset >= 0xFFFF_FFFF { extra.extend_from_slice(&e.header_offset.to_le_bytes()); 0xFFFF_FFFF } else { e.header_offset as u32 };
        let zip64 = !extra.is_empty();
        d.extend_from_slice(&CENTRAL.to_le_bytes());
        d.extend_from_slice(&((3u16 << 8) | 45).to_le_bytes());
        d.extend_from_slice(&(if zip64 { 45u16 } else { 20 }).to_le_bytes());
        d.extend_from_slice(&FLAGS.to_le_bytes());
        d.extend_from_slice(&e.method.to_le_bytes());
        d.extend_from_slice(&e.time.to_le_bytes());
        d.extend_from_slice(&e.date.to_le_bytes());
        d.extend_from_slice(&e.crc.to_le_bytes());
        d.extend_from_slice(&stored.to_le_bytes());
        d.extend_from_slice(&size.to_le_bytes());
        d.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
        d.extend_from_slice(&(if zip64 { 4 + extra.len() as u16 } else { 0 }).to_le_bytes());
        d.extend_from_slice(&0u16.to_le_bytes());
        d.extend_from_slice(&0u16.to_le_bytes());
        d.extend_from_slice(&0u16.to_le_bytes());
        d.extend_from_slice(&(0o100644u32 << 16).to_le_bytes());
        d.extend_from_slice(&offset.to_le_bytes());
        d.extend_from_slice(e.name.as_bytes());
        if zip64 {
            d.extend_from_slice(&1u16.to_le_bytes());
            d.extend_from_slice(&(extra.len() as u16).to_le_bytes());
            d.extend_from_slice(&extra);
        }
    }
    let (count, size) = (entries.len() as u64, d.len() as u64);
    let zip64 = count >= 0xFFFF || size >= 0xFFFF_FFFF || at >= 0xFFFF_FFFF;
    if zip64 {
        let rec = at + size;
        d.extend_from_slice(&END64.to_le_bytes());
        d.extend_from_slice(&44u64.to_le_bytes());
        d.extend_from_slice(&((3u16 << 8) | 45).to_le_bytes());
        d.extend_from_slice(&45u16.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&count.to_le_bytes());
        d.extend_from_slice(&count.to_le_bytes());
        d.extend_from_slice(&size.to_le_bytes());
        d.extend_from_slice(&at.to_le_bytes());
        d.extend_from_slice(&LOCATOR64.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&rec.to_le_bytes());
        d.extend_from_slice(&1u32.to_le_bytes());
    }
    d.extend_from_slice(&END.to_le_bytes());
    d.extend_from_slice(&0u16.to_le_bytes());
    d.extend_from_slice(&0u16.to_le_bytes());
    let c16 = if zip64 { 0xFFFF } else { count as u16 };
    d.extend_from_slice(&c16.to_le_bytes());
    d.extend_from_slice(&c16.to_le_bytes());
    d.extend_from_slice(&(if zip64 { 0xFFFF_FFFF } else { size as u32 }).to_le_bytes());
    d.extend_from_slice(&(if zip64 { 0xFFFF_FFFF } else { at as u32 }).to_le_bytes());
    d.extend_from_slice(&0u16.to_le_bytes());
    out.seek(SeekFrom::Start(at))?;
    out.write_all(&d)?;
    out.sync_all()
}

/// A library's manifest (`library.json`).
pub fn manifest(name: &str) -> String {
    let created = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    serde_json::to_string_pretty(&serde_json::json!({
        "format": "yafont-library",
        "version": 2,
        "name": name.trim(),
        "created": created,
        "layout": "first-letter-folders",
        "container": "zip-stored",
    }))
    .unwrap_or_default()
}

/// Makes a new library file holding only its manifest.
pub fn create(path: &Path, name: &str) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    let e = write_member(&mut f, 0, "library.json", manifest(name).as_bytes(), None)?;
    let at = e.data_offset + e.stored_size;
    write_directory(&mut f, at, &[e])
}

/// Opens a library for writing, alone (another YA! Font, of another person sharing it, waits).
fn open_for_writing(library: &Path) -> std::io::Result<(File, Index)> {
    let f = std::fs::OpenOptions::new().read(true).write(true).open(library)?;
    f.lock()?;
    let ix = {
        let map = unsafe { Mmap::map(&f)? };
        read_index(&map)?
    };
    Ok((f, ix))
}

/// Adds fonts to a library: `(place inside it, font file)` pairs (the font's own file, or one in
/// another library). Places already taken are skipped. Returns how many went in.
pub fn append(library: &Path, items: &[(String, PathBuf)]) -> std::io::Result<usize> {
    if items.is_empty() {
        return Ok(0);
    }
    let (mut f, ix) = open_for_writing(library)?;
    let mut entries = ix.entries.clone();
    let mut taken: std::collections::HashSet<String> = entries.iter().map(|e| e.name.to_lowercase()).collect();
    // New files go after everything in the file (the old table of contents stays as unused room
    // until the library is compacted).
    let mut at = f.metadata()?.len();
    let mut added = 0;
    for (name, from) in items {
        let name = name.trim_start_matches('/').to_string();
        if name.is_empty() || !taken.insert(name.to_lowercase()) {
            continue;
        }
        let Ok(bytes) = map(from) else { continue };
        // Dated now: the day it went into the library (as a copy into a .fcl folder was).
        let e = write_member(&mut f, at, &name, &bytes, None)?;
        at = e.data_offset + e.stored_size;
        entries.push(e);
        added += 1;
    }
    if added > 0 {
        write_directory(&mut f, at, &entries)?;
    }
    forget(library);
    Ok(added)
}

/// Takes fonts out of a library (by their place in it). Their bytes stay as unused room until the
/// library is compacted. Returns how many went.
pub fn remove(library: &Path, members: &[String]) -> std::io::Result<usize> {
    let gone: std::collections::HashSet<String> = members.iter().map(|m| m.to_lowercase()).collect();
    let (mut f, ix) = open_for_writing(library)?;
    let keep: Vec<Entry> = ix.entries.iter().filter(|e| !gone.contains(&e.name.to_lowercase())).cloned().collect();
    let n = ix.entries.len() - keep.len();
    if n > 0 {
        let at = f.metadata()?.len();
        write_directory(&mut f, at, &keep)?;
    }
    forget(library);
    Ok(n)
}

/// Writes a library again without its unused room, when at least a third of it is unused (and a
/// megabyte or more). Only when nothing reads it: YA! Font calls it when it starts, before reading
/// fonts. A library someone else has open is left as it is. Returns whether it was written again.
pub fn compact_if_worth_it(library: &Path) -> std::io::Result<bool> {
    let ix = index(library)?;
    let unused = ix.file_len.saturating_sub(ix.live);
    if unused < 1 << 20 || unused * 3 < ix.file_len {
        return Ok(false);
    }
    let tmp = library.with_extension("yfl-compacting");
    let result = (|| -> std::io::Result<()> {
        let src = File::open(library)?;
        src.lock_shared()?;
        let map = unsafe { Mmap::map(&src)? };
        let fresh = read_index(&map)?;
        let mut out = std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
        let mut at = 0u64;
        let mut entries = Vec::with_capacity(fresh.entries.len());
        for e in &fresh.entries {
            // The local header and the bytes, as they are (a local header holds no offsets).
            let whole = &map[e.header_offset as usize..(e.data_offset + e.stored_size) as usize];
            out.seek(SeekFrom::Start(at))?;
            out.write_all(whole)?;
            let shift = e.data_offset - e.header_offset;
            entries.push(Entry { header_offset: at, data_offset: at + shift, ..e.clone() });
            at += whole.len() as u64;
        }
        write_directory(&mut out, at, &entries)?;
        drop(out);
        drop(map);
        drop(src);
        std::fs::rename(&tmp, library)
    })();
    forget(library);
    match result {
        Ok(()) => Ok(true),
        Err(_) => {
            let _ = std::fs::remove_file(&tmp);
            Ok(false)
        }
    }
}

/// Makes a library file from a `.fcl` library folder: its manifest (renewed) and every font in it,
/// in the same places. Written beside as `<dest>.part` and named `dest` only when complete.
/// Returns how many fonts went in.
pub fn from_folder(dir: &Path, dest: &Path) -> std::io::Result<usize> {
    if dest.exists() {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} already exists", dest.display())));
    }
    let mut fonts = Vec::new();
    crate::fonts::walk(dir, &mut fonts);
    fonts.sort();
    let name = std::fs::read_to_string(dir.join("library.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("name").and_then(|n| n.as_str()).map(String::from))
        .unwrap_or_else(|| crate::libscan::library_name(dir));
    let part = dest.with_extension("yfl.part");
    let _ = std::fs::remove_file(&part);
    let result = (|| -> std::io::Result<usize> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
        let first = write_member(&mut f, 0, "library.json", manifest(&name).as_bytes(), None)?;
        let mut at = first.data_offset + first.stored_size;
        let mut entries = vec![first];
        for font in &fonts {
            let Ok(rel) = font.strip_prefix(dir) else { continue };
            let member: Vec<String> = rel.iter().map(|c| c.to_string_lossy().to_string()).collect();
            let bytes = map(font)?;
            // The day it went into the folder (its copy there was made then).
            let when = std::fs::metadata(font).ok().and_then(|m| m.created().or_else(|_| m.modified()).ok());
            let e = write_member(&mut f, at, &member.join("/"), &bytes, when)?;
            at = e.data_offset + e.stored_size;
            entries.push(e);
        }
        write_directory(&mut f, at, &entries)?;
        Ok(entries.len() - 1)
    })();
    match result {
        Ok(n) => {
            if dest.exists() {
                let _ = std::fs::remove_file(&part);
                return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} already exists", dest.display())));
            }
            std::fs::rename(&part, dest)?;
            Ok(n)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

/// Takes fonts out of their libraries into the system's Trash: for each library, the fonts are
/// written into a folder named after it (so they can be brought back from the Trash), the folder
/// goes to the Trash and only then the fonts leave the library. Returns how many went.
pub fn trash_members(paths: &[PathBuf]) -> Result<usize, String> {
    let mut by_library: HashMap<PathBuf, Vec<String>> = HashMap::new();
    for p in paths {
        if let Some((library, member)) = split(p) {
            by_library.entry(library).or_default().push(member);
        }
    }
    let mut n = 0;
    for (library, members) in by_library {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let name = library.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Library".into());
        let stamped = std::env::temp_dir().join(format!("yafont-trash-{stamp}"));
        let holder = stamped.join(&name);
        let copied = members.iter().all(|m| {
            let to = holder.join(member_rel(m));
            to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && copy_out(&member_path(&library, m), &to).is_ok()
        });
        #[cfg(all(not(target_os = "android"), not(target_os = "ios")))]
        let trashed = copied && trash::delete(&holder).is_ok();
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let trashed = copied;
        let _ = std::fs::remove_dir_all(&stamped);
        if !trashed {
            return Err(format!("{name}: the fonts could not be moved to the Trash"));
        }
        n += remove(&library, &members).map_err(|e| e.to_string())?;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("yafont-yfl-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn some_font() -> Option<PathBuf> {
        ["/System/Library/Fonts/Supplemental/Arial.ttf", "/System/Library/Fonts/Supplemental/Georgia.ttf", "C:\\Windows\\Fonts\\arial.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.exists())
    }

    /// A library is made, fonts go in, are read in place, are taken out, and the file is
    /// compacted; every step leaves a ZIP that other programs read too.
    #[test]
    fn library_file_round_trip() {
        let dir = tmp("round");
        let lib = dir.join("Prueba.yfl");
        create(&lib, "Prueba").unwrap();
        assert!(is_yfl(&lib));
        assert!(list(&lib).is_empty());
        // Two small "fonts" (any bytes do for the container) and, when there is one, a real font.
        std::fs::write(dir.join("a.ttf"), vec![7u8; 5000]).unwrap();
        std::fs::write(dir.join("b.otf"), vec![9u8; 3000]).unwrap();
        let mut items = vec![("A/a.ttf".to_string(), dir.join("a.ttf")), ("B/b.otf".to_string(), dir.join("b.otf"))];
        let real = some_font();
        if let Some(r) = &real {
            items.push(("A/Real.ttf".to_string(), r.clone()));
        }
        assert_eq!(append(&lib, &items).unwrap(), items.len());
        // Places already taken are skipped.
        assert_eq!(append(&lib, &items[..1]).unwrap(), 0);
        let listed = list(&lib);
        assert_eq!(listed.len(), items.len());
        assert_eq!(listed[0], lib.join("A").join("a.ttf"));
        let (l, m) = split(&listed[0]).unwrap();
        assert_eq!((l.as_path(), m.as_str()), (lib.as_path(), "A/a.ttf"));
        assert_eq!(&map(&listed[0]).unwrap()[..], &vec![7u8; 5000][..]);
        assert_eq!(size(&lib.join("B").join("b.otf")), Some(3000));
        if let Some(r) = &real {
            let inside = map(&lib.join("A").join("Real.ttf")).unwrap();
            assert!(ttf_parser::Face::parse(&inside, 0).is_ok(), "the font reads in place");
            assert_eq!(&inside[..], &std::fs::read(r).unwrap()[..]);
        }
        // Another ZIP reader sees the same files, with the right checksums.
        let mut z = zip::ZipArchive::new(File::open(&lib).unwrap()).unwrap();
        assert_eq!(z.len(), items.len() + 1);
        let mut a = Vec::new();
        z.by_name("A/a.ttf").unwrap().read_to_end(&mut a).unwrap();
        assert_eq!(a, vec![7u8; 5000]);
        drop(z);
        // Out of the library.
        assert_eq!(remove(&lib, &["A/a.ttf".to_string()]).unwrap(), 1);
        assert!(!exists(&lib.join("A").join("a.ttf")));
        assert!(exists(&lib.join("B").join("b.otf")));
        let mut z = zip::ZipArchive::new(File::open(&lib).unwrap()).unwrap();
        assert_eq!(z.len(), items.len());
        let mut b = Vec::new();
        z.by_name("B/b.otf").unwrap().read_to_end(&mut b).unwrap();
        assert_eq!(b, vec![9u8; 3000]);
        drop(z);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Writing that stops halfway leaves the library as it was.
    #[test]
    fn an_interrupted_write_keeps_the_last_table_of_contents() {
        let dir = tmp("cut");
        let lib = dir.join("Cut.yfl");
        create(&lib, "Cut").unwrap();
        std::fs::write(dir.join("a.ttf"), vec![1u8; 2000]).unwrap();
        append(&lib, &[("A/a.ttf".to_string(), dir.join("a.ttf"))]).unwrap();
        // Half a font written after the end, as if the program had stopped.
        let mut f = std::fs::OpenOptions::new().append(true).open(&lib).unwrap();
        f.write_all(&LOCAL.to_le_bytes()).unwrap();
        f.write_all(&vec![3u8; 70_000]).unwrap();
        drop(f);
        forget(&lib);
        assert_eq!(list(&lib), vec![lib.join("A").join("a.ttf")]);
        assert_eq!(&map(&lib.join("A").join("a.ttf")).unwrap()[..], &vec![1u8; 2000][..]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A library with much unused room is written again without it; its fonts stay.
    #[test]
    fn compacting_drops_unused_room() {
        let dir = tmp("compact");
        let lib = dir.join("Big.yfl");
        create(&lib, "Big").unwrap();
        std::fs::write(dir.join("big.ttf"), vec![5u8; 3 << 20]).unwrap();
        std::fs::write(dir.join("small.ttf"), vec![6u8; 1000]).unwrap();
        append(&lib, &[("B/big.ttf".to_string(), dir.join("big.ttf")), ("S/small.ttf".to_string(), dir.join("small.ttf"))]).unwrap();
        remove(&lib, &["B/big.ttf".to_string()]).unwrap();
        let before = std::fs::metadata(&lib).unwrap().len();
        assert!(compact_if_worth_it(&lib).unwrap());
        let after = std::fs::metadata(&lib).unwrap().len();
        assert!(after < before / 2, "{after} < {before}");
        assert_eq!(list(&lib), vec![lib.join("S").join("small.ttf")]);
        assert_eq!(&map(&lib.join("S").join("small.ttf")).unwrap()[..], &vec![6u8; 1000][..]);
        assert!(!compact_if_worth_it(&lib).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A .fcl folder becomes a .yfl with the same fonts in the same places.
    #[test]
    fn a_fcl_folder_becomes_a_library_file() {
        let dir = tmp("convert");
        let old = dir.join("Old.fcl");
        std::fs::create_dir_all(old.join("A")).unwrap();
        std::fs::create_dir_all(old.join("0-9")).unwrap();
        std::fs::write(old.join("library.json"), "{\"name\": \"Mi biblioteca\"}").unwrap();
        std::fs::write(old.join("A").join("a.ttf"), vec![2u8; 900]).unwrap();
        std::fs::write(old.join("0-9").join("1.otf"), vec![4u8; 800]).unwrap();
        std::fs::write(old.join("desktop.ini"), "x").unwrap();
        let new = dir.join("Old.yfl");
        assert_eq!(from_folder(&old, &new).unwrap(), 2);
        assert_eq!(list(&new), vec![new.join("0-9").join("1.otf"), new.join("A").join("a.ttf")]);
        let ix = index(&new).unwrap();
        let mut json = String::new();
        zip::ZipArchive::new(File::open(&new).unwrap()).unwrap().by_name("library.json").unwrap().read_to_string(&mut json).unwrap();
        assert!(json.contains("Mi biblioteca"), "{json}");
        assert!(ix.get("library.json").is_some());
        assert!(!dir.join("Old.yfl.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A real .fcl library (YAFONT_TEST_FCL_FOLDER, only read) becomes a .yfl in
    /// YAFONT_TEST_YFL_OUT whose fonts all read as fonts, in the same places. Run by hand:
    /// `cargo test -- --ignored converts_a_real_library`.
    #[test]
    #[ignore]
    fn converts_a_real_library() {
        let (Ok(from), Ok(to)) = (std::env::var("YAFONT_TEST_FCL_FOLDER"), std::env::var("YAFONT_TEST_YFL_OUT")) else { return };
        let (from, to) = (PathBuf::from(from), PathBuf::from(to));
        let _ = std::fs::remove_file(&to);
        let t = std::time::Instant::now();
        let n = from_folder(&from, &to).unwrap();
        let mut fonts = Vec::new();
        crate::fonts::walk(&from, &mut fonts);
        assert_eq!(n, fonts.len());
        let inside = list(&to);
        assert_eq!(inside.len(), fonts.len());
        for f in &fonts {
            let rel = f.strip_prefix(&from).unwrap();
            let p = to.join(rel);
            let bytes = map(&p).unwrap();
            assert_eq!(bytes.len() as u64, std::fs::metadata(f).unwrap().len(), "{}", rel.display());
            assert_eq!(crc32fast::hash(&bytes), crc32fast::hash(&std::fs::read(f).unwrap()), "{}", rel.display());
        }
        let parsed = inside.iter().filter(|p| map(p).ok().is_some_and(|m| ttf_parser::fonts_in_collection(&m).is_some() || ttf_parser::Face::parse(&m, 0).is_ok())).count();
        eprintln!("{n} fonts in {:.1} s, {parsed} read as fonts, {} bytes", t.elapsed().as_secs_f64(), std::fs::metadata(&to).unwrap().len());
        if std::env::var_os("YAFONT_TEST_YFL_KEEP").is_none() {
            let _ = std::fs::remove_file(&to);
        }
    }

    /// A font from a library is written out to switch it on, and taken away after.
    #[test]
    fn fonts_are_written_out_to_switch_them_on() {
        let dir = tmp("out");
        let lib = dir.join("Out.yfl");
        create(&lib, "Out").unwrap();
        std::fs::write(dir.join("x.ttf"), vec![8u8; 1234]).unwrap();
        append(&lib, &[("X/x.ttf".to_string(), dir.join("x.ttf"))]).unwrap();
        let p = lib.join("X").join("x.ttf");
        let out = materialize(&p).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), vec![8u8; 1234]);
        assert_eq!(out.file_name().unwrap(), "x.ttf");
        forget_materialized(&out);
        assert!(!out.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
