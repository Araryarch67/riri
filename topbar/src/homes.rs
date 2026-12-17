//! topbar: every app window keeps the virtual desktop it was first seen on. An app that hides to the tray (Discord) comes
//! back on whatever desktop is shown then; this moves it home again, as a Linux workspace would keep it. A window moved
//! on purpose (Task View) takes the new desktop as its home.
//! Moving another process's window needs Explorer's undocumented IVirtualDesktopManagerInternal, whose ids change between
//! Windows builds: these are Windows 11 24H2's. Where they do not match, nothing is moved.
use super::*;
use std::ffi::c_void;
use windows::{
    Win32::{
        Foundation::HWND as WHWND,
        System::Com::{CLSCTX_ALL, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IServiceProvider},
        UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager},
    },
    core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface},
};

const CLSID_IMMERSIVE_SHELL: GUID = GUID::from_u128(0xC2F03A33_21F5_47FA_B4BB_156362A2F239);
const CLSID_DESKTOP_MANAGER_INTERNAL: GUID = GUID::from_u128(0xC5E0CDCA_7B6E_41B2_9FC4_D93975CC467B);

#[windows_core::interface("1841C6D7-4F9D-42C0-AF41-8747538F10E5")]
unsafe trait IApplicationViewCollection: IUnknown {
    fn get_views(&self, out: *mut *mut c_void) -> HRESULT;
    fn get_views_by_z_order(&self, out: *mut *mut c_void) -> HRESULT;
    fn get_views_by_app_user_model_id(&self, id: *const u16, out: *mut *mut c_void) -> HRESULT;
    fn get_view_for_hwnd(&self, hwnd: *mut c_void, view: *mut Option<IUnknown>) -> HRESULT;
}

#[windows_core::interface("53F5CA0B-158F-4124-900C-057158060B27")]
unsafe trait IVirtualDesktopManagerInternal: IUnknown {
    fn get_count(&self, n: *mut i32) -> HRESULT;
    fn move_view_to_desktop(&self, view: *mut c_void, desktop: *mut c_void) -> HRESULT;
    fn can_view_move_desktops(&self, view: *mut c_void, ok: *mut i32) -> HRESULT;
    fn get_current_desktop(&self, d: *mut *mut c_void) -> HRESULT;
    fn get_desktops(&self, a: *mut *mut c_void) -> HRESULT;
    fn get_adjacent_desktop(&self, from: *mut c_void, dir: i32, d: *mut *mut c_void) -> HRESULT;
    fn switch_desktop(&self, d: *mut c_void) -> HRESULT;
    fn switch_desktop_and_move_foreground_view(&self, d: *mut c_void) -> HRESULT;
    fn create_desktop(&self, d: *mut *mut c_void) -> HRESULT;
    fn move_desktop(&self, d: *mut c_void, i: i32) -> HRESULT;
    fn remove_desktop(&self, d: *mut c_void, fallback: *mut c_void) -> HRESULT;
    fn find_desktop(&self, id: *const GUID, d: *mut Option<IUnknown>) -> HRESULT;
}

struct Com {
    pub_mgr: IVirtualDesktopManager,
    views: Option<IApplicationViewCollection>, // None: this Windows build's internal ids differ, homes are only watched
    internal: Option<IVirtualDesktopManagerInternal>,
}

/// A window's home: (window, desktop, it was hidden since it was last seen at home).
#[derive(Clone, Copy)]
struct Home {
    w: HWND,
    desk: GUID,
    hid: bool,
}

thread_local! {
    static COM: RefCell<Option<Com>> = const { RefCell::new(None) };
    static HOMES: RefCell<Vec<Home>> = const { RefCell::new(Vec::new()) };
}

unsafe fn com() -> Option<()> {
    if COM.with_borrow(Option::is_some) {
        return Some(());
    }
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // already initialised (any model) is fine
    let pub_mgr: IVirtualDesktopManager = CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL).ok()?;
    let shell: Option<IServiceProvider> = CoCreateInstance(&CLSID_IMMERSIVE_SHELL, None, CLSCTX_LOCAL_SERVER).ok();
    let views = shell.as_ref().and_then(|s| s.QueryService::<IApplicationViewCollection>(&IApplicationViewCollection::IID).ok());
    let internal = shell.as_ref().and_then(|s| s.QueryService::<IVirtualDesktopManagerInternal>(&CLSID_DESKTOP_MANAGER_INTERNAL).ok());
    COM.set(Some(Com { pub_mgr, views, internal }));
    Some(())
}

/// Moves `w` to desktop `desk`; false when Windows would not (or this build's ids do not fit).
unsafe fn move_home(w: HWND, desk: GUID) -> bool {
    COM.with_borrow(|c| {
        let Some(Com { views: Some(views), internal: Some(internal), .. }) = c else { return false };
        let (mut view, mut d) = (None, None);
        if views.get_view_for_hwnd(w, &mut view).is_err() || internal.find_desktop(&desk, &mut d).is_err() {
            return false;
        }
        let (Some(view), Some(d)) = (view, d) else { return false };
        internal.move_view_to_desktop(view.as_raw(), d.as_raw()).is_ok()
    })
}

/// After the window list changed (window events, the 5 s safety net): the windows shown now that left home while they
/// were hidden go back.
pub(super) unsafe fn check() {
    if !rice() || com().is_none() {
        return;
    }
    let shown: Vec<HWND> = BTNS.with_borrow(|b| b.iter().flat_map(|b| b.wins.iter().copied()).collect());
    let desk_of = |w: HWND| COM.with_borrow(|c| c.as_ref().and_then(|c| c.pub_mgr.GetWindowDesktopId(WHWND(w)).ok())).filter(|g| *g != GUID::zeroed());
    let mut homes = HOMES.take();
    homes.retain(|h| IsWindow(h.w) != 0);
    for h in homes.iter_mut().filter(|h| !shown.contains(&h.w)) {
        h.hid |= IsWindowVisible(h.w) == 0; // in the tray now: the next show may land on another desktop
    }
    let mut failed = false;
    for w in shown {
        let Some(now) = desk_of(w) else { continue };
        match homes.iter_mut().find(|h| h.w == w) {
            None => homes.push(Home { w, desk: now, hid: false }),
            Some(h) if h.desk == now => h.hid = false,
            Some(h) if h.hid && !failed && move_home(w, h.desk) => h.hid = false,
            Some(h) => {
                failed |= h.hid; // the internal interface is missing or its home desktop is gone: stay, take this one
                *h = Home { w, desk: now, hid: false };
            }
        }
    }
    HOMES.set(homes);
}

/// Explorer restarted: its interfaces are gone with it.
pub(super) fn reset() {
    COM.set(None);
}
