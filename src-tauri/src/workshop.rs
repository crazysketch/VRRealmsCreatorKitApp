//! Changing a published Workshop item from the app, with no Unreal and no new upload: its title, description,
//! picture and who can see it, or deleting it.
//!
//! Steam only takes such a change from a program that speaks for VR Realms, through its own library
//! (`steam_api64.dll`). The installed game ships that library, so the app borrows the game's copy; nothing is
//! bundled and nobody signs in again: the Steam app that is already running is the sign-in.
//!
//! Each change runs in a short-lived copy of this app (`--workshop <request file>`). Steam shows an account as
//! "in VR Realms" while a program holds the library, so it is held for the seconds the change takes and let go
//! when that copy exits, whatever happens in it.

use crate::error::{fail, AppResult};
use crate::{applog, net, steam};
use serde::{Deserialize, Serialize};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Steam's own limits for a Workshop item.
pub const TITLE_MAX: usize = 128;
pub const DESCRIPTION_MAX: usize = 8000;
/// Steam refuses a picture of 1 MB or more, and only after everything else was sent.
pub const PREVIEW_MAX_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    /// "update" or "delete"
    pub op: String,
    pub id: u64,
    pub title: Option<String>,
    pub description: Option<String>,
    /// A picture file on this PC.
    pub preview: Option<String>,
    /// 0 public, 1 friends only, 2 private (hidden), 3 unlisted
    pub visibility: Option<i32>,
    pub change_note: Option<String>,
    /// The game's steam_api64.dll.
    pub dll: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    pub ok: bool,
    pub message: String,
    /// Steam accepted the change, and the creator still has to accept the Workshop agreement on Steam's site.
    pub needs_agreement: bool,
}

/// What an item says now, read from Steam's public record, to fill the edit card.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDetails {
    pub id: String,
    pub title: String,
    pub description: String,
    /// 0 public, 1 friends only, 2 private, 3 unlisted; None when Steam would not say.
    pub visibility: Option<i32>,
    /// False when Steam's public record has nothing (a private item): the card then starts empty and changes
    /// only what the creator types.
    pub found: bool,
}

// ----- finding the game's Steam library --------------------------------------------------------------

/// Folders that never hold the library and are slow to walk.
const SKIP_DIRS: &[&str] = &["Content", "Saved", "Movies", "Paks", "Localization", "Shaders"];

fn find_in(dir: &Path, depth: u32) -> Option<PathBuf> {
    let direct = dir.join("steam_api64.dll");
    if direct.is_file() {
        return Some(direct);
    }
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if SKIP_DIRS.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
            continue;
        }
        if let Some(found) = find_in(&p, depth - 1) {
            return Some(found);
        }
    }
    None
}

/// The installed game's copy of Steam's library, or a plain reason there is none.
pub fn find_steam_library() -> AppResult<PathBuf> {
    let Some(game) = steam::vr_realms_dir() else {
        return fail("VR Realms is not installed through Steam on this PC. Install it (it is free), then try again: the app uses the game's own link to Steam to change your item.");
    };
    match find_in(&game, 9) {
        Some(p) => Ok(p),
        None => fail(format!("The game's link to Steam (steam_api64.dll) was not found in {}. Let Steam verify the game's files, then try again.", game.display())),
    }
}

// ----- the short-lived copy that talks to Steam --------------------------------------------------------

#[repr(C)]
struct CallbackMsg {
    steam_user: i32,
    callback: i32,
    param: *mut u8,
    param_size: i32,
}

/// SteamAPICallCompleted_t
const CB_CALL_COMPLETED: i32 = 703;
/// SubmitItemUpdateResult_t
const CB_SUBMIT_RESULT: i32 = 3404;
/// DeleteItemResult_t
const CB_DELETE_RESULT: i32 = 3417;

fn result_text(code: i32) -> String {
    match code {
        1 => "ok".into(),
        2 => "Steam could not do it. Try again in a minute.".into(),
        3 => "Steam has no connection right now. Check that Steam is online, then try again.".into(),
        8 => "Steam did not accept one of the values. Check the title and the description for unusual characters.".into(),
        9 => "Steam does not know this item any more. It may have been deleted already.".into(),
        15 => "Steam says this account may not change the item. Sign in to Steam with the account that uploaded it.".into(),
        16 => "Steam took too long to answer. Try again in a minute.".into(),
        17 => "This account is banned from the Workshop, so Steam refused the change.".into(),
        21 => "Steam is not signed in. Open Steam, sign in, then try again.".into(),
        24 => "This account may not do that on the Workshop yet (a limited account, or the Workshop agreement is not accepted).".into(),
        25 => "Steam says a limit was passed. The picture must be smaller than 1 MB, and the account's Steam Cloud must have room.".into(),
        33 => "The picture could not be read. Pick a .jpg or .png that is smaller than 1 MB.".into(),
        n => format!("Steam answered with code {n}."),
    }
}

/// Runs one request against Steam. Only ever called in the short-lived copy.
///
/// # Safety
/// Calls into Steam's library through names and shapes taken from Steam's own header (steam_api_flat.h).
unsafe fn talk_to_steam(req: &Request) -> Result<Reply, String> {
    type Lib = libloading::Library;
    // Tells Steam which game this program speaks for. Read by the library when it starts.
    std::env::set_var("SteamAppId", steam::VR_REALMS_APP_ID.to_string());
    std::env::set_var("SteamGameId", steam::VR_REALMS_APP_ID.to_string());

    let lib: Lib = Lib::new(&req.dll).map_err(|e| format!("The game's link to Steam could not be opened: {e}"))?;

    // Newer libraries start with InitFlat (it says why it failed); older ones only with Init.
    let started = if let Ok(init_flat) = lib.get::<unsafe extern "C" fn(*mut c_char) -> i32>(b"SteamAPI_InitFlat\0") {
        let mut why = [0 as c_char; 1024];
        let code = init_flat(why.as_mut_ptr());
        if code != 0 {
            let said = CStr::from_ptr(why.as_ptr()).to_string_lossy().to_string();
            return Err(format!(
                "Steam did not let the app in. Open Steam, sign in with the account that owns your items, and make sure VR Realms is in its library. (Steam said: {said})"
            ));
        }
        true
    } else {
        let init = lib.get::<unsafe extern "C" fn() -> bool>(b"SteamAPI_Init\0").map_err(|e| format!("This copy of the game's link to Steam is too old: {e}"))?;
        init()
    };
    if !started {
        return Err("Steam did not let the app in. Open Steam, sign in with the account that owns your items, and make sure VR Realms is in its library.".into());
    }

    let shutdown = lib.get::<unsafe extern "C" fn()>(b"SteamAPI_Shutdown\0").map_err(|e| e.to_string())?;
    let outcome = talk_once(&lib, req);
    shutdown();
    outcome
}

unsafe fn talk_once(lib: &libloading::Library, req: &Request) -> Result<Reply, String> {
    macro_rules! sym {
        ($name:literal, $t:ty) => {
            lib.get::<$t>(concat!($name, "\0").as_bytes()).map_err(|e| format!("The game's link to Steam is missing {}: {e}", $name))?
        };
    }
    let dispatch_init = sym!("SteamAPI_ManualDispatch_Init", unsafe extern "C" fn());
    let get_pipe = sym!("SteamAPI_GetHSteamPipe", unsafe extern "C" fn() -> i32);
    let run_frame = sym!("SteamAPI_ManualDispatch_RunFrame", unsafe extern "C" fn(i32));
    let next_callback = sym!("SteamAPI_ManualDispatch_GetNextCallback", unsafe extern "C" fn(i32, *mut CallbackMsg) -> bool);
    let free_callback = sym!("SteamAPI_ManualDispatch_FreeLastCallback", unsafe extern "C" fn(i32));
    let call_result = sym!("SteamAPI_ManualDispatch_GetAPICallResult", unsafe extern "C" fn(i32, u64, *mut c_void, i32, i32, *mut bool) -> bool);

    // The Workshop part of the library carries its version in its name; take the newest this copy has.
    let mut ugc: *mut c_void = std::ptr::null_mut();
    for v in (12..=30).rev() {
        let name = format!("SteamAPI_SteamUGC_v{v:03}\0");
        if let Ok(f) = lib.get::<unsafe extern "C" fn() -> *mut c_void>(name.as_bytes()) {
            ugc = f();
            if !ugc.is_null() {
                break;
            }
        }
    }
    if ugc.is_null() {
        return Err("The game's link to Steam has no Workshop part this app knows.".into());
    }

    dispatch_init();
    let pipe = get_pipe();

    let c = |s: &str| CString::new(s.replace('\0', " ")).unwrap_or_default();
    let (call, expected) = if req.op == "delete" {
        let delete = sym!("SteamAPI_ISteamUGC_DeleteItem", unsafe extern "C" fn(*mut c_void, u64) -> u64);
        (delete(ugc, req.id), CB_DELETE_RESULT)
    } else {
        let start = sym!("SteamAPI_ISteamUGC_StartItemUpdate", unsafe extern "C" fn(*mut c_void, u32, u64) -> u64);
        let set_title = sym!("SteamAPI_ISteamUGC_SetItemTitle", unsafe extern "C" fn(*mut c_void, u64, *const c_char) -> bool);
        let set_description = sym!("SteamAPI_ISteamUGC_SetItemDescription", unsafe extern "C" fn(*mut c_void, u64, *const c_char) -> bool);
        let set_visibility = sym!("SteamAPI_ISteamUGC_SetItemVisibility", unsafe extern "C" fn(*mut c_void, u64, i32) -> bool);
        let set_preview = sym!("SteamAPI_ISteamUGC_SetItemPreview", unsafe extern "C" fn(*mut c_void, u64, *const c_char) -> bool);
        let submit = sym!("SteamAPI_ISteamUGC_SubmitItemUpdate", unsafe extern "C" fn(*mut c_void, u64, *const c_char) -> u64);

        let handle = start(ugc, steam::VR_REALMS_APP_ID, req.id);
        if let Some(t) = &req.title {
            if !set_title(ugc, handle, c(t).as_ptr()) {
                return Err("Steam did not take the title.".into());
            }
        }
        if let Some(d) = &req.description {
            if !set_description(ugc, handle, c(d).as_ptr()) {
                return Err("Steam did not take the description.".into());
            }
        }
        if let Some(v) = req.visibility {
            if !set_visibility(ugc, handle, v) {
                return Err("Steam did not take the visibility.".into());
            }
        }
        if let Some(p) = &req.preview {
            if !set_preview(ugc, handle, c(p).as_ptr()) {
                return Err("Steam did not take the picture.".into());
            }
        }
        let note = c(req.change_note.as_deref().unwrap_or(""));
        (submit(ugc, handle, note.as_ptr()), CB_SUBMIT_RESULT)
    };
    if call == 0 {
        return Err("Steam did not start the change. Is Steam online?".into());
    }

    // Wait for Steam's answer to this one call.
    let began = Instant::now();
    loop {
        run_frame(pipe);
        let mut msg = CallbackMsg { steam_user: 0, callback: 0, param: std::ptr::null_mut(), param_size: 0 };
        while next_callback(pipe, &mut msg) {
            if msg.callback == CB_CALL_COMPLETED && !msg.param.is_null() && msg.param_size >= 16 {
                let done_call = std::ptr::read_unaligned(msg.param as *const u64);
                let done_kind = std::ptr::read_unaligned(msg.param.add(8) as *const i32);
                let done_size = std::ptr::read_unaligned(msg.param.add(12) as *const u32);
                if done_call == call {
                    let mut buf = vec![0u8; (done_size as usize).max(16)];
                    let mut io_failed = false;
                    let got = call_result(pipe, call, buf.as_mut_ptr() as *mut c_void, done_size as i32, done_kind, &mut io_failed);
                    free_callback(pipe);
                    if !got || io_failed || done_kind != expected {
                        return Err("Steam answered, and the answer could not be read. Look at the item on Steam to see whether it changed.".into());
                    }
                    let code = std::ptr::read_unaligned(buf.as_ptr() as *const i32);
                    let needs_agreement = req.op != "delete" && buf[4] != 0;
                    return if code == 1 {
                        Ok(Reply { ok: true, message: String::new(), needs_agreement })
                    } else {
                        Ok(Reply { ok: false, message: result_text(code), needs_agreement })
                    };
                }
            }
            free_callback(pipe);
        }
        if began.elapsed() > Duration::from_secs(150) {
            return Err("Steam did not answer in time. Look at the item on Steam to see whether it changed, then try again.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The short-lived copy's whole life: read the request, talk to Steam, write the reply beside the request.
pub fn child_main(request_file: &str) -> i32 {
    let reply = match std::fs::read_to_string(request_file).ok().and_then(|t| serde_json::from_str::<Request>(&t).ok()) {
        None => Reply { ok: false, message: "The request could not be read.".into(), needs_agreement: false },
        Some(req) => match unsafe { talk_to_steam(&req) } {
            Ok(r) => r,
            Err(message) => Reply { ok: false, message, needs_agreement: false },
        },
    };
    let ok = reply.ok;
    let _ = std::fs::write(format!("{request_file}.out"), serde_json::to_string(&reply).unwrap_or_default());
    if ok { 0 } else { 1 }
}

// ----- the app's side ------------------------------------------------------------------------------------

fn run_request(req: &Request) -> AppResult<Reply> {
    let exe = std::env::current_exe()?;
    let stamp = chrono::Utc::now().timestamp_millis();
    let file = std::env::temp_dir().join(format!("vrr_kit_workshop_{}_{stamp}.json", std::process::id()));
    let out = PathBuf::from(format!("{}.out", file.display()));
    std::fs::write(&file, serde_json::to_string(req)?)?;
    let mut child = std::process::Command::new(exe).arg("--workshop").arg(&file).spawn()?;
    let began = Instant::now();
    let finished = loop {
        match child.try_wait()? {
            Some(_) => break true,
            None if began.elapsed() > Duration::from_secs(200) => {
                let _ = child.kill();
                break false;
            }
            None => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    let reply = std::fs::read_to_string(&out).ok().and_then(|t| serde_json::from_str::<Reply>(&t).ok());
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&out);
    match (finished, reply) {
        (_, Some(r)) => Ok(r),
        (false, None) => fail("Steam did not answer in time. Look at the item on Steam to see whether it changed, then try again."),
        (true, None) => fail("The change stopped before Steam answered. Is Steam open and signed in?"),
    }
}

fn check_preview(path: &str) -> AppResult<()> {
    let p = Path::new(path);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "gif") {
        return fail("Pick a .jpg, .png or .gif picture.");
    }
    let size = std::fs::metadata(p).map(|m| m.len()).map_err(|_| crate::error::AppError::Message("That picture file was not found.".into()))?;
    if size >= PREVIEW_MAX_BYTES {
        return fail(format!("That picture is {:.1} MB. Steam takes pictures smaller than 1 MB: save it smaller (1024 pixels wide as a .jpg is plenty).", size as f64 / 1_048_576.0));
    }
    Ok(())
}

/// Sends the changed fields to Steam. A field left as None is not touched.
pub fn update(id: u64, title: Option<String>, description: Option<String>, preview: Option<String>, visibility: Option<i32>, change_note: Option<String>) -> AppResult<Reply> {
    let title = title.map(|t| t.trim().to_string());
    if let Some(t) = &title {
        if t.is_empty() {
            return fail("The title cannot be empty.");
        }
        if t.chars().count() > TITLE_MAX {
            return fail(format!("The title is longer than Steam's {TITLE_MAX} letters."));
        }
    }
    if let Some(d) = &description {
        if d.chars().count() > DESCRIPTION_MAX {
            return fail(format!("The description is longer than Steam's {DESCRIPTION_MAX} letters."));
        }
    }
    if let Some(v) = visibility {
        if !(0..=3).contains(&v) {
            return fail("That is not a visibility Steam knows.");
        }
    }
    if let Some(p) = &preview {
        check_preview(p)?;
    }
    if title.is_none() && description.is_none() && preview.is_none() && visibility.is_none() {
        return fail("Nothing was changed.");
    }
    let dll = find_steam_library()?;
    applog::info(&format!(
        "workshop: update {id} (title {}, description {}, picture {}, visibility {})",
        title.is_some(), description.is_some(), preview.is_some(), visibility.map(|v| v.to_string()).unwrap_or_else(|| "kept".into())
    ));
    let reply = run_request(&Request { op: "update".into(), id, title, description, preview, visibility, change_note, dll: dll.display().to_string() })?;
    applog::info(&format!("workshop: update {id} -> ok={} {}", reply.ok, reply.message));
    Ok(reply)
}

/// Deletes the item on Steam. There is no way back.
pub fn delete(id: u64) -> AppResult<Reply> {
    let dll = find_steam_library()?;
    applog::info(&format!("workshop: delete {id}"));
    let reply = run_request(&Request { op: "delete".into(), id, title: None, description: None, preview: None, visibility: None, change_note: None, dll: dll.display().to_string() })?;
    applog::info(&format!("workshop: delete {id} -> ok={} {}", reply.ok, reply.message));
    Ok(reply)
}

#[derive(Deserialize)]
struct DetailsEnvelope {
    response: DetailsResponse,
}
#[derive(Deserialize)]
struct DetailsResponse {
    #[serde(default)]
    publishedfiledetails: Vec<DetailsRow>,
}
#[derive(Deserialize)]
struct DetailsRow {
    #[serde(default)]
    result: i32,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    visibility: Option<i32>,
    #[serde(default)]
    consumer_app_id: u32,
}

/// What Steam's public record says about an item now. Only the item's number is sent.
pub async fn details(id: u64) -> AppResult<ItemDetails> {
    let empty = ItemDetails { id: id.to_string(), title: String::new(), description: String::new(), visibility: None, found: false };
    let resp = net::client(Duration::from_secs(20))?
        .post("https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/")
        .form(&[("itemcount", "1".to_string()), ("publishedfileids[0]", id.to_string())])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(empty);
    }
    let Ok(env) = resp.json::<DetailsEnvelope>().await else {
        return Ok(empty);
    };
    match env.response.publishedfiledetails.into_iter().next() {
        Some(row) if row.result == 1 && row.consumer_app_id == steam::VR_REALMS_APP_ID => Ok(ItemDetails {
            id: id.to_string(),
            title: row.title,
            description: row.description,
            visibility: row.visibility,
            found: true,
        }),
        _ => Ok(empty),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_bad_input_before_steam_is_touched() {
        assert!(update(1, Some("   ".into()), None, None, None, None).is_err());
        assert!(update(1, Some("x".repeat(TITLE_MAX + 1)), None, None, None, None).is_err());
        assert!(update(1, None, Some("x".repeat(DESCRIPTION_MAX + 1)), None, None, None).is_err());
        assert!(update(1, None, None, None, Some(7), None).is_err());
        assert!(update(1, None, None, None, None, None).is_err());
        assert!(update(1, None, None, Some("C:/nope/picture.bmp".into()), None, None).is_err());
    }

    #[test]
    fn a_big_picture_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big.png");
        std::fs::write(&big, vec![0u8; PREVIEW_MAX_BYTES as usize]).unwrap();
        let small = dir.path().join("small.jpg");
        std::fs::write(&small, vec![0u8; 1000]).unwrap();
        assert!(check_preview(&big.display().to_string()).is_err());
        assert!(check_preview(&small.display().to_string()).is_ok());
    }

    #[test]
    fn steams_answers_read_as_sentences() {
        assert!(result_text(15).contains("account"));
        assert!(result_text(25).contains("1 MB"));
        assert!(result_text(999).contains("999"));
    }
}
