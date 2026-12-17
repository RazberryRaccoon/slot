//! One rc_client for the whole app, offline first.
//!
//! rc_client asks for server calls through `server_call`; a worker thread answers them. When the
//! server can't be reached the worker answers from the card instead: cached achievement sets,
//! your unlocks (the server's last list plus everything earned here), and for an unlock a
//! "yes" after writing it to `unlocks.txt`, which `pump` later sends with its real time.
//! Answers are handed back to rc_client on the thread that calls `pump`.
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::ffi;
use crate::store::{LocalUnlock, Store};

/// How slot reaches the server (ureq in the app, a script in tests).
pub trait Transport: Send + Sync + 'static {
    /// POST when `post` is set, else GET. `Err` = no answer at all (offline, timeout).
    fn send(
        &self,
        url: &str,
        post: Option<&str>,
        content_type: Option<&str>,
        user_agent: &str,
    ) -> Result<(u16, Vec<u8>), String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Standard,
    Missable,
    /// A story milestone.
    Progression,
    /// Seeing the ending.
    Win,
}

impl Kind {
    fn of(t: u8) -> Kind {
        match t {
            ffi::TYPE_MISSABLE => Kind::Missable,
            ffi::TYPE_PROGRESSION => Kind::Progression,
            ffi::TYPE_WIN => Kind::Win,
            _ => Kind::Standard,
        }
    }

    pub fn from_name(name: &str) -> Kind {
        match name {
            "missable" => Kind::Missable,
            "progression" => Kind::Progression,
            "win_condition" => Kind::Win,
            _ => Kind::Standard,
        }
    }

    /// Counts towards the story milestones.
    pub fn is_story(self) -> bool {
        matches!(self, Kind::Progression | Kind::Win)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Achievement {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub points: u32,
    pub kind: Kind,
    pub unlocked: bool,
    /// Unix time, 0 when unknown.
    pub unlock_time: i64,
    pub badge: String,
    pub measured_percent: f32,
    /// Share of the game's players (casual) who have earned it, 0-100.
    pub rarity: f32,
}

impl Achievement {
    fn from_c(a: &ffi::slot_ra_ach) -> Achievement {
        let badge: Vec<u8> = a
            .badge_name
            .iter()
            .take_while(|c| **c != 0)
            .map(|c| *c as u8)
            .collect();
        Achievement {
            id: a.id,
            title: cstr(a.title),
            description: cstr(a.description),
            points: a.points,
            kind: Kind::of(a.type_),
            unlocked: a.unlocked != 0,
            unlock_time: a.unlock_time,
            badge: String::from_utf8_lossy(&badge).into_owned(),
            measured_percent: a.measured_percent,
            rarity: a.rarity,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    LoggedIn {
        user: String,
    },
    LoginFailed {
        message: String,
    },
    GameLoaded {
        game: u32,
        title: String,
    },
    /// No achievements for this ROM (unknown hash, or none made), or the load failed.
    GameFailed {
        message: String,
    },
    Unlocked(Achievement),
    /// Every achievement of the game earned.
    Mastered,
    /// A server problem rc_client won't retry.
    ServerError(String),
    /// Unlocks earned offline reached the server.
    Synced(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub total: u32,
    pub unlocked: u32,
    pub points: u32,
    pub points_unlocked: u32,
}

fn cstr(p: *const c_char) -> String {
    match p.is_null() {
        true => String::new(),
        false => unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned(),
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// `a=1&b=x` → map (values are plain: ids, hashes, tokens).
fn params(post: &str) -> HashMap<String, String> {
    post.split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

struct Request {
    url: String,
    post: Option<String>,
    content_type: Option<String>,
}

enum Job {
    /// One of rc_client's calls: answer it.
    Server {
        req: Request,
        callback: ffi::ServerCallback,
        data: usize,
    },
    /// A late award for an offline unlock.
    Award {
        req: Request,
        achievement: u32,
    },
    /// Fetch a game's sets and your unlocks for the card.
    Prefetch {
        hash: String,
    },
    Stop,
}

struct Done {
    callback: ffi::ServerCallback,
    data: usize,
    status: c_int,
    body: Vec<u8>,
}

struct Shared {
    store: Store,
    transport: Arc<dyn Transport>,
    user_agent: Mutex<String>,
    jobs: Mutex<mpsc::Sender<Job>>,
    done: Mutex<Vec<Done>>,
    events: Mutex<Vec<Event>>,
    regions: AtomicPtr<c_void>,
    /// The last request got an answer.
    online: AtomicBool,
    /// (user, token) once logged in; used by the worker for awards and prefetches.
    account: Mutex<Option<(String, String)>>,
    /// The game rc_client has loaded: (game id, hash).
    game: Mutex<Option<(u32, String)>>,
    awarding: AtomicBool,
    /// Badge pictures waiting to be downloaded, for the badge threads.
    badges: Mutex<BadgeQueue>,
    badges_ready: Condvar,
}

/// Badges to download: the game being looked at first, then the rest in the order their
/// lists arrived. Each name is queued once per run.
#[derive(Default)]
struct BadgeQueue {
    first: VecDeque<String>,
    rest: VecDeque<String>,
    queued: HashSet<String>,
    /// The badges already on the card (file names), listed once by a badge thread: checking
    /// thousands of files one by one is slow on the card.
    have: Option<HashSet<String>>,
    /// A badge thread is making that listing: the others wait for it, so nothing already on
    /// the card gets downloaded again.
    listing: bool,
    /// A ROM hash whose badges should come first: the shelf leaves it here and returns at once;
    /// a badge thread does the reading.
    focus: Option<String>,
    stop: bool,
}

/// What a badge thread does next.
enum BadgeJob {
    List,
    Focus(String),
    Get(String),
}

/// How long a game's achievement list (and the unlocks fetched with it) stays on the card before
/// slot asks for it again.
const LIST_FRESH: Duration = Duration::from_secs(7 * 24 * 3600);

/// How many badges download at once: small pictures, so the wait is mostly round trips.
const BADGE_THREADS: usize = 4;

impl Shared {
    fn event(&self, e: Event) {
        self.events.lock().unwrap().push(e);
    }

    fn send(&self, req: &Request) -> Result<(u16, Vec<u8>), String> {
        let ua = self.user_agent.lock().unwrap().clone();
        let r = self.transport.send(
            &req.url,
            req.post.as_deref(),
            req.content_type.as_deref(),
            &ua,
        );
        self.online.store(r.is_ok(), Ordering::SeqCst);
        r
    }

    /// Answer one of rc_client's calls: from the server, else from the card.
    fn answer(&self, req: &Request) -> (c_int, Vec<u8>) {
        let p = params(req.post.as_deref().unwrap_or(""));
        let r = p.get("r").map(String::as_str).unwrap_or("");
        let num = |k: &str| p.get(k).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        if r == "awardachievement" {
            let game = self.game.lock().unwrap().clone();
            let (game, hash) = game.unwrap_or((0, p.get("m").cloned().unwrap_or_default()));
            let _ = self.store.record_unlock(&LocalUnlock {
                game,
                achievement: num("a"),
                when: now(),
                hash,
                synced: false,
            });
        }
        match self.send(req) {
            Ok((status, body)) => {
                self.remember(r, &p, status, &body);
                (status as c_int, body)
            }
            Err(_) => self.offline(r, &p),
        }
    }

    /// Keep what the server said that slot needs offline.
    fn remember(&self, r: &str, p: &HashMap<String, String>, status: u16, body: &[u8]) {
        let json = || serde_json::from_slice::<serde_json::Value>(body).ok();
        let ok = |v: &serde_json::Value| v["Success"].as_bool() == Some(true);
        match r {
            "achievementsets" if status == 200 => {
                if let (Some(v), Some(m)) = (json(), p.get("m")) {
                    if ok(&v) {
                        self.store.cache(&format!("sets_{m}"), body);
                    }
                }
            }
            "startsession" if status == 200 => {
                if let Some(v) = json().filter(ok) {
                    let ids: Vec<u32> = v["Unlocks"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|u| u["ID"].as_u64().map(|i| i as u32))
                        .collect();
                    if let Some(g) = p.get("g").and_then(|g| g.parse().ok()) {
                        self.store.set_server_unlocks(g, &ids);
                    }
                }
            }
            "awardachievement" => {
                // the server has decided either way (awarded, already had it, or refused)
                if let Some(a) = p.get("a").and_then(|a| a.parse().ok()) {
                    self.store.mark_synced(a);
                }
            }
            _ => {}
        }
    }

    /// No answer from the server: what the card knows.
    fn offline(&self, r: &str, p: &HashMap<String, String>) -> (c_int, Vec<u8>) {
        let yes = |v: serde_json::Value| (200, v.to_string().into_bytes());
        match r {
            "login2" => {
                let account = self.store.account();
                match (account, p.get("u")) {
                    (Some((user, token)), Some(u)) if user.eq_ignore_ascii_case(u) => {
                        yes(serde_json::json!({
                            "Success": true, "User": user, "Token": token,
                            "Score": 0, "SoftcoreScore": 0, "Messages": 0
                        }))
                    }
                    _ => (ffi::RETRYABLE_CLIENT_ERROR, Vec::new()),
                }
            }
            "achievementsets" => match p
                .get("m")
                .and_then(|m| self.store.cached(&format!("sets_{m}")))
            {
                Some(body) => (200, body),
                None => (ffi::RETRYABLE_CLIENT_ERROR, Vec::new()),
            },
            "startsession" => {
                let game = p.get("g").and_then(|g| g.parse().ok()).unwrap_or(0);
                let local: HashMap<u32, i64> = self
                    .store
                    .local_unlocks()
                    .into_iter()
                    .filter(|u| u.game == game)
                    .map(|u| (u.achievement, u.when))
                    .collect();
                let unlocks: Vec<serde_json::Value> = self
                    .store
                    .unlocked(game)
                    .into_iter()
                    .map(|id| serde_json::json!({"ID": id, "When": local.get(&id).copied().unwrap_or(0)}))
                    .collect();
                yes(serde_json::json!({
                    "Success": true, "Unlocks": unlocks, "HardcoreUnlocks": [], "ServerNow": now()
                }))
            }
            "awardachievement" => yes(serde_json::json!({
                "Success": true,
                "AchievementID": p.get("a").and_then(|a| a.parse::<u32>().ok()).unwrap_or(0)
            })),
            "ping" | "submitlbentry" => yes(serde_json::json!({"Success": true})),
            _ => (ffi::RETRYABLE_CLIENT_ERROR, Vec::new()),
        }
    }

    fn prefetch(&self, hash: &str) {
        let Some((user, token)) = self.account.lock().unwrap().clone() else {
            return;
        };
        // a list on the card that's under a week old is good enough: Wi-Fi stays quiet and the
        // card isn't rewritten for every game each time slot starts
        if self
            .store
            .cached_age(&format!("sets_{hash}"))
            .is_some_and(|age| age < LIST_FRESH)
        {
            return;
        }
        let Some(req) = build(|u, p| unsafe {
            let (cu, ct, ch) = (cs(&user), cs(&token), cs(hash));
            ffi::slot_ra_sets_request(cu.as_ptr(), ct.as_ptr(), ch.as_ptr(), u, p)
        }) else {
            return;
        };
        let Ok((200, body)) = self.send(&req) else {
            return;
        };
        let Some(v) = serde_json::from_slice::<serde_json::Value>(&body).ok() else {
            return;
        };
        if v["Success"].as_bool() != Some(true) {
            return;
        }
        self.store.cache(&format!("sets_{hash}"), &body);
        self.fetch_badges(&v);
        let Some(game) = v["GameId"].as_u64().map(|g| g as u32).filter(|g| *g > 0) else {
            return;
        };
        let Some(req) = build(|u, p| unsafe {
            let (cu, ct) = (cs(&user), cs(&token));
            ffi::slot_ra_unlocks_request(cu.as_ptr(), ct.as_ptr(), game, u, p)
        }) else {
            return;
        };
        if let Ok((200, body)) = self.send(&req) {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&body) {
                if v["Success"].as_bool() == Some(true) {
                    let ids: Vec<u32> = v["UserUnlocks"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|i| i.as_u64().map(|i| i as u32))
                        .collect();
                    self.store.set_server_unlocks(game, &ids);
                }
            }
        }
    }
}

impl Shared {
    /// Every badge of a set, onto the card (once each), for the in-game Achievements page.
    fn fetch_badges(&self, sets: &serde_json::Value) {
        self.queue_badges(badge_names(sets), false);
    }

    /// Queue badges that aren't on the card yet; `first` puts them ahead of everything waiting.
    /// Never touches the card: whether a badge is there comes from the listing in memory.
    fn queue_badges(&self, names: Vec<String>, first: bool) {
        let mut q = self.badges.lock().unwrap();
        let mut added = Vec::new();
        for name in names {
            let on_card = q
                .have
                .as_ref()
                .is_some_and(|h| h.contains(&self.store.badge_file(&name)));
            if name.is_empty() || on_card {
                continue;
            }
            if first {
                // move it to the front, even if it was already waiting further back
                q.rest.retain(|n| *n != name);
                q.first.retain(|n| *n != name);
                q.queued.insert(name.clone());
                added.push(name);
            } else if q.queued.insert(name.clone()) {
                q.rest.push_back(name);
            }
        }
        for name in added.into_iter().rev() {
            q.first.push_front(name);
        }
        drop(q);
        self.badges_ready.notify_all();
    }
}

/// Where RetroAchievements keeps badge pictures (public, no sign-in needed).
pub const BADGE_URL: &str = "https://media.retroachievements.org/Badge/";

fn cs(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Run one of the shim's request builders and take its strings.
fn build(f: impl FnOnce(*mut *mut c_char, *mut *mut c_char) -> c_int) -> Option<Request> {
    let mut url: *mut c_char = ptr::null_mut();
    let mut post: *mut c_char = ptr::null_mut();
    let ok = f(&mut url, &mut post) != 0;
    let take = |p: *mut c_char| {
        (!p.is_null()).then(|| {
            let s = cstr(p);
            unsafe { ffi::slot_ra_free(p) };
            s
        })
    };
    let (url, post) = (take(url), take(post));
    match ok {
        true => Some(Request {
            url: url?,
            post,
            content_type: Some("application/x-www-form-urlencoded".into()),
        }),
        false => None,
    }
}

fn badge_names(sets: &serde_json::Value) -> Vec<String> {
    sets["Sets"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|s| s["Achievements"].as_array().into_iter().flatten())
        .filter_map(|a| a["BadgeName"].as_str().map(str::to_string))
        .collect()
}

/// One of the badge threads: download queued badges until told to stop. Offline, it drops the
/// queue (the next prefetch with Wi-Fi on queues what's still missing).
fn badge_worker(shared: Arc<Shared>) {
    loop {
        let job = {
            let mut q = shared.badges.lock().unwrap();
            loop {
                if q.stop {
                    return;
                }
                let work = q.focus.is_some() || !q.first.is_empty() || !q.rest.is_empty();
                if q.have.is_none() && !q.listing && work {
                    // claim the listing so only one thread does it
                    q.listing = true;
                    break BadgeJob::List;
                }
                if q.have.is_none() {
                    q = shared.badges_ready.wait(q).unwrap();
                    continue;
                }
                if let Some(h) = q.focus.take() {
                    break BadgeJob::Focus(h);
                }
                if let Some(n) = q.first.pop_front().or_else(|| q.rest.pop_front()) {
                    break BadgeJob::Get(n);
                }
                q = shared.badges_ready.wait(q).unwrap();
            }
        };
        let name = match job {
            BadgeJob::List => {
                let have = shared.store.badge_files();
                let mut q = shared.badges.lock().unwrap();
                // anything queued before the listing finished and already there: drop it
                let store = &shared.store;
                q.first.retain(|n| !have.contains(&store.badge_file(n)));
                q.rest.retain(|n| !have.contains(&store.badge_file(n)));
                q.have = Some(have);
                q.listing = false;
                drop(q);
                shared.badges_ready.notify_all();
                continue;
            }
            BadgeJob::Focus(hash) => {
                if let Some(v) = shared
                    .store
                    .cached(&format!("sets_{hash}"))
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                {
                    shared.queue_badges(badge_names(&v), true);
                }
                continue;
            }
            BadgeJob::Get(name) => name,
        };
        let req = Request {
            url: format!("{BADGE_URL}{name}.png"),
            post: None,
            content_type: None,
        };
        // one retry: a single dropped request shouldn't stop the rest
        let answer = shared.send(&req).or_else(|_| {
            std::thread::sleep(Duration::from_secs(1));
            shared.send(&req)
        });
        match answer {
            Ok((200, png)) if png.starts_with(b"\x89PNG") => {
                shared.store.save_badge(&name, &png);
                let file = shared.store.badge_file(&name);
                if let Some(have) = shared.badges.lock().unwrap().have.as_mut() {
                    have.insert(file);
                }
            }
            Ok(_) => {}
            Err(_) => {
                let mut q = shared.badges.lock().unwrap();
                q.first.clear();
                q.rest.clear();
                q.queued.clear();
            }
        }
    }
}

fn worker(shared: Arc<Shared>, jobs: mpsc::Receiver<Job>) {
    while let Ok(job) = jobs.recv() {
        match job {
            Job::Server {
                req,
                callback,
                data,
            } => {
                let (status, body) = shared.answer(&req);
                shared.done.lock().unwrap().push(Done {
                    callback,
                    data,
                    status,
                    body,
                });
            }
            Job::Award { req, achievement } => {
                if let Ok((_, body)) = shared.send(&req) {
                    let v = serde_json::from_slice::<serde_json::Value>(&body).ok();
                    let ok = v.as_ref().and_then(|v| v["Success"].as_bool()) == Some(true);
                    shared.store.mark_synced(achievement);
                    if ok {
                        shared.event(Event::Synced(1));
                    }
                }
                shared.awarding.store(false, Ordering::SeqCst);
            }
            Job::Prefetch { hash } => shared.prefetch(&hash),
            Job::Stop => break,
        }
    }
}

unsafe fn shared_of<'a>(client: *const ffi::rc_client_t) -> Option<&'a Shared> {
    let p = ffi::rc_client_get_userdata(client) as *const Shared;
    p.as_ref()
}

unsafe extern "C" fn server_call(
    request: *const ffi::rc_api_request_t,
    callback: ffi::ServerCallback,
    data: *mut c_void,
    client: *mut ffi::rc_client_t,
) {
    let Some(shared) = shared_of(client) else {
        return;
    };
    let r = &*request;
    let opt = |p: *const c_char| (!p.is_null()).then(|| cstr(p));
    let req = Request {
        url: cstr(r.url),
        post: opt(r.post_data),
        content_type: opt(r.content_type),
    };
    let _ = shared.jobs.lock().unwrap().send(Job::Server {
        req,
        callback,
        data: data as usize,
    });
}

unsafe extern "C" fn read_memory(
    address: u32,
    buffer: *mut u8,
    n: u32,
    client: *mut ffi::rc_client_t,
) -> u32 {
    let Some(shared) = shared_of(client) else {
        return 0;
    };
    let regions = shared.regions.load(Ordering::Acquire);
    if regions.is_null() {
        return 0;
    }
    ffi::slot_ra_regions_read(regions, address, buffer, n)
}

unsafe extern "C" fn on_event(event: *const ffi::rc_client_event_t, client: *mut ffi::rc_client_t) {
    let Some(shared) = shared_of(client) else {
        return;
    };
    let mut id = 0u32;
    let mut error: *const c_char = ptr::null();
    match ffi::slot_ra_event(event, &mut id, &mut error) {
        ffi::EVENT_ACHIEVEMENT_TRIGGERED => {
            let mut a = std::mem::zeroed::<ffi::slot_ra_ach>();
            if ffi::slot_ra_achievement(client, id, &mut a) != 0 {
                shared.event(Event::Unlocked(Achievement::from_c(&a)));
            }
        }
        ffi::EVENT_GAME_COMPLETED => shared.event(Event::Mastered),
        ffi::EVENT_SERVER_ERROR => shared.event(Event::ServerError(cstr(error))),
        _ => {}
    }
}

/// What a login or game load was for, carried through rc_client's callback.
enum Pending {
    Login { user: String, by_password: bool },
    Load { hash: String },
}

struct Call {
    shared: *const Shared,
    what: Pending,
}

unsafe extern "C" fn on_done(
    result: c_int,
    message: *const c_char,
    client: *mut ffi::rc_client_t,
    userdata: *mut c_void,
) {
    let call = Box::from_raw(userdata as *mut Call);
    let shared = &*call.shared;
    match call.what {
        Pending::Login { user, by_password } => match result == ffi::RC_OK {
            true => {
                let mut token: *const c_char = ptr::null();
                let name = cstr(ffi::slot_ra_user(client, &mut token));
                let token = cstr(token);
                let name = if name.is_empty() { user } else { name };
                if by_password || shared.store.account().is_none() {
                    let _ = shared.store.set_account(&name, &token);
                }
                *shared.account.lock().unwrap() = Some((name.clone(), token));
                shared.event(Event::LoggedIn { user: name });
            }
            false => shared.event(Event::LoginFailed {
                message: cstr(message),
            }),
        },
        Pending::Load { hash } => {
            let mut title: *const c_char = ptr::null();
            let mut h: *const c_char = ptr::null();
            let game = ffi::slot_ra_game(client, &mut title, &mut h);
            match result == ffi::RC_OK && game != 0 {
                true => {
                    *shared.game.lock().unwrap() = Some((game, hash));
                    shared.event(Event::GameLoaded {
                        game,
                        title: cstr(title),
                    });
                }
                false => shared.event(Event::GameFailed {
                    message: cstr(message),
                }),
            }
        }
    }
}

/// The current core's plain memory (save RAM id 0, system RAM id 2) for cores without a map.
static FALLBACK: Mutex<[(usize, usize); 4]> = Mutex::new([(0, 0); 4]);

unsafe extern "C" fn core_memory(id: u32, info: *mut ffi::CoreMemoryInfo) {
    let (data, size) = FALLBACK
        .lock()
        .map(|f| f.get(id as usize).copied().unwrap_or((0, 0)))
        .unwrap_or((0, 0));
    *info = ffi::CoreMemoryInfo {
        data: data as *mut u8,
        size,
    };
}

pub use ffi::MemoryDescriptor;

/// The game's memory as the core shows it, for rc_client's reads.
pub struct CoreMemory<'a> {
    /// The core's `SET_MEMORY_MAPS` descriptors, when it gave them.
    pub map: &'a [MemoryDescriptor],
    /// `retro_get_memory_data` for SYSTEM_RAM.
    pub system_ram: Option<(*mut u8, usize)>,
    /// ... and SAVE_RAM.
    pub save_ram: Option<(*mut u8, usize)>,
}

/// The running game's memory, read by RetroAchievements' addresses; no account needed. The
/// core it was made from must outlive it.
pub struct MemoryView(*mut c_void);

impl MemoryView {
    pub fn new(mem: &CoreMemory, console_id: u32) -> Option<MemoryView> {
        let regions = regions_of(mem, console_id);
        (!regions.is_null()).then_some(MemoryView(regions))
    }

    /// `len` bytes from `addr`, or nothing when the core doesn't show all of them.
    pub fn read(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        let mut out = vec![0u8; len as usize];
        let got = unsafe { ffi::slot_ra_regions_read(self.0, addr, out.as_mut_ptr(), len) };
        (got == len).then_some(out)
    }
}

impl Drop for MemoryView {
    fn drop(&mut self) {
        unsafe { ffi::slot_ra_regions_free(self.0) };
    }
}

fn regions_of(mem: &CoreMemory, console_id: u32) -> *mut c_void {
    if let Ok(mut f) = FALLBACK.lock() {
        *f = [(0, 0); 4];
        if let Some((p, n)) = mem.save_ram {
            f[0] = (p as usize, n);
        }
        if let Some((p, n)) = mem.system_ram {
            f[2] = (p as usize, n);
        }
    }
    let map = ffi::MemoryMap {
        descriptors: mem.map.as_ptr(),
        num_descriptors: mem.map.len() as u32,
    };
    let mmap = match mem.map.is_empty() {
        true => ptr::null(),
        false => &map as *const _,
    };
    unsafe { ffi::slot_ra_regions_new(mmap, core_memory, console_id) }
}

pub struct Ra {
    client: NonNull<ffi::rc_client_t>,
    shared: Arc<Shared>,
    worker: Option<std::thread::JoinHandle<()>>,
    last_award: Mutex<Option<Instant>>,
}

// rc_client guards its own state with a mutex; slot calls it from the emulator thread
// (do_frame) and the app thread (everything else).
unsafe impl Send for Ra {}
unsafe impl Sync for Ra {}

impl Ra {
    /// `app` = "slot/1.16.0.5": rcheevos adds its own part to the user agent.
    pub fn new(store: Store, transport: Arc<dyn Transport>, app: &str) -> Ra {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared {
            store,
            transport,
            user_agent: Mutex::new(app.to_string()),
            jobs: Mutex::new(tx),
            done: Mutex::new(Vec::new()),
            events: Mutex::new(Vec::new()),
            regions: AtomicPtr::new(ptr::null_mut()),
            online: AtomicBool::new(false),
            account: Mutex::new(None),
            game: Mutex::new(None),
            awarding: AtomicBool::new(false),
            badges: Mutex::new(BadgeQueue::default()),
            badges_ready: Condvar::new(),
        });
        let client = unsafe { ffi::rc_client_create(read_memory, server_call) };
        let client = NonNull::new(client).expect("rc_client_create");
        unsafe {
            ffi::rc_client_set_userdata(client.as_ptr(), Arc::as_ptr(&shared) as *mut c_void);
            ffi::rc_client_set_event_handler(client.as_ptr(), on_event);
            // casual mode only, always: save states and rewind stay allowed
            ffi::rc_client_set_hardcore_enabled(client.as_ptr(), 0);
            let mut clause = vec![0 as c_char; 64];
            let n = ffi::rc_client_get_user_agent_clause(client.as_ptr(), clause.as_mut_ptr(), 64);
            if n > 0 {
                let clause = cstr(clause.as_ptr());
                *shared.user_agent.lock().unwrap() = format!("{app} {clause}");
            }
        }
        for i in 0..BADGE_THREADS {
            let b = shared.clone();
            let _ = std::thread::Builder::new()
                .name(format!("ra-badges-{i}"))
                .spawn(move || badge_worker(b));
        }
        let w = shared.clone();
        let worker = std::thread::Builder::new()
            .name("ra".into())
            .spawn(move || worker(w, rx))
            .ok();
        Ra {
            client,
            shared,
            worker,
            last_award: Mutex::new(None),
        }
    }

    fn c(&self) -> *mut ffi::rc_client_t {
        self.client.as_ptr()
    }

    pub fn store(&self) -> &Store {
        &self.shared.store
    }

    pub fn user_agent(&self) -> String {
        self.shared.user_agent.lock().unwrap().clone()
    }

    /// The last request reached the server.
    pub fn online(&self) -> bool {
        self.shared.online.load(Ordering::SeqCst)
    }

    /// Log in with the token on the card, if there is one. Offline this still works.
    pub fn resume(&self) -> bool {
        let Some((user, token)) = self.shared.store.account() else {
            return false;
        };
        let call = Box::new(Call {
            shared: Arc::as_ptr(&self.shared),
            what: Pending::Login {
                user: user.clone(),
                by_password: false,
            },
        });
        let (u, t) = (cs(&user), cs(&token));
        unsafe {
            ffi::rc_client_begin_login_with_token(
                self.c(),
                u.as_ptr(),
                t.as_ptr(),
                on_done,
                Box::into_raw(call) as *mut c_void,
            );
        }
        true
    }

    /// Log in with a password (from Gamebit). Only the token it returns is kept.
    pub fn login(&self, user: &str, password: &str) {
        let call = Box::new(Call {
            shared: Arc::as_ptr(&self.shared),
            what: Pending::Login {
                user: user.to_string(),
                by_password: true,
            },
        });
        let (u, p) = (cs(user), cs(password));
        unsafe {
            ffi::rc_client_begin_login_with_password(
                self.c(),
                u.as_ptr(),
                p.as_ptr(),
                on_done,
                Box::into_raw(call) as *mut c_void,
            );
        }
    }

    pub fn logout(&self) {
        unsafe { ffi::rc_client_logout(self.c()) };
        self.shared.store.forget_account();
        *self.shared.account.lock().unwrap() = None;
    }

    pub fn user(&self) -> Option<String> {
        self.shared
            .account
            .lock()
            .unwrap()
            .as_ref()
            .map(|a| a.0.clone())
    }

    /// Point rc_client at the running core's memory. Call after the ROM loads, before
    /// `load_game`; the pointers must stay valid until `unload_game`.
    pub fn attach_memory(&self, mem: &CoreMemory, console_id: u32) -> bool {
        let regions = regions_of(mem, console_id);
        let old = self.shared.regions.swap(regions, Ordering::AcqRel);
        if !old.is_null() {
            unsafe { ffi::slot_ra_regions_free(old) };
        }
        !regions.is_null()
    }

    /// Start a game by its ROM's RetroAchievements hash. The answer comes as an event.
    pub fn load_game(&self, hash: &str) {
        let call = Box::new(Call {
            shared: Arc::as_ptr(&self.shared),
            what: Pending::Load {
                hash: hash.to_string(),
            },
        });
        let h = cs(hash);
        unsafe {
            ffi::rc_client_begin_load_game(
                self.c(),
                h.as_ptr(),
                on_done,
                Box::into_raw(call) as *mut c_void,
            );
        }
    }

    pub fn game_loaded(&self) -> bool {
        unsafe { ffi::rc_client_is_game_loaded(self.c()) != 0 }
    }

    pub fn unload_game(&self) {
        unsafe { ffi::rc_client_unload_game(self.c()) };
        *self.shared.game.lock().unwrap() = None;
        let old = self.shared.regions.swap(ptr::null_mut(), Ordering::AcqRel);
        if !old.is_null() {
            unsafe { ffi::slot_ra_regions_free(old) };
        }
    }

    /// After every emulated frame, on the emulator's thread.
    pub fn do_frame(&self) {
        unsafe { ffi::rc_client_do_frame(self.c()) };
    }

    /// When the game is paused or there's none: keeps the session alive.
    pub fn idle(&self) {
        unsafe { ffi::rc_client_idle(self.c()) };
    }

    pub fn reset(&self) {
        unsafe { ffi::rc_client_reset(self.c()) };
    }

    /// Achievement progress to keep in a save state.
    pub fn progress(&self) -> Vec<u8> {
        let n = unsafe { ffi::rc_client_progress_size(self.c()) };
        let mut buf = vec![0u8; n];
        let ok = n > 0
            && unsafe { ffi::rc_client_serialize_progress_sized(self.c(), buf.as_mut_ptr(), n) }
                == ffi::RC_OK;
        if ok {
            buf
        } else {
            Vec::new()
        }
    }

    pub fn restore_progress(&self, data: &[u8]) {
        let p = if data.is_empty() {
            ptr::null()
        } else {
            data.as_ptr()
        };
        unsafe { ffi::rc_client_deserialize_progress_sized(self.c(), p, data.len()) };
    }

    pub fn achievements(&self) -> Vec<Achievement> {
        let n = unsafe { ffi::slot_ra_core_achievements(self.c(), ptr::null_mut(), 0) };
        let mut out = vec![unsafe { std::mem::zeroed::<ffi::slot_ra_ach>() }; n as usize];
        let got = unsafe { ffi::slot_ra_core_achievements(self.c(), out.as_mut_ptr(), n) };
        out.truncate(got.min(n) as usize);
        out.iter().map(Achievement::from_c).collect()
    }

    pub fn summary(&self) -> Summary {
        let mut s = [0u32; 4];
        unsafe { ffi::slot_ra_summary(self.c(), s.as_mut_ptr()) };
        Summary {
            total: s[0],
            unlocked: s[1],
            points: s[2],
            points_unlocked: s[3],
        }
    }

    /// Fill the card's cache for these ROM hashes (achievement lists and your unlocks), in the
    /// background, so their receipts and offline play know them.
    pub fn prefetch(&self, hashes: impl IntoIterator<Item = String>) {
        let jobs = self.shared.jobs.lock().unwrap();
        for hash in hashes {
            let _ = jobs.send(Job::Prefetch { hash });
        }
    }

    /// Download this ROM's badges before any others still waiting (the game being looked at).
    /// Safe to call from the UI thread on every move: it only leaves a note for the badge
    /// threads (no card access, no waiting on them).
    pub fn badges_first(&self, hash: &str) {
        let mut q = self.shared.badges.lock().unwrap();
        // nothing waiting: every badge is already on the card, so there's nothing to reorder
        if q.first.is_empty() && q.rest.is_empty() {
            return;
        }
        q.focus = Some(hash.to_string());
        drop(q);
        self.shared.badges_ready.notify_one();
    }

    /// Badges still waiting to download.
    pub fn badges_waiting(&self) -> usize {
        let q = self.shared.badges.lock().unwrap();
        q.first.len() + q.rest.len()
    }

    /// Hand server answers to rc_client and send one waiting offline unlock now and then.
    /// Call often from the app thread. Returns what happened.
    pub fn pump(&self) -> Vec<Event> {
        let done = std::mem::take(&mut *self.shared.done.lock().unwrap());
        for d in done {
            let response = ffi::rc_api_server_response_t {
                body: d.body.as_ptr() as *const c_char,
                body_length: d.body.len(),
                http_status_code: d.status,
            };
            unsafe { (d.callback)(&response, d.data as *mut c_void) };
        }
        self.send_waiting();
        std::mem::take(&mut *self.shared.events.lock().unwrap())
    }

    /// Unlocks earned offline that the server doesn't have yet.
    pub fn waiting(&self) -> usize {
        self.shared
            .store
            .local_unlocks()
            .iter()
            .filter(|u| !u.synced)
            .count()
    }

    fn send_waiting(&self) {
        let Some((user, token)) = self.shared.account.lock().unwrap().clone() else {
            return;
        };
        if self.shared.awarding.load(Ordering::SeqCst) {
            return;
        }
        let mut last = self.last_award.lock().unwrap();
        // one at a time; after a failure wait a while before trying again
        let gap = match self.shared.online.load(Ordering::SeqCst) {
            true => Duration::from_secs(2),
            false => Duration::from_secs(60),
        };
        if last.is_some_and(|t| t.elapsed() < gap) {
            return;
        }
        let playing = self.shared.game.lock().unwrap().as_ref().map(|g| g.0);
        let Some(u) = self
            .shared
            .store
            .local_unlocks()
            .into_iter()
            // rc_client sends this session's own unlocks itself
            .find(|u| !u.synced && Some(u.game) != playing)
        else {
            return;
        };
        let ago = (now() - u.when).clamp(0, u32::MAX as i64) as u32;
        let Some(req) = build(|url, post| unsafe {
            let (cu, ct, ch) = (cs(&user), cs(&token), cs(&u.hash));
            ffi::slot_ra_award_request(
                cu.as_ptr(),
                ct.as_ptr(),
                u.achievement,
                ch.as_ptr(),
                ago,
                url,
                post,
            )
        }) else {
            return;
        };
        *last = Some(Instant::now());
        self.shared.awarding.store(true, Ordering::SeqCst);
        let _ = self.shared.jobs.lock().unwrap().send(Job::Award {
            req,
            achievement: u.achievement,
        });
    }
}

impl Drop for Ra {
    fn drop(&mut self) {
        let _ = self.shared.jobs.lock().unwrap().send(Job::Stop);
        self.shared.badges.lock().unwrap().stop = true;
        self.shared.badges_ready.notify_all();
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
        unsafe { ffi::rc_client_destroy(self.c()) };
        let old = self.shared.regions.swap(ptr::null_mut(), Ordering::AcqRel);
        if !old.is_null() {
            unsafe { ffi::slot_ra_regions_free(old) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// A pretend RetroAchievements server: answers by request name, or not at all when offline.
    #[derive(Default)]
    struct Fake {
        offline: AtomicBool,
        seen: Mutex<Vec<String>>,
        awards: AtomicUsize,
    }

    fn sets() -> serde_json::Value {
        let ach = |id: u32, mem: &str, kind: &str| {
            serde_json::json!({
                "ID": id, "Title": format!("A{id}"), "Description": "d", "Flags": 3, "Points": 5,
                "MemAddr": mem, "Author": "x", "BadgeName": "00001", "Created": 0, "Modified": 0,
                "Type": kind, "Rarity": 50.0, "RarityHardcore": 10.0,
                "BadgeURL": "", "BadgeLockedURL": ""
            })
        };
        serde_json::json!({
            "Success": true, "GameId": 77, "Title": "Test Quest", "ConsoleId": 5,
            "ImageIconUrl": "", "RichPresenceGameId": 77, "RichPresencePatch": "",
            "Sets": [{
                "AchievementSetId": 1, "GameId": 77, "Title": "Test Quest", "Type": "core",
                "ImageIconUrl": "",
                "Achievements": [
                    ach(101, "0xH0010=1", "progression"),
                    ach(102, "0xH0011=1", "progression"),
                    ach(103, "0xH0012=1", "win_condition"),
                    ach(104, "0xH0013=1", ""),
                ],
                "Leaderboards": []
            }]
        })
    }

    impl Transport for Fake {
        fn send(
            &self,
            _url: &str,
            post: Option<&str>,
            _ct: Option<&str>,
            ua: &str,
        ) -> Result<(u16, Vec<u8>), String> {
            assert!(ua.starts_with("slot/test"), "{ua}");
            let p = params(post.unwrap_or(""));
            let r = p.get("r").cloned().unwrap_or_default();
            self.seen.lock().unwrap().push(r.clone());
            if self.offline.load(Ordering::SeqCst) {
                return Err("offline".into());
            }
            let v = match r.as_str() {
                "login2" => serde_json::json!({
                    "Success": true, "User": "Will", "Token": "tok123", "Score": 1, "SoftcoreScore": 2
                }),
                "achievementsets" => sets(),
                "startsession" => serde_json::json!({
                    "Success": true, "Unlocks": [{"ID": 101, "When": 1_700_000_000}],
                    "HardcoreUnlocks": [], "ServerNow": 1_800_000_000
                }),
                "awardachievement" => {
                    self.awards.fetch_add(1, Ordering::SeqCst);
                    serde_json::json!({"Success": true, "AchievementID": p["a"].parse::<u32>().unwrap()})
                }
                "unlocks" => {
                    serde_json::json!({"Success": true, "UserUnlocks": [101], "GameId": 77})
                }
                _ => serde_json::json!({"Success": true}),
            };
            Ok((200, v.to_string().into_bytes()))
        }
    }

    fn settle(ra: &Ra) -> Vec<Event> {
        let mut out = Vec::new();
        for _ in 0..200 {
            out.extend(ra.pump());
            std::thread::sleep(Duration::from_millis(5));
        }
        out
    }

    /// Serves badge pictures slowly and notes the order they were asked for.
    #[derive(Default)]
    struct Badges {
        asked: Mutex<Vec<String>>,
    }

    impl Transport for Badges {
        fn send(
            &self,
            url: &str,
            _post: Option<&str>,
            _ct: Option<&str>,
            _ua: &str,
        ) -> Result<(u16, Vec<u8>), String> {
            let name = url.trim_start_matches(BADGE_URL).trim_end_matches(".png");
            self.asked.lock().unwrap().push(name.to_string());
            std::thread::sleep(Duration::from_millis(15));
            Ok((200, b"\x89PNG fake".to_vec()))
        }
    }

    fn set_of(names: &[String]) -> serde_json::Value {
        let ach: Vec<_> = names
            .iter()
            .map(|n| serde_json::json!({"ID": 1, "BadgeName": n}))
            .collect();
        serde_json::json!({"Success": true, "Sets": [{"Achievements": ach}]})
    }

    #[test]
    fn the_browsed_games_badges_jump_the_queue_and_several_download_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let server = Arc::new(Badges::default());
        // one badge is already on the card when slot starts: it isn't fetched again
        Store::at(dir.path().into()).save_badge("b000", b"\x89PNG already");
        let ra = Ra::new(Store::at(dir.path().into()), server.clone(), "slot/test");
        let early: Vec<String> = (0..80).map(|i| format!("a{i:03}")).collect();
        let wanted: Vec<String> = (0..10).map(|i| format!("b{i:03}")).collect();
        ra.store()
            .cache("sets_bbbb", set_of(&wanted).to_string().as_bytes());
        let started = Instant::now();
        ra.shared.fetch_badges(&set_of(&early));
        std::thread::sleep(Duration::from_millis(40));
        // the shelf calls this on every move: it must return at once, list or no list
        let t = Instant::now();
        for _ in 0..1000 {
            ra.badges_first("nope");
        }
        ra.badges_first("bbbb");
        assert!(t.elapsed() < Duration::from_millis(50), "{:?}", t.elapsed());
        while ra.badges_waiting() > 0 || server.asked.lock().unwrap().len() < 89 {
            assert!(started.elapsed() < Duration::from_secs(10), "stalled");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(50));
        let asked = server.asked.lock().unwrap().clone();
        assert_eq!(
            asked.len(),
            89,
            "each badge once, none already there: {asked:?}"
        );
        let last_b = asked.iter().rposition(|n| n.starts_with('b')).unwrap();
        assert!(
            last_b < 25,
            "the browsed game's badges came late: {asked:?}"
        );
        // 89 downloads of 15 ms one at a time would take 1.3 s
        assert!(
            started.elapsed() < Duration::from_millis(900),
            "{:?}",
            started.elapsed()
        );
        for n in early.iter().chain(&wanted) {
            assert!(ra.store().badge_path(n).exists(), "{n} missing");
        }
    }

    #[test]
    fn an_unlock_earned_offline_reaches_the_server_later() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Arc::new(Fake::default());
        let ra = Ra::new(Store::at(dir.path().into()), fake.clone(), "slot/test");
        assert!(ra.user_agent().contains("rcheevos"), "{}", ra.user_agent());

        // sign in with a password once: only the token is kept
        ra.login("will", "secret");
        let ev = settle(&ra);
        assert!(
            ev.contains(&Event::LoggedIn {
                user: "Will".into()
            }),
            "{ev:?}"
        );
        assert_eq!(ra.store().account(), Some(("Will".into(), "tok123".into())));

        // the game's memory, as a core without a memory map would show it
        let mut ram = vec![0u8; 0x48000];
        let mem = CoreMemory {
            map: &[],
            system_ram: Some((ram.as_mut_ptr(), ram.len())),
            save_ram: None,
        };
        assert!(ra.attach_memory(&mem, crate::GAME_BOY_ADVANCE));
        ra.load_game("abcd");
        let ev = settle(&ra);
        assert!(
            ev.contains(&Event::GameLoaded {
                game: 77,
                title: "Test Quest".into()
            }),
            "{ev:?}"
        );
        let s = ra.summary();
        assert_eq!((s.total, s.unlocked), (4, 1));
        let list = ra.achievements();
        assert_eq!(list.len(), 4);
        assert!(list
            .iter()
            .any(|a| a.id == 103 && a.kind == Kind::Win && !a.unlocked));

        // Wi-Fi drops; the second milestone happens
        fake.offline.store(true, Ordering::SeqCst);
        for _ in 0..3 {
            ra.do_frame();
        }
        ram[0x11] = 1;
        let mut ev = Vec::new();
        for _ in 0..3 {
            ra.do_frame();
            ev.extend(settle(&ra));
        }
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::Unlocked(a) if a.id == 102)),
            "{ev:?}"
        );
        let waiting = ra.store().local_unlocks();
        assert_eq!(waiting.len(), 1);
        assert!(!waiting[0].synced);
        assert_eq!(ra.summary().unlocked, 2);

        // the receipt can count milestones from the card alone
        let p = crate::game_progress(ra.store(), "abcd").unwrap();
        assert_eq!(
            (p.story_reached, p.story_total, p.unlocked, p.total),
            (2, 3, 2, 4)
        );
        assert_eq!(p.story(), Some((2, 3)));

        // back online, after the game: the waiting unlock is sent with its real time
        ra.unload_game();
        fake.offline.store(false, Ordering::SeqCst);
        *ra.last_award.lock().unwrap() = None;
        let ev = settle(&ra);
        assert!(ev.contains(&Event::Synced(1)), "{ev:?}");
        assert!(ra.store().local_unlocks()[0].synced);
        assert_eq!(fake.awards.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_recent_list_on_the_card_is_not_fetched_again() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Arc::new(Fake::default());
        let ra = Ra::new(Store::at(dir.path().into()), fake.clone(), "slot/test");
        ra.login("will", "secret");
        settle(&ra);
        let asked = || {
            fake.seen
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.contains("achievementsets") || r.contains("unlocks"))
                .count()
        };
        ra.prefetch(["abcd".to_string()]);
        settle(&ra);
        let first = asked();
        assert!(first > 0, "the first time it asks");
        // slot starts again a minute later: Wi-Fi stays quiet
        ra.prefetch(["abcd".to_string()]);
        settle(&ra);
        assert_eq!(asked(), first, "{:?}", fake.seen.lock().unwrap());
        // a week and a bit later it refreshes
        let path = dir.path().join("cache").join("sets_abcd.json");
        let old = std::time::SystemTime::now() - Duration::from_secs(8 * 24 * 3600);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(old)
            .unwrap();
        ra.prefetch(["abcd".to_string()]);
        settle(&ra);
        assert!(asked() > first);
    }

    #[test]
    fn a_game_loads_offline_from_the_card() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Arc::new(Fake::default());
        {
            let ra = Ra::new(Store::at(dir.path().into()), fake.clone(), "slot/test");
            ra.login("will", "secret");
            settle(&ra);
            ra.prefetch(["abcd".to_string()]);
            settle(&ra);
        }
        assert_eq!(
            crate::game_progress(&Store::at(dir.path().into()), "abcd").map(|p| p.unlocked),
            Some(1)
        );
        fake.offline.store(true, Ordering::SeqCst);
        let ra = Ra::new(Store::at(dir.path().into()), fake.clone(), "slot/test");
        assert!(ra.resume());
        let ev = settle(&ra);
        assert!(
            ev.contains(&Event::LoggedIn {
                user: "Will".into()
            }),
            "{ev:?}"
        );
        let mut ram = vec![0u8; 0x48000];
        ra.attach_memory(
            &CoreMemory {
                map: &[],
                system_ram: Some((ram.as_mut_ptr(), ram.len())),
                save_ram: None,
            },
            crate::GAME_BOY_ADVANCE,
        );
        ra.load_game("abcd");
        let ev = settle(&ra);
        assert!(
            ev.iter()
                .any(|e| matches!(e, Event::GameLoaded { game: 77, .. })),
            "{ev:?}"
        );
        assert_eq!(ra.summary().unlocked, 1);
    }
}
