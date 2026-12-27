use std::cell::Cell;
use wxdragon::prelude::*;

const GW_ENABLEDPOPUP: u32 = 6;
const WM_CLOSE: u32 = 0x10;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindow(hwnd: isize, cmd: u32) -> isize;
    fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
}

thread_local! {
    static ERROR_OWNER: Cell<isize> = const { Cell::new(0) };
    static EXIT_PENDING: Cell<bool> = const { Cell::new(false) };
}

// A native error box runs its own event loop. Let it unwind before closing
// the frame so wx can process the deferred destruction and remove the icon.
pub fn with_error(parent: &dyn WxWidget, show: impl FnOnce()) {
    let owner = parent.get_handle() as isize;
    let previous = ERROR_OWNER.replace(owner);
    show();
    ERROR_OWNER.set(previous);
    if EXIT_PENDING.replace(false) {
        unsafe { PostMessageW(owner, WM_CLOSE, 0, 0); }
    }
}

pub fn request(frame: &Frame) {
    let owner = frame.get_handle() as isize;
    if owner != 0 && ERROR_OWNER.get() == owner {
        let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) };
        if popup != 0 && popup != owner && unsafe { PostMessageW(popup, WM_CLOSE, 0, 0) } != 0 {
            EXIT_PENDING.set(true);
            return;
        }
    }
    frame.close(true);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    #[ignore = "opens a local Windows error dialog, run alone on an interactive desktop"]
    fn tray_exit_dismisses_error_before_destroying_frame() {
        static DISMISSED: AtomicBool = AtomicBool::new(false);
        static DESTROYED: AtomicBool = AtomicBool::new(false);
        wxdragon::main(|_| {
            let frame = Frame::builder().with_title("BlindFB exit test").build();
            frame.on_destroy(move |_| {
                DESTROYED.store(DISMISSED.load(Ordering::SeqCst), Ordering::SeqCst);
                if let Some(app) = wxdragon::app::get_app_instance() {
                    app.exit_main_loop();
                }
            });
            frame.show(true);
            let exit = Box::leak(Box::new(Timer::new(&frame)));
            exit.on_tick(move |_| {
                eprintln!("tray exit requested");
                request(&frame);
            });
            let start = Box::leak(Box::new(Timer::new(&frame)));
            start.on_tick(move |_| {
                exit.start(650, true);
                crate::show_error(&frame, "BlindFB - local test", "BlindFB exit test");
                DISMISSED.store(true, Ordering::SeqCst);
            });
            start.start(250, true);
        }).unwrap();
        assert!(DESTROYED.load(Ordering::SeqCst));
    }
}
