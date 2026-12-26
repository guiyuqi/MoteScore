// Dedicated local state directory. Only names we generate are eligible
// for rotation. Open drafts have a per-file lock held until a clean close.
use super::*;
use anyhow::bail;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_COUNT: usize = 16;
const MAX_BYTES: u64 = 192 << 20;
const ONE: u64 = 84 << 20;
const HEADER: usize = 4096;

pub(super) fn home(fallback: &Path) -> PathBuf {
    #[cfg(windows)]
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let local = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")));
    local
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| fallback.to_owned())
        .join("MoteScore/recovery-v1")
}
pub(super) fn available(dir: &Path) -> Option<u64> {
    let folder = dir.ancestors().find(|p| p.is_dir())?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetDiskFreeSpaceExW(
                path: *const u16,
                free: *mut u64,
                size: *mut u64,
                total_free: *mut u64,
            ) -> i32;
        }
        let name: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
        let mut free = 0;
        // SAFETY: NUL-terminated path and a live output, both optional fields omitted.
        (unsafe {
            GetDiskFreeSpaceExW(
                name.as_ptr(),
                &mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } != 0)
            .then_some(free)
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
        let mut buffer = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        // SAFETY: only read the statvfs structure after a successful call.
        if unsafe { libc::statvfs(name.as_ptr(), buffer.as_mut_ptr()) } != 0 {
            return None;
        }
        let stat = unsafe { buffer.assume_init() };
        u64::try_from(u128::from(stat.f_bavail) * u128::from(stat.f_frsize)).ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = folder;
        None
    }
}

pub(in crate::studio) fn install_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("{}-{}.tmp", std::process::id(), now()));
    let mut f = File::create_new(&tmp)?;
    let result = (|| {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        // An existing document must never be replaced, even by concurrent instances.
        #[cfg(not(windows))]
        fs::hard_link(&tmp, path)?;
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn MoveFileW(from: *const u16, to: *const u16) -> i32;
            }
            let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
            let (from, to) = (wide(&tmp), wide(path));
            // SAFETY: both NUL-terminated buffers live through the call.
            if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok(())
    })();
    #[cfg(windows)]
    if result.is_ok() {
        return result;
    }
    let _ = fs::remove_file(tmp);
    result
}
pub(super) fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

#[derive(Serialize, Deserialize)]
struct Header {
    format: String,
    title: String,
    digest: String,
}
pub(super) struct Entry {
    pub path: PathBuf,
    pub title: String,
    pub size: u64,
    pub created: u128,
    pub draft: bool,
    pub locked: bool,
}
pub(super) struct Store {
    pub dir: PathBuf,
    live: Option<(PathBuf, File, String)>,
}

fn header(reader: &mut impl BufRead) -> Result<Header> {
    let mut line = String::new();
    reader.take(HEADER as u64).read_line(&mut line)?;
    ensure!(line.ends_with('\n'), "恢复记录头部无效");
    let record: Header = serde_json::from_str(&line)?;
    ensure!(record.format == "motescore-snapshot-v1", "未知记录类型");
    Ok(record)
}
fn stamp(path: &Path) -> Option<u128> {
    if !matches!(path.extension()?.to_str()?, "draft" | "snap") {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    if stem.len() != 32 || !stem.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(stem, 16).ok()
}
fn file(path: &Path) -> Result<File> {
    ensure!(
        stamp(path).is_some() && path.symlink_metadata()?.is_file(),
        "记录已变化"
    );
    let file = File::open(path)?;
    file.try_lock().context("另一窗口正在使用此草稿")?;
    Ok(file)
}
fn acknowledge(path: &Path) -> Result<()> {
    let archived = path.with_extension("snap");
    ensure!(
        !archived.try_exists()? && !archived.is_symlink(),
        "历史名称已被占用"
    );
    fs::rename(path, archived)?;
    Ok(())
}
impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, live: None }
    }
    pub fn pending(&self) -> bool {
        self.live.is_some()
    }
    pub fn finish(&mut self) -> Result<()> {
        if let Some((path, _, _)) = &self.live {
            acknowledge(path)?;
        }
        self.live = None;
        Ok(())
    }
    pub fn list(&self) -> Result<Vec<Entry>> {
        let mut items = vec![];
        ensure!(!self.dir.is_symlink(), "恢复目录不能是链接");
        if !self.dir.try_exists()? {
            return Ok(items);
        }
        for e in fs::read_dir(&self.dir)? {
            let e = e?;
            let path = e.path();
            let Some(created) = stamp(&path) else {
                continue;
            };
            if !e.file_type()?.is_file() {
                continue;
            }
            let draft = path.extension().unwrap() == "draft";
            let candidate = file(&path);
            let locked = candidate.is_err();
            let title = if locked {
                "使用中".into()
            } else {
                match header(&mut BufReader::new(candidate?)) {
                    Ok(record) => record.title,
                    Err(_) if draft => "损坏的记录".into(),
                    Err(_) => continue,
                }
            };
            items.push(Entry {
                path,
                title,
                created,
                draft,
                locked,
                size: e.metadata()?.len(),
            });
        }
        items.sort_by_key(|e| std::cmp::Reverse(e.created));
        Ok(items)
    }
    pub fn archive(&self, path: &Path) -> Result<()> {
        ensure!(
            path.parent() == Some(&self.dir) && path.extension().is_some_and(|ext| ext == "draft"),
            "无效记录"
        );
        let _guard = file(path)?;
        acknowledge(path)
    }
    pub fn read(&self, path: &Path) -> Result<Vec<Page>> {
        ensure!(path.parent() == Some(&self.dir), "无效记录");
        let mut input = BufReader::new(file(path)?);
        let metadata = header(&mut input)?;
        let mut bytes = vec![];
        input.take(ONE + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= ONE && pack::hash(&bytes) == metadata.digest,
            "记录校验失败，请选择更早的快照"
        );
        let pages: Vec<Page> = serde_json::from_slice(&bytes)?;
        ensure!(!pages.is_empty(), "没有可恢复的文档");
        Ok(pages)
    }
    pub fn write(&mut self, pages: Vec<Page>, manual: bool) -> Result<()> {
        let title = pages.first().context("请先打开一件作品")?.title.clone();
        // Scrubbing, selection changes and playback do not warrant new records.
        let mut pages = pages;
        let view = pages
            .iter_mut()
            .map(|p| (std::mem::take(&mut p.tick), std::mem::take(&mut p.selected)))
            .collect::<Vec<_>>();
        let revision = pack::hash(&serde_json::to_vec(&pages)?);
        for (p, (t, s)) in pages.iter_mut().zip(view) {
            p.tick = t;
            p.selected = s;
        }
        if !manual
            && self
                .live
                .as_ref()
                .is_some_and(|(_, _, prev)| *prev == revision)
        {
            return Ok(());
        }
        let body = serde_json::to_vec(&pages)?;
        let digest = pack::hash(&body);
        let mut data = serde_json::to_vec(&Header {
            format: "motescore-snapshot-v1".into(),
            title,
            digest,
        })?;
        ensure!(
            data.len() < HEADER && body.len() as u64 <= ONE,
            "恢复记录过大，请分开保存作品"
        );
        data.push(b'\n');
        data.extend_from_slice(&body);
        ensure!(!self.dir.is_symlink(), "恢复目录不能是链接");
        fs::create_dir_all(&self.dir)?;
        reserve(&self.dir, (data.len() as u64).div_ceil(1 << 20) + 16)?;
        // Serialize quota decisions across instances. Never prune pending work.
        let lock = self.dir.join("quota.lock");
        ensure!(!lock.is_symlink(), "无效恢复目录");
        let mutex = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock)?;
        mutex.try_lock().context("正在写其他快照")?;
        let entries = self.list()?;
        let mut count = entries.len() + 1;
        let mut total = entries.iter().map(|e| e.size).sum::<u64>() + data.len() as u64;
        let mut remove = vec![];
        for entry in entries.iter().rev().filter(|e| !e.draft && !e.locked) {
            if count <= MAX_COUNT && total <= MAX_BYTES {
                break;
            }
            remove.push(&entry.path);
            count -= 1;
            total -= entry.size;
        }
        if count > MAX_COUNT || total > MAX_BYTES {
            bail!("有待恢复的草稿占用快照额度，请先处理这些草稿");
        }
        let path = self.dir.join(format!(
            "{:032x}.{}",
            now(),
            if manual { "snap" } else { "draft" }
        ));
        install_new(&path, &data)?;
        if !manual {
            let guard = file(&path)?;
            self.finish()?;
            self.live = Some((path, guard, revision));
        }
        for old in remove {
            if let Ok(guard) = file(old)
                && header(&mut BufReader::new(&guard)).is_ok()
            {
                fs::remove_file(old)?;
            }
        }
        Ok(())
    }
}
