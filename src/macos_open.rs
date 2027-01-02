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
    define_class, ffi, msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, Bool, Imp, Sel},
    sel, AnyThread,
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
const NS_APPLICATION_DELEGATE_REPLY_FAILURE: usize = 2;

static PENDING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static REPAINT_CTX: OnceLock<egui::Context> = OnceLock::new();

/// Paths received from Finder since the last call.
pub fn take_pending() -> Vec<PathBuf> {
    let mut queue = PENDING.lock().unwrap_or_else(|p| p.into_inner());
    std::mem::take(&mut *queue)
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
    {
        let mut queue = PENDING.lock().unwrap_or_else(|p| p.into_inner());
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

/// True when `input` contains a percent-escape (`%` followed by two hex
/// digits), as in an encoded URL path.
fn has_percent_escape(input: &str) -> bool {
    input.as_bytes().windows(3).any(|w| {
        w[0] == b'%' && (w[1] as char).is_ascii_hexdigit() && (w[2] as char).is_ascii_hexdigit()
    })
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
        let stripped = path_part.split(['?', '#']).next().unwrap_or(&path_part);
        let decoded = percent_decode(stripped)?;
        if decoded.contains('\0') {
            return None;
        }
        let path = PathBuf::from(decoded);
        return path.is_absolute().then_some(path);
    }
    // A bare (non-URL) descriptor string carrying percent-escapes is an
    // encoded URL path without its scheme; queueing it literally would
    // open a non-existent "%20" path, so reject it and drop the fallback.
    // Real files (including names with a literal '%') arrive through
    // `fileURLValue` above and are unaffected.
    if raw.contains('\0') || has_percent_escape(raw) {
        return None;
    }
    let path = Path::new(raw);
    path.is_absolute().then(|| path.to_path_buf())
}

fn validate_open_path(raw: &str) -> Option<PathBuf> {
    if raw.is_empty() || raw.contains('\0') {
        return None;
    }
    let path = Path::new(raw);
    path.is_absolute().then(|| path.to_path_buf())
}

fn descriptor_path(descriptor: &NSAppleEventDescriptor) -> Option<PathBuf> {
    if let Some(url) = descriptor.fileURLValue() {
        if let Some(path) = url.path().and_then(|p| validate_open_path(&p.to_string())) {
            return Some(path);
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

fn reply_to_open_or_print(reply: usize) {
    // SAFETY: `NSApplication.sharedApplication` returns either null or the main
    // AppKit singleton, which accepts `replyToOpenOrPrint:` with an
    // `NSApplicationDelegateReply` value.
    unsafe {
        if let Some(ns_app_cls) = AnyClass::get(c"NSApplication") {
            let ns_app: *mut AnyObject = msg_send![ns_app_cls, sharedApplication];
            if !ns_app.is_null() {
                let _: () = msg_send![ns_app, replyToOpenOrPrint: reply];
            }
        }
    }
}

/// `application:openFiles:` injected into winit's delegate class.
extern "C" fn delegate_open_files(
    _this: &AnyObject,
    _sel: Sel,
    _app: &AnyObject,
    filenames: *mut AnyObject,
) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut queued_any = false;
        if !filenames.is_null() {
            if let (Some(ns_array_cls), Some(ns_string_cls)) =
                (AnyClass::get(c"NSArray"), AnyClass::get(c"NSString"))
            {
                // SAFETY: Validate that AppKit passed a non-null NSArray and that each
                // element is a non-null NSString before dereferencing, then reply per
                // the NSApplicationDelegate contract.
                unsafe {
                    let is_array: Bool = msg_send![filenames, isKindOfClass: ns_array_cls];
                    if is_array == Bool::YES {
                        let count: usize = msg_send![filenames, count];
                        for index in 0..count {
                            let item: *mut AnyObject = msg_send![filenames, objectAtIndex: index];
                            if item.is_null() {
                                continue;
                            }
                            let is_string: Bool = msg_send![item, isKindOfClass: ns_string_cls];
                            if is_string == Bool::YES {
                                let s = &*(item as *const NSString);
                                if let Some(path) = validate_open_path(&s.to_string()) {
                                    queue_path(path);
                                    queued_any = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        reply_to_open_or_print(if queued_any {
            NS_APPLICATION_DELEGATE_REPLY_SUCCESS
        } else {
            NS_APPLICATION_DELEGATE_REPLY_FAILURE
        });
    }));
}

/// `application:openFile:` injected into winit's delegate class.
extern "C" fn delegate_open_file(
    _this: &AnyObject,
    _sel: Sel,
    _app: &AnyObject,
    filename: *mut AnyObject,
) -> Bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if filename.is_null() {
            return Bool::NO;
        }
        let Some(ns_string_cls) = AnyClass::get(c"NSString") else {
            return Bool::NO;
        };
        // SAFETY: Verify non-null and NSString class membership before reading.
        unsafe {
            let is_string: Bool = msg_send![filename, isKindOfClass: ns_string_cls];
            if is_string != Bool::YES {
                return Bool::NO;
            }
            let s = &*(filename as *const NSString);
            let Some(path) = validate_open_path(&s.to_string()) else {
                return Bool::NO;
            };
            queue_path(path);
            Bool::YES
        }
    }))
    .unwrap_or(Bool::NO)
}

/// Inject `application:openFiles:` and `application:openFile:` into winit's
/// internal `WinitApplicationDelegate` class.
///
/// Coupling note: `WinitApplicationDelegate` is an internal class name in
/// `winit`. Re-verify cold-launch Finder "Open With" handling whenever
/// upgrading `eframe` / `winit`.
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
            std::mem::transmute::<extern "C" fn(&AnyObject, Sel, &AnyObject, *mut AnyObject), Imp>(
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
                extern "C" fn(&AnyObject, Sel, &AnyObject, *mut AnyObject) -> Bool,
                Imp,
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
        assert_eq!(validate_fallback_path("/tmp/issue%201.cbz"), None);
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
        // A literal '%' that is not a percent-escape stays a valid path.
        assert_eq!(
            validate_fallback_path("/tmp/100%.cbz"),
            Some(PathBuf::from("/tmp/100%.cbz"))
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

    #[test]
    fn fallback_path_strips_query_fragment_and_rejects_nul() {
        assert_eq!(
            validate_fallback_path("file:///tmp/issue%201.cbz?foo=bar"),
            Some(PathBuf::from("/tmp/issue 1.cbz"))
        );
        assert_eq!(
            validate_fallback_path("file:///tmp/issue%201.cbz#page=2"),
            Some(PathBuf::from("/tmp/issue 1.cbz"))
        );
        assert_eq!(validate_fallback_path("file:///tmp/bad%00name.cbz"), None);
        assert_eq!(validate_fallback_path("/tmp/bad\0name.cbz"), None);
    }

    #[test]
    fn pending_mutex_recovers_after_poison() {
        let _ = std::panic::catch_unwind(|| {
            let _guard = PENDING.lock().unwrap();
            panic!("intentional poison");
        });
        queue_path(PathBuf::from("/tmp/recovered.cbz"));
        let drained = take_pending();
        PENDING.clear_poison();
        assert!(drained.contains(&PathBuf::from("/tmp/recovered.cbz")));
    }
}
