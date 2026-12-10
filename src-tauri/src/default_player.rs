//! "Make default player": registers VidP as the app that opens video files.

/// Concrete video types from `CFBundleDocumentTypes`. Fixed identifiers rather
/// than file extensions: on a developer's Mac `.ts` means TypeScript.
#[cfg(target_os = "macos")]
const VIDEO_TYPES: &[&str] = &[
    "public.mpeg-4",
    "com.apple.quicktime-movie",
    "com.apple.m4v-video",
    "public.avi",
    "public.mpeg",
    "public.mpeg-2-video",
    "public.mpeg-2-transport-stream",
    "public.3gpp",
    "org.matroska.mkv",
    "org.webmproject.webm",
    "com.microsoft.windows-media-wmv",
];

/// The types that decide whether VidP counts as the default.
#[cfg(target_os = "macos")]
const COMMON_TYPES: &[&str] = &[
    "public.mpeg-4",
    "com.apple.quicktime-movie",
    "org.matroska.mkv",
];

// Deprecated in favour of NSWorkspace calls that need the UniformTypeIdentifiers
// crate; these do the same job without a new dependency.
#[cfg(target_os = "macos")]
#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn LSSetDefaultRoleHandlerForContentType(
        content_type: *const std::ffi::c_void,
        role: u32,
        bundle_id: *const std::ffi::c_void,
    ) -> i32;
    fn LSCopyDefaultRoleHandlerForContentType(
        content_type: *const std::ffi::c_void,
        role: u32,
    ) -> *mut std::ffi::c_void;
}

#[cfg(target_os = "macos")]
const ROLES_ALL: u32 = u32::MAX;

#[cfg(target_os = "macos")]
pub fn is_default(bundle_id: &str) -> bool {
    use objc2::rc::Retained;
    use objc2_foundation::NSString;

    COMMON_TYPES.iter().all(|uti| {
        let uti = NSString::from_str(uti);
        // SAFETY: NSString is toll-free bridged to CFString, and a "Copy"
        // function returns a +1 reference that `Retained` takes over.
        let handler = unsafe {
            let raw =
                LSCopyDefaultRoleHandlerForContentType(Retained::as_ptr(&uti).cast(), ROLES_ALL);
            Retained::from_raw(raw.cast::<NSString>())
        };
        handler.is_some_and(|h| h.to_string().eq_ignore_ascii_case(bundle_id))
    })
}

#[cfg(target_os = "macos")]
pub fn make_default(bundle_id: &str) -> Result<(), String> {
    use objc2::rc::Retained;
    use objc2_foundation::NSString;

    let id = NSString::from_str(bundle_id);
    let mut failed = None;
    for uti in VIDEO_TYPES {
        let uti = NSString::from_str(uti);
        // SAFETY: both strings outlive the call; NSString bridges to CFString.
        let status = unsafe {
            LSSetDefaultRoleHandlerForContentType(
                Retained::as_ptr(&uti).cast(),
                ROLES_ALL,
                Retained::as_ptr(&id).cast(),
            )
        };
        if status != 0 {
            failed = Some(status);
        }
    }
    match failed {
        Some(status) => Err(format!("macOS refused some video types (error {status})")),
        None => Ok(()),
    }
}

#[cfg(not(target_os = "macos"))]
pub fn is_default(_bundle_id: &str) -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn make_default(_bundle_id: &str) -> Result<(), String> {
    Err("not available on this platform yet".into())
}
