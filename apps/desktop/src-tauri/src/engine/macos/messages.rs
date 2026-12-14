//! The page's `ct` messages (pagekit): main frame only, handled off the main thread by
//! `crate::tabs::page_message`.
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::NSString;
use objc2_web_kit::{WKScriptMessage, WKScriptMessageHandler, WKUserContentController};

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = u32]
    pub struct CtMessages;

    unsafe impl NSObjectProtocol for CtMessages {}

    unsafe impl WKScriptMessageHandler for CtMessages {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn did_receive(&self, _controller: &WKUserContentController, message: &WKScriptMessage) {
            unsafe {
                if !message.frameInfo().isMainFrame() {
                    return;
                }
                if let Ok(body) = message.body().downcast::<NSString>() {
                    crate::tabs::page_message(*self.ivars(), body.to_string());
                }
            }
        }
    }
);

impl CtMessages {
    pub fn new(mtm: MainThreadMarker, tab: u32) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(tab);
        unsafe { msg_send![super(this), init] }
    }
}
