//! Capture macOS `kAEOpenDocuments` (`'aevt'/'odoc'`) Apple Events from process
//! startup so cold-launch Finder "Open With" and `open -a VidP <file>` never
//! get dropped before `tao` installs its `RunEvent::Opened` callback.

use objc2::rc::Retained;
use objc2::{AnyThread, define_class, msg_send, sel};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSObject};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const K_CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
const K_AE_OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
const KEY_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

type OpenCallback = Box<dyn Fn(PathBuf) + Send + Sync>;

static PENDING: Mutex<Option<PathBuf>> = Mutex::new(None);
static CALLBACK: OnceLock<OpenCallback> = OnceLock::new();
static HANDLER_ALIVE: OnceLock<usize> = OnceLock::new();

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "VidpOpenDocHandler"]
    struct OpenDocHandler;

    impl OpenDocHandler {
        #[unsafe(method(handleOpenDocuments:withReplyEvent:))]
        fn handle_open_documents(
            &self,
            event: Option<&NSAppleEventDescriptor>,
            _reply: Option<&NSAppleEventDescriptor>,
        ) {
            if let Some(event) = event
                && let Some(path) = extract_first_file_path(event)
            {
                eprintln!("[open] apple-event odoc: {}", path.display());
                dispatch_open(path);
            }
        }
    }
);

fn extract_first_file_path(event: &NSAppleEventDescriptor) -> Option<PathBuf> {
    let direct: Option<Retained<NSAppleEventDescriptor>> =
        unsafe { msg_send![event, paramDescriptorForKeyword: KEY_DIRECT_OBJECT] };
    let direct = direct?;
    let count = direct.numberOfItems();
    if count > 0 {
        for idx in 1..=count {
            if let Some(item) = direct.descriptorAtIndex(idx)
                && let Some(url) = item.fileURLValue()
                && let Some(path) = url.path()
            {
                return Some(PathBuf::from(path.to_string()));
            }
        }
        None
    } else {
        let url = direct.fileURLValue()?;
        let path = url.path()?;
        Some(PathBuf::from(path.to_string()))
    }
}

fn dispatch_open(path: PathBuf) {
    if let Some(cb) = CALLBACK.get() {
        cb(path);
    } else if let Ok(mut slot) = PENDING.lock() {
        *slot = Some(path);
    }
}

/// Register our `kAEOpenDocuments` Apple Event handler before Tauri/AppKit
/// starts creating windows or pumping runloops.
pub fn install() {
    HANDLER_ALIVE.get_or_init(|| {
        let handler: Retained<OpenDocHandler> = unsafe { msg_send![OpenDocHandler::alloc(), init] };
        let mgr = NSAppleEventManager::sharedAppleEventManager();
        unsafe {
            let _: () = msg_send![
                &*mgr,
                setEventHandler: &*handler,
                andSelector: sel!(handleOpenDocuments:withReplyEvent:),
                forEventClass: K_CORE_EVENT_CLASS,
                andEventID: K_AE_OPEN_DOCUMENTS
            ];
        }
        // Keep the ObjC handler alive for the process lifetime.
        Retained::into_raw(handler) as usize
    });
}

/// Take any file path received before `setup()` finished.
pub fn take_pending() -> Option<PathBuf> {
    PENDING.lock().ok().and_then(|mut slot| slot.take())
}

/// Register the runtime open callback and immediately flush any pending path.
pub fn set_handler(cb: impl Fn(PathBuf) + Send + Sync + 'static) {
    let _ = CALLBACK.set(Box::new(cb));
    if let Some(path) = take_pending()
        && let Some(cb) = CALLBACK.get()
    {
        cb(path);
    }
}
