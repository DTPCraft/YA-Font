//! YA! Font libraries opened from the Finder (double-click, Open With, dropped on YA! Font's icon):
//! macOS sends YA! Font an "open documents" Apple event, which this handler takes; the paths wait
//! here until the window reads them (`take`, each frame). Linux and Windows pass them as arguments
//! instead (see `main`).
//!
//! AppKit puts its own handler in place while the app finishes launching, and the documents of the
//! launch itself arrive right after; so YA! Font's handler goes in when AppKit says the app will
//! finish launching (NSApplicationWillFinishLaunchingNotification), not before.

use std::path::PathBuf;
use std::sync::Mutex;

static QUEUE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// The files opened since the last call.
pub fn take() -> Vec<PathBuf> {
    std::mem::take(&mut *QUEUE.lock().unwrap())
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{class, define_class, msg_send, sel, AllocAnyThread};
    use objc2_foundation::NSString;

    /// 'aevt' and 'odoc' (kCoreEventClass, kAEOpenDocuments); '----' (keyDirectObject); 'furl'
    /// (typeFileURL).
    const CORE_EVENTS: u32 = 0x6165_7674;
    const OPEN_DOCUMENTS: u32 = 0x6f64_6f63;
    const DIRECT_OBJECT: u32 = 0x2d2d_2d2d;
    const FILE_URL: u32 = 0x6675_726c;

    define_class!(
        // SAFETY: NSObject has no subclassing requirements; no Drop.
        #[unsafe(super(NSObject))]
        #[name = "YAFontOpenDocuments"]
        struct Handler;

        impl Handler {
            /// The app is about to finish launching: AppKit's own handlers are in place, so YA!
            /// Font's goes in now, before the documents of the launch arrive.
            #[unsafe(method(willFinishLaunching:))]
            fn will_finish_launching(&self, _note: *mut AnyObject) {
                unsafe { set_handler(self) };
            }

            /// "Open documents": its direct object is a list of file URLs.
            #[unsafe(method(handleOpen:withReply:))]
            fn handle_open(&self, event: *mut AnyObject, _reply: *mut AnyObject) {
                unsafe { take_event(event) };
            }
        }
    );

    unsafe fn set_handler(handler: &Handler) {
        let manager: *mut AnyObject = unsafe { msg_send![class!(NSAppleEventManager), sharedAppleEventManager] };
        if !manager.is_null() {
            let _: () = unsafe { msg_send![manager, setEventHandler: handler, andSelector: sel!(handleOpen:withReply:), forEventClass: CORE_EVENTS, andEventID: OPEN_DOCUMENTS] };
        }
    }

    /// One descriptor's file path (a file URL), if it is one.
    unsafe fn path_of(item: *mut AnyObject) -> Option<std::path::PathBuf> {
        if item.is_null() {
            return None;
        }
        let url_desc: *mut AnyObject = unsafe { msg_send![item, coerceToDescriptorType: FILE_URL] };
        if url_desc.is_null() {
            return None;
        }
        let data: *mut AnyObject = unsafe { msg_send![url_desc, data] };
        if data.is_null() {
            return None;
        }
        let len: usize = unsafe { msg_send![data, length] };
        let bytes: *const u8 = unsafe { msg_send![data, bytes] };
        if bytes.is_null() || len == 0 {
            return None;
        }
        let text = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(bytes, len) }).to_string();
        let url: *mut AnyObject = unsafe { msg_send![class!(NSURL), URLWithString: &*NSString::from_str(text.trim_end_matches('\0'))] };
        if url.is_null() {
            return None;
        }
        let path: *mut AnyObject = unsafe { msg_send![url, path] };
        if path.is_null() {
            return None;
        }
        let c: *const std::os::raw::c_char = unsafe { msg_send![path, UTF8String] };
        (!c.is_null()).then(|| std::path::PathBuf::from(unsafe { std::ffi::CStr::from_ptr(c) }.to_string_lossy().to_string()))
    }

    unsafe fn take_event(event: *mut AnyObject) {
        if event.is_null() {
            return;
        }
        let list: *mut AnyObject = unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
        if list.is_null() {
            return;
        }
        let n: isize = unsafe { msg_send![list, numberOfItems] };
        let mut found = Vec::new();
        if n <= 0 {
            found.extend(unsafe { path_of(list) });
        }
        for i in 1..=n.max(0) {
            let item: *mut AnyObject = unsafe { msg_send![list, descriptorAtIndex: i] };
            found.extend(unsafe { path_of(item) });
        }
        super::QUEUE.lock().unwrap().extend(found);
    }

    /// Puts the handler in place (when the app will finish launching). Called once, before the
    /// window opens.
    pub fn install() {
        let run = || unsafe {
            // `Handler::alloc` registers the class with the runtime the first time.
            let handler: Retained<Handler> = msg_send![Handler::alloc(), init];
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            if !center.is_null() {
                let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
                let _: () = msg_send![center, addObserver: &*handler, selector: sel!(willFinishLaunching:), name: &*name, object: std::ptr::null_mut::<AnyObject>()];
            }
            // It lives as long as the app (the notification centre and the event manager don't
            // keep it).
            std::mem::forget(handler);
        };
        let _ = objc2::exception::catch(std::panic::AssertUnwindSafe(run));
    }
}

/// Starts taking the documents macOS opens with YA! Font (nothing to do elsewhere).
pub fn install() {
    #[cfg(target_os = "macos")]
    mac::install();
}
