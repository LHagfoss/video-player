use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::NSString;

#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    /// Returns an owned `id<MTLDevice>`, or nil without a GPU.
    fn MTLCreateSystemDefaultDevice() -> *mut AnyObject;
}

pub fn name() -> Option<String> {
    let device = unsafe { Retained::from_raw(MTLCreateSystemDefaultDevice()) }?;
    let name: Retained<NSString> = unsafe { msg_send![&*device, name] };
    Some(name.to_string())
}
