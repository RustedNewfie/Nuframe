//! macOS "Open With" / double-click handling.
//!
//! Finder does not pass opened files as command-line arguments; it sends a
//! `kAEOpenDocuments` Apple Event, which eframe/winit ignores. We register an
//! `NSAppleEventManager` handler that queues the received paths; `App::ui`
//! drains the queue each frame (respecting the unsaved-changes guard). The
//! handler also requests a repaint so opening a file while Nuframe is idle in
//! the background still loads it. The bundle must additionally declare the
//! comic archive document type in `Info.plist` (see `scripts/build-universal.sh`),
//! otherwise LaunchServices refuses the open before any event is sent.

use eframe::egui;
use objc2::{
    define_class, ffi, msg_send, rc::Retained, runtime::AnyObject, sel, AnyClass, AnyThread, Bool,
    Sel,
};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter, NSObject,
    NSString,
};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

// FourCC codes from AEDataModel.h / AEEvents.h.
const K_CORE_EVENT_CLASS: u32 = 0x6165_7674; // 'aevt'
const K_AE_OPEN_DOCUMENTS: u32 = 0x6f64_6f63; // 'odoc'
const KEY_DIRECT_OBJECT: u32 = 0x2d2d_2d2d; // '----'
const MAX_PENDING_PATHS: usize = 1024;
const NS_APPLICATION_DELEGATE_REPLY_SUCCESS: usize = 0;

static PENDING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static REPAINT_CTX: OnceLock<egui::Context> = OnceLock::new();

/// Paths received from Finder since the last call.
pub fn take_pending() -> Vec<PathBuf> {
    PENDING
        .lock()
        .map(|mut queue| std::mem::take(&mut *queue))
        .unwrap_or_default()
}

/// Remember the egui context so the Apple Event handler can wake the UI.
pub fn set_repaint_ctx(ctx: egui::Context) {
    let _ = REPAINT_CTX.set(ctx);
}

fn push_pending_bounded(queue: &mut Vec<PathBuf>, path: PathBuf, max: usize) {
    if max == 0 {
        return;
    }
    if queue.len() >= max {
        let excess = queue.len() + 1 - max;
        queue.drain(..excess);
    }
    queue.push(path);
}

fn queue_path(path: PathBuf) {
    if let Ok(mut queue) = PENDING.lock() {
        push_pending_bounded(&mut queue, path, MAX_PENDING_PATHS);
    }
    if let Some(ctx) = REPAINT_CTX.get() {
        ctx.request_repaint();
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn validate_fallback_path(raw: &str) -> Option<PathBuf> {
    if let Some(rest) = raw.strip_prefix("file://") {
        let path_part = if let Some(local) = rest.strip_prefix("localhost/") {
            format!("/{local}")
        } else if rest.starts_with('/') {
            rest.to_string()
        } else {
            return None;
        };
        let decoded = percent_decode(&path_part)?;
        let path = PathBuf::from(decoded);
        return path.is_absolute().then_some(path);
    }
    let path = Path::new(raw);
    path.is_absolute().then(|| path.to_path_buf())
}

fn descriptor_path(descriptor: &NSAppleEventDescriptor) -> Option<PathBuf> {
    if let Some(url) = descriptor.fileURLValue() {
        if let Some(path) = url.path() {
            return Some(PathBuf::from(path.to_string()));
        }
    }
    descriptor
        .stringValue()
        .and_then(|value| validate_fallback_path(&value.to_string()))
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "NuframeOpenDocumentsHandler"]
    struct OpenDocumentsHandler;

    impl OpenDocumentsHandler {
        #[unsafe(method(willFinishLaunching:))]
        fn will_finish_launching(&self, _notification: &NSNotification) {
            // Cold launch: AppKit decides open-documents dispatch during
            // finishLaunching, before the app constructor runs. Re-register the Apple
            // Event handler now and give winit's delegate the
            // application:openFiles:/openFile: methods it lacks, so the
            // queued odoc event is claimed instead of showing
            // "cannot open files in the ... format".
            install_ae_handler();
            inject_delegate_open_methods();
        }

        #[unsafe(method(handleOpenDocuments:withReplyEvent:))]
        fn handle_open_documents(
            &self,
            event: &NSAppleEventDescriptor,
            _reply: &NSAppleEventDescriptor,
        ) {
            let Some(direct) = event.paramDescriptorForKeyword(KEY_DIRECT_OBJECT) else {
                return;
            };
            let count = direct.numberOfItems();
            if count == 0 {
                // Single file sent as a bare descriptor instead of a list.
                if let Some(path) = descriptor_path(&direct) {
                    queue_path(path);
                }
                return;
            }
            // Apple Event lists are 1-based.
            for index in 1..=count {
                if let Some(item) = direct.descriptorAtIndex(index) {
                    if let Some(path) = descriptor_path(&item) {
                        queue_path(path);
                    }
                }
            }
        }
    }
);

fn handler() -> Option<&'static Retained<OpenDocumentsHandler>> {
    static HANDLER: OnceLock<Option<Retained<OpenDocumentsHandler>>> = OnceLock::new();
    HANDLER
        .get_or_init(|| unsafe { msg_send![OpenDocumentsHandler::alloc(), init] })
        .as_ref()
}

fn install_ae_handler() {
    let Some(h) = handler() else {
        eprintln!("nuframe: failed to allocate OpenDocumentsHandler");
        return;
    };
    // SAFETY: the handler object lives for the whole process (OnceLock) and
    // implements `handleOpenDocuments:withReplyEvent:` with the signature
    // NSAppleEventManager expects.
    unsafe {
        NSAppleEventManager::sharedAppleEventManager()
            .setEventHandler_andSelector_forEventClass_andEventID(
                h,
                sel!(handleOpenDocuments:withReplyEvent:),
                K_CORE_EVENT_CLASS,
                K_AE_OPEN_DOCUMENTS,
            );
    }
}

/// `application:openFiles:` injected into winit's delegate class.
extern "C" fn delegate_open_files(
    _this: &AnyObject,
    _sel: Sel,
    _app: &AnyObject,
    filenames: &AnyObject,
) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some(ns_string_cls) = AnyClass::get(c"NSString") else {
            return;
        };
        // SAFETY: AppKit passes an NSArray of paths; validate non-null and
        // NSString class membership before dereferencing each element, and
        // reply to AppKit when finished per NSApplicationDelegate contract.
        unsafe {
            let count: usize = msg_send![filenames, count];
            for index in 0..count {
                let item: *mut AnyObject = msg_send![filenames, objectAtIndex: index];
                if item.is_null() {
                    continue;
                }
                let is_string: Bool = msg_send![item, isKindOfClass: ns_string_cls];
                if is_string == Bool::YES {
                    let s = &*(item as *const NSString);
                    queue_path(PathBuf::from(s.to_string()));
                }
            }
            if let Some(ns_app_cls) = AnyClass::get(c"NSApplication") {
                let ns_app: *mut AnyObject = msg_send![ns_app_cls, sharedApplication];
                if !ns_app.is_null() {
                    let _: () = msg_send![
                        ns_app,
                        replyToOpenOrPrint: NS_APPLICATION_DELEGATE_REPLY_SUCCESS
                    ];
                }
            }
        }
    }));
}

/// `application:openFile:` injected into winit's delegate class.
extern "C" fn delegate_open_file(
    _this: &AnyObject,
    _sel: Sel,
    _app: &AnyObject,
    filename: &NSString,
) -> Bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        queue_path(PathBuf::from(filename.to_string()));
        Bool::YES
    }))
    .unwrap_or(Bool::NO)
}

fn inject_delegate_open_methods() {
    let Some(class) = AnyClass::get(c"WinitApplicationDelegate") else {
        eprintln!("nuframe: WinitApplicationDelegate class not found; skipping open-file hook");
        return;
    };
    // SAFETY: signatures match NSApplicationDelegate's optional
    // application:openFiles: (v@:@@) and application:openFile: (B@:@@);
    // class_addMethod returns Bool::NO if the method already exists.
    unsafe {
        let added_files: Bool = ffi::class_addMethod(
            class as *const AnyClass as *mut AnyClass,
            sel!(application:openFiles:),
            std::mem::transmute::<extern "C" fn(&AnyObject, Sel, &AnyObject, &AnyObject), ffi::Imp>(
                delegate_open_files,
            ),
            c"v@:@@".as_ptr(),
        );
        if added_files == Bool::NO {
            eprintln!("nuframe: application:openFiles: already present on delegate");
        }
        let added_file: Bool = ffi::class_addMethod(
            class as *const AnyClass as *mut AnyClass,
            sel!(application:openFile:),
            std::mem::transmute::<
                extern "C" fn(&AnyObject, Sel, &AnyObject, &NSString) -> Bool,
                ffi::Imp,
            >(delegate_open_file),
            c"B@:@@".as_ptr(),
        );
        if added_file == Bool::NO {
            eprintln!("nuframe: application:openFile: already present on delegate");
        }
    }
}

/// Register the `kAEOpenDocuments` handler. Called early (before
/// `run_native`, so the WillFinishLaunching observer is in place for cold
/// launch) and again from the app constructor (AppKit overwrites the registration
/// during launch; re-registering after launch covers warm opens).
pub fn install() {
    install_ae_handler();
    let Some(h) = handler() else {
        return;
    };
    static OBSERVER: OnceLock<()> = OnceLock::new();
    OBSERVER.get_or_init(|| {
        // SAFETY: handler lives for the whole process and implements
        // `willFinishLaunching:`.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                h,
                sel!(willFinishLaunching:),
                Some(&NSString::from_str(
                    "NSApplicationWillFinishLaunchingNotification",
                )),
                None,
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_path_accepts_absolute_and_file_urls_only() {
        assert_eq!(
            validate_fallback_path("/tmp/issue%201.cbz"),
            None
        );
        assert_eq!(
            validate_fallback_path("file:///tmp/issue%201.cbz"),
            Some(PathBuf::from("/tmp/issue 1.cbz"))
        );
        assert_eq!(
            validate_fallback_path("file://localhost/tmp/issue.cbz"),
            Some(PathBuf::from("/tmp/issue.cbz"))
        );
        assert_eq!(validate_fallback_path("file://example.com/tmp/a.cbz"), None);
        assert_eq!(validate_fallback_path("relative/a.cbz"), None);
        assert_eq!(validate_fallback_path("file:///bad%ZZ.cbz"), None);
        assert_eq!(
            validate_fallback_path("/tmp/a.cbz"),
            Some(PathBuf::from("/tmp/a.cbz"))
        );
    }

    #[test]
    fn push_pending_bounded_drops_oldest_when_full() {
        let mut q = Vec::new();
        for i in 0..5 {
            push_pending_bounded(&mut q, PathBuf::from(format!("/{i}.cbz")), 3);
        }
        assert_eq!(
            q,
            vec![
                PathBuf::from("/2.cbz"),
                PathBuf::from("/3.cbz"),
                PathBuf::from("/4.cbz")
            ]
        );
    }
}
