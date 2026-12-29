//! Whether the system asks for less movement.

use std::sync::atomic::{AtomicBool, Ordering};

static REDUCED: AtomicBool = AtomicBool::new(false);

pub fn reduced() -> bool {
    REDUCED.load(Ordering::Relaxed)
}

/// Reads the system's setting once, when the program starts.
pub fn detect() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SystemParametersInfoW(action: u32, param: u32, value: *mut std::ffi::c_void, flags: u32) -> i32;
        }
        const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
        let mut on = 1i32;
        // SAFETY: this action writes one BOOL, which is an i32.
        let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
        REDUCED.store(ok != 0 && on == 0, Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    REDUCED.store(super::web::less_motion(), Ordering::Relaxed);
    // These ask another program, which must not hold up the start.
    #[cfg(not(any(windows, target_arch = "wasm32")))]
    std::thread::spawn(|| {
        let (cmd, args, yes): (&str, &[&str], &str) = if cfg!(target_os = "macos") {
            ("defaults", &["read", "com.apple.universalaccess", "reduceMotion"], "1")
        } else {
            ("gsettings", &["get", "org.gnome.desktop.interface", "enable-animations"], "false")
        };
        if let Ok(o) = std::process::Command::new(cmd).args(args).output() {
            REDUCED.store(String::from_utf8_lossy(&o.stdout).trim() == yes, Ordering::Relaxed);
        }
    });
}
