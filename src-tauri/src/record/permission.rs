//! Asking to use the microphone.
//!
//! macOS hands over silence, not an error, when access is off, so it has to be
//! checked first. Windows and Linux report it when the microphone is opened.

#[cfg(target_os = "macos")]
mod os {
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
    use std::sync::Mutex;
    use std::sync::mpsc;

    pub fn state() -> &'static str {
        let Some(kind) = (unsafe { AVMediaTypeAudio }) else { return "granted" };
        match unsafe { AVCaptureDevice::authorizationStatusForMediaType(kind) } {
            AVAuthorizationStatus::Authorized => "granted",
            AVAuthorizationStatus::NotDetermined => "ask",
            _ => "denied",
        }
    }

    /// Shows the system's question and waits for the answer.
    pub fn ask() -> &'static str {
        if state() != "ask" {
            return state();
        }
        let Some(kind) = (unsafe { AVMediaTypeAudio }) else { return "granted" };
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let answer = block2::RcBlock::new(move |_yes: objc2::runtime::Bool| {
            let _ = tx.lock().unwrap().send(());
        });
        unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(kind, &answer) };
        let _ = rx.recv();
        state()
    }
}

#[cfg(not(target_os = "macos"))]
mod os {
    pub fn state() -> &'static str {
        "granted"
    }
    pub fn ask() -> &'static str {
        "granted"
    }
}

pub use os::{ask, state};
