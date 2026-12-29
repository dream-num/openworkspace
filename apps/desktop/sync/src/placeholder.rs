//! Windows' own files whose bytes are elsewhere (Cloud Files, since Windows 10 version 1709). A synced folder is
//! registered with the system: Explorer shows it at the left, puts its signs at each file and has "Always keep on this
//! device" and "Free up space" in its menu. A file whose bytes are only in Drive has its name, size and time. A program
//! that opens one waits while Windows asks this client for the bytes (`opening.rs`), and hears an error where they do not
//! come. While the client does not run Windows says that itself.
//!
//! The registration outlives the client, so that what stands there is still known at the next start. It ends when the
//! folder is given up, and when the client is removed: files that are here are then ordinary ones, and those that only
//! stood for one are gone. Windows does both.

use crate::{
    carry::lock,
    disk::{look, state_of, whole},
    files::{Kind, Opened, Pin, Seen, Service, Stands},
    opening::{Broken, Opening, Waits},
    remote::{Entry, Id},
};
use ows_client::CallError;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::c_void,
    fs::{File, OpenOptions},
    io,
    mem::{offset_of, size_of},
    ops::Range,
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    ptr,
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Security::Cryptography::{BinaryStringEncoding, CryptographicBuffer},
    Storage::{
        Provider::{
            StorageProviderHardlinkPolicy, StorageProviderHydrationPolicy,
            StorageProviderHydrationPolicyModifier, StorageProviderInSyncPolicy,
            StorageProviderPopulationPolicy, StorageProviderSyncRootInfo,
            StorageProviderSyncRootManager,
        },
        StorageFolder,
    },
    core::HSTRING,
};
use windows_sys::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_CLOUD_FILE_IN_USE, ERROR_CLOUD_FILE_PINNED, LocalFree, NTSTATUS,
            STATUS_CLOUD_FILE_ACCESS_DENIED, STATUS_CLOUD_FILE_AUTHENTICATION_FAILED,
            STATUS_CLOUD_FILE_NETWORK_UNAVAILABLE, STATUS_CLOUD_FILE_NOT_IN_SYNC,
            STATUS_CLOUD_FILE_REQUEST_CANCELED, STATUS_CLOUD_FILE_UNSUCCESSFUL,
            STATUS_CLOUD_FILE_VALIDATION_FAILED,
        },
        Security::{
            Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER,
            TokenUser,
        },
        Storage::{
            CloudFilters::*,
            FileSystem::{
                FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_READONLY, FILE_BASIC_INFO,
                FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
                FILE_READ_DATA, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
                FILE_WRITE_ATTRIBUTES, GetDriveTypeW, GetVolumeInformationW, GetVolumePathNameW,
                WRITE_DAC,
            },
        },
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    },
    core::{HRESULT, PCWSTR},
};

/// The first part of a registration's name, by which this client knows its own.
const PROVIDER: &str = "OpenWorkspace";
/// Windows takes the bytes of a file in multiples of this, but for its end.
const PAGE: u64 = 4096;
const AT_ONCE: usize = 1024 * 1024;
/// So many files are fetched at once. The others wait, and Windows with them.
const FETCHES: usize = 8;
/// Windows gives up on a file of which it hears nothing for a minute.
const SAY_SO: Duration = Duration::from_millis(250);
const LISTEN: Duration = Duration::from_millis(100);

/// What this client has Windows know of a synced folder.
#[derive(Clone, Default)]
pub struct Placeholders(Arc<Mutex<Option<Served>>>);
impl std::fmt::Debug for Placeholders {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Placeholders")
    }
}

/// A folder about which Windows asks this client.
struct Served {
    root: Arc<Root>,
    connection: CF_CONNECTION_KEY,
    number: usize,
}
impl Drop for Served {
    fn drop(&mut self) {
        self.root.over.store(true, Ordering::Relaxed);
        // SAFETY: the connection was made by `serve` and is ended once.
        unsafe { CfDisconnectSyncRoot(self.connection) };
        lock(&ROOTS).remove(&self.number);
    }
}
/// Windows gives back a number and not an address, so that a question that comes late finds nothing.
static ROOTS: Mutex<BTreeMap<usize, Arc<Root>>> = Mutex::new(BTreeMap::new());

struct Root {
    path: PathBuf,
    service: Mutex<Service>,
    over: AtomicBool,
    /// What is asked for at the moment.
    asked: Mutex<Vec<Arc<Ask>>>,
    /// Files whose other bytes are fetched too, since somebody opened them.
    completing: Mutex<HashSet<PathBuf>>,
    /// Why they did not come, for files that the engine asked about.
    at_work: Mutex<usize>,
    changed: Condvar,
}

impl Placeholders {
    pub fn serve(&self, root: &Path, service: Service) -> io::Result<()> {
        let mut served = lock(&self.0);
        if let Some(served) = served.as_ref().filter(|served| served.root.path == root) {
            *lock(&served.root.service) = service;
            return Ok(());
        }
        *served = None;
        let before = registration(root).filter(|_| is_root(root));
        if !may_stand(root) {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let id = match &before {
            // The person may have given the folder another name, and it is the same one still.
            Some((_, id)) => id.clone(),
            None => id_of(root)?,
        };
        // One that is registered goes on also where Windows cannot be told anew.
        match register(root, &id) {
            Err(error) if before.is_none() => return Err(io::Error::other(error.message())),
            _ => {}
        }
        let root = Arc::new(Root {
            path: root.to_owned(),
            service: Mutex::new(service),
            over: AtomicBool::new(false),
            asked: Mutex::default(),
            completing: Mutex::default(),
            at_work: Mutex::default(),
            changed: Condvar::new(),
        });
        static NUMBER: AtomicUsize = AtomicUsize::new(1);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        lock(&ROOTS).insert(number, root.clone());
        let connection = connect(&root.path, number).inspect_err(|_| {
            lock(&ROOTS).remove(&number);
        })?;
        *served = Some(Served {
            root,
            connection,
            number,
        });
        Ok(())
    }
    /// Nobody answers from now on. The folder is still registered.
    pub fn rest(&self) {
        *lock(&self.0) = None;
    }
    pub fn is_served(&self) -> bool {
        lock(&self.0).is_some()
    }
    pub fn give_up(&self, root: &Path) -> io::Result<()> {
        self.rest();
        let Some((_, id)) = registration(root).filter(|(ours, _)| *ours && is_root(root)) else {
            return Ok(());
        };
        forget(&id)
    }
}

/// Whether Windows can have such files in this folder, which may not be there yet.
pub fn may_stand(folder: &Path) -> bool {
    let Some(folder) = folder.ancestors().find(|folder| folder.is_dir()) else {
        return false;
    };
    let is_free = registration(folder).is_none_or(|(ours, _)| ours && is_root(folder));
    is_free && is_on_ntfs(folder) && StorageProviderSyncRootManager::IsSupported().unwrap_or(false)
}

/// Ends the registration of every folder but these. For a client without a synced folder, and for its removal.
pub fn forget_others(but: &[PathBuf]) -> io::Result<()> {
    let own = format!("{PROVIDER}!{}!", person()?);
    let mut failed = None;
    for (id, path) in registered().map_err(|error| io::Error::other(error.message()))? {
        if id.starts_with(&own) && !but.iter().any(|other| other == Path::new(&path)) {
            failed = forget(&id).err().or(failed);
        }
    }
    failed.map_or(Ok(()), Err)
}
fn registered() -> windows::core::Result<Vec<(String, String)>> {
    let roots = StorageProviderSyncRootManager::GetCurrentSyncRoots()?;
    let about = roots.into_iter().filter_map(|root| {
        let id = root.Id().ok()?.to_string();
        Some((id, root.Path().ok()?.Path().ok()?.to_string()))
    });
    Ok(about.collect())
}
fn forget(id: &str) -> io::Result<()> {
    StorageProviderSyncRootManager::Unregister(&HSTRING::from(id))
        .map_err(|error| io::Error::other(error.message()))
}

/// Tells Windows of a folder, or what is new about one that it knows.
fn register(root: &Path, id: &str) -> windows::core::Result<()> {
    let info = StorageProviderSyncRootInfo::new()?;
    info.SetId(&HSTRING::from(id))?;
    let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(root.as_os_str()))?;
    info.SetPath(&folder.join()?)?;
    let name = root.file_name().unwrap_or(root.as_os_str());
    info.SetDisplayNameResource(&HSTRING::from(name))?;
    let program = std::env::current_exe().unwrap_or_default();
    info.SetIconResource(&HSTRING::from(format!("{},0", program.display())))?;
    // A program waits until the whole file is here. Where Windows lets it go on with the first bytes, a program that
    // reads some and writes at once, as "echo >>" does, leaves zeros in place of what was there. Windows never gives up
    // a file's space by itself.
    info.SetHydrationPolicy(StorageProviderHydrationPolicy::Full)?;
    info.SetHydrationPolicyModifier(StorageProviderHydrationPolicyModifier::None)?;
    info.SetPopulationPolicy(StorageProviderPopulationPolicy::AlwaysFull)?;
    info.SetInSyncPolicy(StorageProviderInSyncPolicy::FileLastWriteTime)?;
    info.SetHardlinkPolicy(StorageProviderHardlinkPolicy::None)?;
    info.SetAllowPinning(true)?;
    info.SetShowSiblingsAsGroup(false)?;
    info.SetVersion(&HSTRING::from(env!("CARGO_PKG_VERSION")))?;
    let context = HSTRING::from(id);
    let context = CryptographicBuffer::ConvertStringToBinary(&context, BinaryStringEncoding::Utf8)?;
    info.SetContext(&context)?;
    StorageProviderSyncRootManager::Register(&info)
}
/// The name of a registration, which Windows wants to begin with the program and the person.
fn id_of(root: &Path) -> io::Result<String> {
    let mut hash = Sha256::new();
    hash.update(root.to_string_lossy().to_lowercase());
    let mut name = crate::sums::hex(hash);
    name.truncate(16);
    Ok(format!("{PROVIDER}!{}!{name}", person()?))
}
/// The signed-in person as Windows writes them.
fn person() -> io::Result<String> {
    let failed = || Err(io::Error::last_os_error());
    let mut token = ptr::null_mut();
    // SAFETY: the token is closed below, and nothing of it is used afterwards.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return failed();
    }
    // Room for the longest there is, at an address where the structure may lie.
    let mut about = [0u64; 32];
    let size = size_of_val(&about) as u32;
    let mut used = 0;
    // SAFETY: `about` is as large as `size` says.
    let told = unsafe {
        GetTokenInformation(token, TokenUser, about.as_mut_ptr().cast(), size, &mut used)
    };
    let error = io::Error::last_os_error();
    // SAFETY: the token was opened above.
    unsafe { CloseHandle(token) };
    if told == 0 {
        return Err(error);
    }
    let mut text = ptr::null_mut();
    // SAFETY: Windows wrote a `TOKEN_USER` there, whose address lies in `about` too.
    let made = unsafe {
        let user = &*about.as_ptr().cast::<TOKEN_USER>();
        ConvertSidToStringSidW(user.User.Sid, &mut text)
    };
    if made == 0 {
        return failed();
    }
    let person = text_at(text);
    // SAFETY: the text was made for the caller to free, and was copied.
    unsafe { LocalFree(text.cast()) };
    Ok(person.to_string_lossy().into_owned())
}
fn text_at(at: PCWSTR) -> std::ffi::OsString {
    if at.is_null() {
        return Default::default();
    }
    // SAFETY: Windows ends its texts with a zero, and this one lives while it is read.
    let text = unsafe {
        let length = (0..).take_while(|place| *at.add(*place) != 0).count();
        std::slice::from_raw_parts(at, length)
    };
    std::ffi::OsString::from_wide(text)
}
/// Whether the registration that a folder belongs to is this client's, and its name.
fn registration(folder: &Path) -> Option<(bool, String)> {
    let path = whole(folder);
    let mut about = vec![0u64; 9 * 1024];
    let (size, mut used) = ((about.len() * 8) as u32, 0);
    // SAFETY: the path ends with a zero, and `about` is as large as `size` says.
    let told = unsafe {
        let kind = CF_SYNC_ROOT_INFO_STANDARD;
        CfGetSyncRootInfoByPath(
            path.as_ptr(),
            kind,
            about.as_mut_ptr().cast(),
            size,
            &mut used,
        )
    };
    if told < 0 {
        return None;
    }
    // SAFETY: Windows wrote this structure there, with the name behind it.
    let (provider, id) = unsafe {
        let info = &*about.as_ptr().cast::<CF_SYNC_ROOT_STANDARD_INFO>();
        let id = about.as_ptr().cast::<u8>();
        let id = id.add(offset_of!(CF_SYNC_ROOT_STANDARD_INFO, SyncRootIdentity));
        let id = std::slice::from_raw_parts(id, info.SyncRootIdentityLength as usize);
        (info.ProviderName, id.to_vec())
    };
    let end = provider.iter().position(|letter| *letter == 0);
    let provider = String::from_utf16_lossy(&provider[..end.unwrap_or(provider.len())]);
    Some((
        provider == PROVIDER,
        String::from_utf8_lossy(&id).into_owned(),
    ))
}
fn is_root(folder: &Path) -> bool {
    state_of(folder) & CF_PLACEHOLDER_STATE_SYNC_ROOT != 0
}
/// Only NTFS has such files, on a disk of this computer.
fn is_on_ntfs(folder: &Path) -> bool {
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    let path = whole(folder);
    let (mut volume, mut kind) = ([0u16; 300], [0u16; 32]);
    let nothing = ptr::null_mut;
    // SAFETY: the texts end with a zero, the sizes are those of the arrays, and what is not asked for may be null.
    unsafe {
        GetVolumePathNameW(path.as_ptr(), volume.as_mut_ptr(), volume.len() as u32) != 0
            && matches!(GetDriveTypeW(volume.as_ptr()), REMOVABLE | FIXED)
            && GetVolumeInformationW(
                volume.as_ptr(),
                ptr::null_mut(),
                0,
                nothing(),
                nothing(),
                nothing(),
                kind.as_mut_ptr(),
                kind.len() as u32,
            ) != 0
            && text_at(kind.as_ptr()) == "NTFS"
    }
}

fn connect(root: &Path, number: usize) -> io::Result<CF_CONNECTION_KEY> {
    static TABLE: [CF_CALLBACK_REGISTRATION; 3] = [
        CF_CALLBACK_REGISTRATION {
            Type: CF_CALLBACK_TYPE_FETCH_DATA,
            Callback: Some(fetch),
        },
        CF_CALLBACK_REGISTRATION {
            Type: CF_CALLBACK_TYPE_CANCEL_FETCH_DATA,
            Callback: Some(cancel),
        },
        CF_CALLBACK_REGISTRATION {
            Type: CF_CALLBACK_TYPE_NONE,
            Callback: None,
        },
    ];
    let (path, mut connection) = (whole(root), Default::default());
    // The engine never waits for bytes that it would have to fetch itself: it hears an error instead.
    let how = CF_CONNECT_FLAG_REQUIRE_PROCESS_INFO
        | CF_CONNECT_FLAG_REQUIRE_FULL_FILE_PATH
        | CF_CONNECT_FLAG_BLOCK_SELF_IMPLICIT_HYDRATION;
    let context = ptr::without_provenance(number);
    // SAFETY: the path ends with a zero, the table lives as long as the program, and the number is no address.
    done(unsafe {
        CfConnectSyncRoot(path.as_ptr(), TABLE.as_ptr(), context, how, &mut connection)
    })?;
    Ok(connection)
}

/// What Windows answers, as every other call of the system.
fn done(answer: HRESULT) -> io::Result<()> {
    if answer >= 0 {
        return Ok(());
    }
    let code = answer as u32;
    if code >> 16 != 0x8007 {
        return Err(io::Error::other(format!("Windows answered {code:#010x}")));
    }
    Err(match code & 0xffff {
        ERROR_CLOUD_FILE_IN_USE => io::ErrorKind::ResourceBusy.into(),
        code => io::Error::from_raw_os_error(code as i32),
    })
}

// Bytes for programs.

/// Bytes of a file that a program waits for.
struct Ask {
    connection: CF_CONNECTION_KEY,
    transfer: i64,
    request: i64,
    path: PathBuf,
    /// Which version of which entry.
    of: Option<(Id, i64)>,
    size: u64,
    wanted: Range<u64>,
    /// This client itself asks, to have the rest of a file that somebody opened.
    is_own: bool,
    /// Until here it was given.
    given: AtomicU64,
    over: AtomicBool,
}

/// Windows calls this on a thread of its own, which goes on at once.
unsafe extern "system" fn fetch(
    info: *const CF_CALLBACK_INFO,
    parameters: *const CF_CALLBACK_PARAMETERS,
) {
    // SAFETY: Windows gives both whole, and they live until this returns. For this question it is `FetchData`.
    let (info, wanted) = unsafe { (&*info, &(*parameters).Anonymous.FetchData) };
    let Some(root) = root_of(info) else { return };
    let identity = if info.FileIdentity.is_null() {
        &[]
    } else {
        // SAFETY: Windows says how long it is.
        unsafe {
            let length = info.FileIdentityLength as usize;
            std::slice::from_raw_parts(info.FileIdentity.cast::<u8>(), length)
        }
    };
    let mut path = text_at(info.VolumeDosName);
    path.push(text_at(info.NormalizedPath));
    // SAFETY: Windows gives it, since the connection asks for it.
    let process = unsafe { info.ProcessInfo.as_ref() }.map(|process| process.ProcessId);
    let from = wanted.RequiredFileOffset as u64;
    let ask = Arc::new(Ask {
        connection: info.ConnectionKey,
        transfer: info.TransferKey,
        request: info.RequestKey,
        path: path.into(),
        of: read_identity(identity),
        size: info.FileSize as u64,
        wanted: from..from + wanted.RequiredLength as u64,
        is_own: process == Some(std::process::id()),
        given: AtomicU64::new(from),
        over: AtomicBool::new(false),
    });
    lock(&root.asked).push(ask.clone());
    let answering = (root.clone(), ask.clone());
    let thread = thread::Builder::new().name("opening".into());
    let begun = thread.spawn(move || answering.0.answer(&answering.1));
    if begun.is_err() {
        Program::new(&root, &ask).fail(STATUS_CLOUD_FILE_UNSUCCESSFUL);
        root.ends(&ask);
    }
}
/// The program went, or the person ended it in Windows' own window.
unsafe extern "system" fn cancel(
    info: *const CF_CALLBACK_INFO,
    parameters: *const CF_CALLBACK_PARAMETERS,
) {
    // SAFETY: as in `fetch`. For this question it is `Cancel`, of a range.
    let (info, gone) = unsafe { (&*info, (*parameters).Anonymous.Cancel.Anonymous.FetchData) };
    let Some(root) = root_of(info) else { return };
    let from = gone.FileOffset.max(0) as u64;
    let to = match gone.Length {
        ..=0 => u64::MAX,
        length => from + length as u64,
    };
    for ask in lock(&root.asked).iter() {
        // Windows asks for one file several times, for programs and for what they may want next. A question is over
        // where nobody wants any of what is left of it.
        let left = ask.given.load(Ordering::Relaxed)..ask.wanted.end;
        if ask.transfer == info.TransferKey && from <= left.start && left.end <= to {
            ask.over.store(true, Ordering::Relaxed);
        }
    }
}
fn root_of(info: &CF_CALLBACK_INFO) -> Option<Arc<Root>> {
    lock(&ROOTS).get(&info.CallbackContext.addr()).cloned()
}

impl Root {
    fn ends(&self, ask: &Arc<Ask>) {
        lock(&self.asked).retain(|other| !Arc::ptr_eq(other, ask));
    }
    fn answer(self: Arc<Self>, ask: &Arc<Ask>) {
        let service = lock(&self.service).clone();
        let mut program = Program::new(&self, ask);
        let answered = self.wait_for_room(&mut program).and_then(|()| {
            let _leaves = Leaves(&self);
            let (id, revision) = ask.of.as_ref().ok_or(Broken::Overtaken)?;
            let mut opening = Opening::new(&service, id, *revision, &mut program)?;
            opening.give(ask.wanted.clone(), &mut program)
        });
        if let Err(broken) = &answered
            && !ask.over.load(Ordering::Relaxed)
        {
            program.fail(status(broken));
        }
        self.ends(ask);
        match answered {
            Ok(()) if !ask.is_own => self.complete(&ask.path),
            Err(Broken::Overtaken) => {
                // The engine puts right what stands there. Whoever opens it again gets the new one.
                if let Some((id, _)) = &ask.of {
                    (service.tell)(Opened::Overtaken(id.clone()));
                }
            }
            _ => {}
        }
    }
    /// Waits until there is room for one more, and tells Windows that it is waited for.
    fn wait_for_room(&self, program: &mut Program) -> Result<(), Broken> {
        let mut at_work = lock(&self.at_work);
        while *at_work >= FETCHES {
            if !program.still(0) {
                return Err(Broken::Left);
            }
            let waited = self.changed.wait_timeout(at_work, LISTEN);
            at_work = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        *at_work += 1;
        Ok(())
    }
    /// Somebody opened the file, so all of it is to be here. Windows asks for what is missing as for any other.
    fn complete(&self, path: &Path) {
        if !lock(&self.completing).insert(path.to_owned()) {
            return;
        }
        let is_here = open(path, FILE_READ_ATTRIBUTES, SHARED).and_then(|file| {
            // SAFETY: the file is open, and the call waits until it is done.
            done(unsafe { CfHydratePlaceholder(file.as_raw_handle(), 0, -1, 0, ptr::null_mut()) })
        });
        lock(&self.completing).remove(path);
        if is_here.is_ok() && look(path).is_ok_and(|seen| !seen.away) {
            let service = lock(&self.service).clone();
            (service.tell)(Opened::Here(path.to_owned()));
        }
    }
}
struct Leaves<'a>(&'a Root);
impl Drop for Leaves<'_> {
    fn drop(&mut self) {
        *lock(&self.0.at_work) -= 1;
        self.0.changed.notify_one();
    }
}
/// What a program hears instead of bytes. Windows has its own words for each.
fn status(broken: &Broken) -> NTSTATUS {
    match broken {
        Broken::Left => STATUS_CLOUD_FILE_REQUEST_CANCELED,
        Broken::Overtaken => STATUS_CLOUD_FILE_NOT_IN_SYNC,
        Broken::Wrong => STATUS_CLOUD_FILE_VALIDATION_FAILED,
        Broken::Failed(CallError::Offline) => STATUS_CLOUD_FILE_NETWORK_UNAVAILABLE,
        Broken::Failed(CallError::SignedOut) => STATUS_CLOUD_FILE_AUTHENTICATION_FAILED,
        Broken::Failed(CallError::Refused(refused)) if refused.status < 500 => {
            STATUS_CLOUD_FILE_ACCESS_DENIED
        }
        Broken::Failed(_) => STATUS_CLOUD_FILE_UNSUCCESSFUL,
    }
}

/// A program that waits for bytes, behind Windows.
struct Program<'a> {
    root: &'a Root,
    ask: &'a Ask,
    /// What is still to be given, and where it belongs.
    bytes: Vec<u8>,
    at: Option<u64>,
    said: Option<Instant>,
}
impl<'a> Program<'a> {
    fn new(root: &'a Root, ask: &'a Ask) -> Self {
        Self {
            root,
            ask,
            bytes: vec![],
            at: None,
            said: None,
        }
    }
    fn is_over(&self) -> bool {
        self.root.over.load(Ordering::Relaxed) || self.ask.over.load(Ordering::Relaxed)
    }
    /// Bytes, or why there are none from here on.
    fn transfer(&self, from: u64, bytes: Result<&[u8], (NTSTATUS, u64)>) -> io::Result<()> {
        let operation = CF_OPERATION_INFO {
            StructSize: size_of::<CF_OPERATION_INFO>() as u32,
            Type: CF_OPERATION_TYPE_TRANSFER_DATA,
            ConnectionKey: self.ask.connection,
            TransferKey: self.ask.transfer,
            CorrelationVector: ptr::null(),
            SyncStatus: ptr::null(),
            RequestKey: self.ask.request,
        };
        let (status, buffer, length): (_, *const c_void, _) = match bytes {
            Ok(bytes) => (0, bytes.as_ptr().cast(), bytes.len() as u64),
            Err((status, length)) => (status, ptr::null(), length),
        };
        let size = offset_of!(CF_OPERATION_PARAMETERS, Anonymous)
            + size_of::<CF_OPERATION_PARAMETERS_0_0>();
        let mut parameters = CF_OPERATION_PARAMETERS {
            ParamSize: size as u32,
            Anonymous: CF_OPERATION_PARAMETERS_0 {
                TransferData: CF_OPERATION_PARAMETERS_0_0 {
                    Flags: CF_OPERATION_TRANSFER_DATA_FLAG_NONE,
                    CompletionStatus: status,
                    Buffer: buffer,
                    Offset: from as i64,
                    Length: length as i64,
                },
            },
        };
        // SAFETY: both structures are whole, and the bytes live until the call returns.
        done(unsafe { CfExecute(&operation, &mut parameters) })
    }
    /// The program hears an error for what it waits for and did not get.
    fn fail(&self, status: NTSTATUS) {
        let from = self.at.unwrap_or(0).max(self.ask.wanted.start);
        if from < self.ask.wanted.end {
            let left = self.ask.wanted.end - from;
            // Where Windows takes no answer, nobody waits for one.
            let _ = self.transfer(from, Err((status, left)));
        }
    }
}
impl Waits for Program<'_> {
    fn take(&mut self, from: u64, bytes: &[u8]) -> bool {
        // What comes before the first page began was asked for by nobody.
        let begin = *self.at.get_or_insert(from.next_multiple_of(PAGE));
        let skipped = begin.saturating_sub(from).min(bytes.len() as u64) as usize;
        self.bytes.extend_from_slice(&bytes[skipped..]);
        let is_end = begin + self.bytes.len() as u64 >= self.ask.size;
        let much = match self.bytes.len() {
            all if is_end => all,
            all => all - all % PAGE as usize,
        };
        let mut at = begin;
        for part in self.bytes[..much].chunks(AT_ONCE) {
            if self.is_over() || self.transfer(at, Ok(part)).is_err() {
                self.at = Some(at);
                return false;
            }
            at += part.len() as u64;
            self.ask.given.store(at, Ordering::Relaxed);
        }
        self.bytes.drain(..much);
        self.at = Some(at);
        true
    }
    fn still(&mut self, at: u64) -> bool {
        if self.said.is_none_or(|said| said.elapsed() >= SAY_SO) {
            self.said = Some(Instant::now());
            let (all, now) = (self.ask.size as i64, at.min(self.ask.size) as i64);
            // Windows shows it to whoever waits, and goes on waiting.
            // SAFETY: a call with four numbers. Where they mean nothing any more it says so.
            unsafe { CfReportProviderProgress(self.ask.connection, self.ask.transfer, all, now) };
        }
        !self.is_over()
    }
}

// What stands for files.

/// What a file stands for is written at the file itself, by Windows.
fn identity(id: &str, revision: i64) -> String {
    format!("1 {revision} {id}")
}
fn read_identity(identity: &[u8]) -> Option<(Id, i64)> {
    let text = str::from_utf8(identity).ok()?.strip_prefix("1 ")?;
    let (revision, id) = text.split_once(' ')?;
    Some((id.to_owned(), revision.parse().ok()?))
}

/// A file or a folder itself, without its bytes being fetched for it.
fn open(path: &Path, access: u32, share: u32) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(access)
        .share_mode(share)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
}
/// For whoever changes what stands there. A file that is only for reading may not be written in, so the right to
/// change its rights is asked for, which does here too. Asking for its bytes is what keeps others away.
const SHARED: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
const CHANGE: u32 = FILE_READ_DATA | FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES | WRITE_DAC;

fn metadata(entry: &Entry, read_only: bool) -> CF_FS_METADATA {
    /// From 1601 to 1970, in milliseconds.
    const BEFORE: i64 = 11_644_473_600_000;
    let time = (entry.modified_ms.saturating_add(BEFORE)).max(1) * 10_000;
    CF_FS_METADATA {
        BasicInfo: FILE_BASIC_INFO {
            CreationTime: time,
            LastAccessTime: time,
            LastWriteTime: time,
            ChangeTime: time,
            FileAttributes: match read_only {
                true => FILE_ATTRIBUTE_READONLY,
                false => FILE_ATTRIBUTE_NORMAL,
            },
        },
        FileSize: entry.size as i64,
    }
}
struct About {
    /// Which version of which entry it is.
    of: Option<(Id, i64)>,
    /// So many bytes of it are here.
    here: u64,
    /// So many bytes somebody wrote into it since it was in step.
    written: u64,
}
fn about(file: &File) -> Option<About> {
    let mut about = [0u64; 1024];
    let (size, mut used) = (size_of_val(&about) as u32, 0);
    // SAFETY: the file is open, and `about` is as large as `size` says.
    let told = unsafe {
        let kind = CF_PLACEHOLDER_INFO_STANDARD;
        let room = about.as_mut_ptr().cast();
        CfGetPlaceholderInfo(file.as_raw_handle(), kind, room, size, &mut used)
    };
    if told < 0 {
        return None;
    }
    // SAFETY: Windows wrote this structure there, with the identity behind it.
    let (info, identity) = unsafe {
        let info = &*about.as_ptr().cast::<CF_PLACEHOLDER_STANDARD_INFO>();
        let identity = about.as_ptr().cast::<u8>();
        let identity = identity.add(offset_of!(CF_PLACEHOLDER_STANDARD_INFO, FileIdentity));
        let length = info.FileIdentityLength as usize;
        let identity = std::slice::from_raw_parts(identity, length);
        (info, identity)
    };
    Some(About {
        of: read_identity(identity),
        here: info.OnDiskDataSize.max(0) as u64,
        written: info.ModifiedDataSize.max(0) as u64,
    })
}
/// The file is in step with this version. It becomes one of Windows' own where it is an ordinary one.
fn agrees(
    file: &File,
    identity: &str,
    metadata: Option<&CF_FS_METADATA>,
    without_bytes: bool,
) -> io::Result<()> {
    let (handle, nothing) = (file.as_raw_handle(), ptr::null_mut());
    let (name, length) = (identity.as_ptr().cast(), identity.len() as u32);
    if about(file).is_none() {
        let how = CF_CONVERT_FLAG_MARK_IN_SYNC;
        // SAFETY: the file is open, and the identity lives until the call returns.
        done(unsafe {
            CfConvertToPlaceholder(handle, name, length, how, ptr::null_mut(), nothing)
        })?;
        if !without_bytes && metadata.is_none() {
            return Ok(());
        }
    }
    let mut how = CF_UPDATE_FLAG_MARK_IN_SYNC;
    if without_bytes {
        how |= CF_UPDATE_FLAG_DEHYDRATE;
    }
    let metadata = metadata.map_or(ptr::null(), ptr::from_ref);
    // SAFETY: as before, and what is not said is null.
    done(unsafe {
        CfUpdatePlaceholder(
            handle,
            metadata,
            name,
            length,
            ptr::null(),
            0,
            how,
            ptr::null_mut(),
            nothing,
        )
    })
}
fn pin(file: &File, pin: Pin) -> io::Result<()> {
    let state = match pin {
        Pin::None => CF_PIN_STATE_UNSPECIFIED,
        Pin::Kept => CF_PIN_STATE_PINNED,
        Pin::Freed => CF_PIN_STATE_UNPINNED,
    };
    // SAFETY: the file is open.
    done(unsafe {
        CfSetPinState(
            file.as_raw_handle(),
            state,
            CF_SET_PIN_FLAG_NONE,
            ptr::null_mut(),
        )
    })
}

impl Stands for Placeholders {
    fn make(&self, path: &Path, of: &Entry, read_only: bool) -> io::Result<()> {
        let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(io::ErrorKind::InvalidFilename.into());
        };
        let (folder, name) = (whole(folder), whole(Path::new(name)));
        let identity = identity(&of.id, of.revision);
        let mut new = CF_PLACEHOLDER_CREATE_INFO {
            RelativeFileName: name.as_ptr(),
            FsMetadata: metadata(of, read_only),
            FileIdentity: identity.as_ptr().cast(),
            FileIdentityLength: identity.len() as u32,
            Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC,
            Result: 0,
            CreateUsn: 0,
        };
        let how = CF_CREATE_FLAG_NONE;
        // SAFETY: the texts end with a zero, and everything lives until the call returns.
        let made =
            unsafe { CfCreatePlaceholders(folder.as_ptr(), &mut new, 1, how, ptr::null_mut()) };
        done(new.Result)?;
        done(made)
    }
    fn renew(&self, path: &Path, of: &Entry, read_only: bool) -> io::Result<()> {
        let file = open(path, CHANGE, 0)?;
        if about(&file).is_none_or(|about| about.written > 0) {
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        let identity = identity(&of.id, of.revision);
        agrees(&file, &identity, Some(&metadata(of, read_only)), true)
    }
    fn of(&self, path: &Path) -> Option<(Id, i64)> {
        about(&open(path, FILE_READ_ATTRIBUTES, SHARED).ok()?)?.of
    }
    fn empty(&self, path: &Path) -> io::Result<()> {
        let is_partly_here =
            |file: &File| about(file).is_some_and(|about| about.here > 0 && about.written == 0);
        if !is_partly_here(&open(path, FILE_READ_ATTRIBUTES, SHARED)?) {
            return Ok(());
        }
        let file = open(path, CHANGE, 0)?;
        if !is_partly_here(&file) || !look(path)?.away {
            return Ok(());
        }
        let (handle, how) = (file.as_raw_handle(), CF_DEHYDRATE_FLAG_NONE);
        // SAFETY: the file is open, and the call waits until it is done.
        done(unsafe { CfDehydratePlaceholder(handle, 0, -1, how, ptr::null_mut()) })
    }
    fn is_written(&self, path: &Path) -> bool {
        let file = open(path, FILE_READ_ATTRIBUTES, SHARED);
        file.is_ok_and(|file| about(&file).is_some_and(|about| about.written > 0))
    }
    fn free(&self, path: &Path, id: &str, revision: i64, seen: &Seen) -> io::Result<()> {
        let file = open(path, CHANGE, 0)?;
        if look(path)? != *seen {
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        let identity = identity(id, revision);
        agrees(&file, &identity, None, false)?;
        // Windows gives up no file that is always to be here.
        if look(path)?.pin == Pin::Kept {
            pin(&file, Pin::None)?;
        }
        agrees(&file, &identity, None, true).map_err(|error| match error.raw_os_error() {
            Some(code) if code as u32 == ERROR_CLOUD_FILE_PINNED => {
                io::ErrorKind::ResourceBusy.into()
            }
            _ => error,
        })
    }
    fn mark(
        &self,
        path: &Path,
        id: &str,
        revision: i64,
        wanted: Pin,
        seen: Option<&Seen>,
    ) -> io::Result<()> {
        // Others may read a file meanwhile, and nobody may write in it.
        let share = match seen {
            Some(_) => FILE_SHARE_READ | FILE_SHARE_DELETE,
            None => SHARED,
        };
        let file = open(path, CHANGE, share)?;
        let now = look(path)?;
        if now.kind == Kind::File && seen != Some(&now) {
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        agrees(&file, &identity(id, revision), None, false)?;
        if now.pin != wanted {
            pin(&file, wanted)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_file_stands_for_is_read_as_it_was_written() {
        let written = identity("a-b 1", 7);
        assert_eq!(read_identity(written.as_bytes()), Some(("a-b 1".into(), 7)));
        assert_eq!(read_identity(b"2 7 a"), None);
        assert_eq!(read_identity(b"another program"), None);
    }
}
