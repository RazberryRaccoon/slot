//! The C side: rc_client and slot's shim (`shim.c`). Only plain types cross over.
#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_char, c_int, c_void};

pub type rc_client_t = c_void;
pub type rc_client_event_t = c_void;

#[repr(C)]
pub struct rc_api_request_t {
    pub url: *const c_char,
    pub post_data: *const c_char,
    pub content_type: *const c_char,
    // the request's own buffer follows; never touched from Rust
}

#[repr(C)]
pub struct rc_api_server_response_t {
    pub body: *const c_char,
    pub body_length: usize,
    pub http_status_code: c_int,
}

/// rcheevos' "no answer at all" status: rc_client retries these.
pub const RETRYABLE_CLIENT_ERROR: c_int = -2;

pub type ServerCallback = unsafe extern "C" fn(*const rc_api_server_response_t, *mut c_void);
pub type ServerCall =
    unsafe extern "C" fn(*const rc_api_request_t, ServerCallback, *mut c_void, *mut rc_client_t);
pub type ReadMemory = unsafe extern "C" fn(u32, *mut u8, u32, *mut rc_client_t) -> u32;
pub type ClientCallback = unsafe extern "C" fn(c_int, *const c_char, *mut rc_client_t, *mut c_void);
pub type EventHandler = unsafe extern "C" fn(*const rc_client_event_t, *mut rc_client_t);
pub type MessageCallback = unsafe extern "C" fn(*const c_char, *const rc_client_t);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CoreMemoryInfo {
    pub data: *mut u8,
    pub size: usize,
}
pub type GetCoreMemoryInfo = unsafe extern "C" fn(u32, *mut CoreMemoryInfo);

/// libretro's `retro_memory_descriptor`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MemoryDescriptor {
    pub flags: u64,
    pub ptr: *mut c_void,
    pub offset: usize,
    pub start: usize,
    pub select: usize,
    pub disconnect: usize,
    pub len: usize,
    pub addrspace: *const c_char,
}

/// libretro's `retro_memory_map`.
#[repr(C)]
pub struct MemoryMap {
    pub descriptors: *const MemoryDescriptor,
    pub num_descriptors: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct slot_ra_ach {
    pub id: u32,
    pub points: u32,
    pub unlock_time: i64,
    pub state: u8,
    pub unlocked: u8,
    pub type_: u8,
    pub bucket: u8,
    pub measured_percent: f32,
    pub rarity: f32,
    pub title: *const c_char,
    pub description: *const c_char,
    pub badge_name: [c_char; 8],
}

pub const RC_OK: c_int = 0;
pub const EVENT_ACHIEVEMENT_TRIGGERED: u32 = 1;
pub const EVENT_PROGRESS_SHOW: u32 = 7;
pub const EVENT_PROGRESS_UPDATE: u32 = 9;
pub const EVENT_GAME_COMPLETED: u32 = 15;
pub const EVENT_SERVER_ERROR: u32 = 16;
pub const TYPE_MISSABLE: u8 = 1;
pub const TYPE_PROGRESSION: u8 = 2;
pub const TYPE_WIN: u8 = 3;

extern "C" {
    pub fn rc_client_create(read: ReadMemory, server: ServerCall) -> *mut rc_client_t;
    pub fn rc_client_destroy(client: *mut rc_client_t);
    pub fn rc_client_set_hardcore_enabled(client: *mut rc_client_t, enabled: c_int);
    pub fn rc_client_set_userdata(client: *mut rc_client_t, userdata: *mut c_void);
    pub fn rc_client_get_userdata(client: *const rc_client_t) -> *mut c_void;
    pub fn rc_client_set_event_handler(client: *mut rc_client_t, handler: EventHandler);
    pub fn rc_client_enable_logging(client: *mut rc_client_t, level: c_int, cb: MessageCallback);
    pub fn rc_client_begin_login_with_password(
        client: *mut rc_client_t,
        username: *const c_char,
        password: *const c_char,
        callback: ClientCallback,
        userdata: *mut c_void,
    ) -> *mut c_void;
    pub fn rc_client_begin_login_with_token(
        client: *mut rc_client_t,
        username: *const c_char,
        token: *const c_char,
        callback: ClientCallback,
        userdata: *mut c_void,
    ) -> *mut c_void;
    pub fn rc_client_logout(client: *mut rc_client_t);
    pub fn rc_client_begin_load_game(
        client: *mut rc_client_t,
        hash: *const c_char,
        callback: ClientCallback,
        userdata: *mut c_void,
    ) -> *mut c_void;
    pub fn rc_client_is_game_loaded(client: *const rc_client_t) -> c_int;
    pub fn rc_client_unload_game(client: *mut rc_client_t);
    pub fn rc_client_do_frame(client: *mut rc_client_t);
    pub fn rc_client_idle(client: *mut rc_client_t);
    pub fn rc_client_reset(client: *mut rc_client_t);
    pub fn rc_client_progress_size(client: *mut rc_client_t) -> usize;
    pub fn rc_client_serialize_progress_sized(
        client: *mut rc_client_t,
        buffer: *mut u8,
        size: usize,
    ) -> c_int;
    pub fn rc_client_deserialize_progress_sized(
        client: *mut rc_client_t,
        buffer: *const u8,
        size: usize,
    ) -> c_int;
    pub fn rc_client_get_user_agent_clause(
        client: *mut rc_client_t,
        buffer: *mut c_char,
        size: usize,
    ) -> usize;

    pub fn slot_ra_achievement(client: *mut rc_client_t, id: u32, out: *mut slot_ra_ach) -> c_int;
    pub fn slot_ra_core_achievements(
        client: *mut rc_client_t,
        out: *mut slot_ra_ach,
        max: u32,
    ) -> u32;
    pub fn slot_ra_event(
        event: *const rc_client_event_t,
        achievement_id: *mut u32,
        error: *mut *const c_char,
    ) -> u32;
    pub fn slot_ra_summary(client: *const rc_client_t, out: *mut u32);
    pub fn slot_ra_game(
        client: *const rc_client_t,
        title: *mut *const c_char,
        hash: *mut *const c_char,
    ) -> u32;
    pub fn slot_ra_user(client: *const rc_client_t, token: *mut *const c_char) -> *const c_char;
    pub fn slot_ra_award_request(
        user: *const c_char,
        token: *const c_char,
        achievement_id: u32,
        hash: *const c_char,
        seconds_since_unlock: u32,
        url: *mut *mut c_char,
        post: *mut *mut c_char,
    ) -> c_int;
    pub fn slot_ra_sets_request(
        user: *const c_char,
        token: *const c_char,
        hash: *const c_char,
        url: *mut *mut c_char,
        post: *mut *mut c_char,
    ) -> c_int;
    pub fn slot_ra_unlocks_request(
        user: *const c_char,
        token: *const c_char,
        game_id: u32,
        url: *mut *mut c_char,
        post: *mut *mut c_char,
    ) -> c_int;
    pub fn slot_ra_free(s: *mut c_char);
    pub fn slot_ra_regions_new(
        mmap: *const MemoryMap,
        get_info: GetCoreMemoryInfo,
        console_id: u32,
    ) -> *mut c_void;
    pub fn slot_ra_regions_read(regions: *const c_void, address: u32, buf: *mut u8, n: u32) -> u32;
    pub fn slot_ra_regions_size(regions: *const c_void) -> u32;
    pub fn slot_ra_regions_free(regions: *mut c_void);
}

extern "C" {
    pub fn slot_ra_md5(data: *const u8, len: usize, out: *mut c_char);
}
