//! The page's UI delegate (docs/superpowers/plans/2026-12-09-desktop-p2-page.md, Task 7). wry's
//! own delegate grants every camera and microphone request; this proxy asks the site's setting or
//! the sheet instead (prompts.rs). Everything else, such as the file picker and new windows, goes
//! to wry's delegate.
use block2::DynBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_web_kit::{
    WKFrameInfo, WKMediaCaptureType, WKPermissionDecision, WKSecurityOrigin, WKUIDelegate,
    WKWebView,
};

use ct_core::domain::model::SitePermission;

pub struct UiIvars {
    tab: u32,
    inner: Retained<ProtocolObject<dyn WKUIDelegate>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = UiIvars]
    pub struct CtUi;

    impl CtUi {
        /// WebKit reads which delegate methods exist when the delegate is set: ours and wry's.
        #[unsafe(method(respondsToSelector:))]
        fn responds_to_selector(&self, sel: Sel) -> bool {
            let mine: bool = unsafe { msg_send![super(self), respondsToSelector: sel] };
            mine || unsafe { msg_send![&*self.ivars().inner, respondsToSelector: sel] }
        }

        /// What this class does not implement, wry's delegate answers.
        #[unsafe(method(forwardingTargetForSelector:))]
        fn forwarding_target(&self, _sel: Sel) -> *mut AnyObject {
            Retained::as_ptr(&self.ivars().inner) as *mut AnyObject
        }
    }

    unsafe impl NSObjectProtocol for CtUi {}

    unsafe impl WKUIDelegate for CtUi {
        /// Camera and microphone: the site's setting, else the sheet in the tab in view. WebKit's
        /// own prompt (Prompt) is never used.
        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        fn media(
            &self,
            _web_view: &WKWebView,
            origin: &WKSecurityOrigin,
            _frame: &WKFrameInfo,
            kind: WKMediaCaptureType,
            handler: &DynBlock<dyn Fn(WKPermissionDecision)>,
        ) {
            let wanted = match kind {
                WKMediaCaptureType::Camera => vec![SitePermission::Camera],
                WKMediaCaptureType::Microphone => vec![SitePermission::Microphone],
                WKMediaCaptureType::CameraAndMicrophone => {
                    vec![SitePermission::Camera, SitePermission::Microphone]
                }
                _ => Vec::new(),
            };
            let origin = origin_of(origin);
            let held = crate::prompts::OnMain::new(handler.copy());
            crate::tabs::permission(
                self.ivars().tab,
                origin,
                wanted,
                Box::new(move |allow| {
                    let handler = held.into_inner();
                    handler.call((if allow {
                        WKPermissionDecision::Grant
                    } else {
                        WKPermissionDecision::Deny
                    },));
                }),
            );
        }
    }
);

/// `scheme://host[:port]`, as `prompts::may_ask` and the site settings read it.
fn origin_of(origin: &WKSecurityOrigin) -> String {
    let (scheme, host, port) = unsafe {
        (
            origin.protocol().to_string(),
            origin.host().to_string(),
            origin.port(),
        )
    };
    if port > 0 {
        format!("{scheme}://{host}:{port}")
    } else {
        format!("{scheme}://{host}")
    }
}

impl CtUi {
    pub fn new(
        mtm: MainThreadMarker,
        tab: u32,
        inner: Retained<ProtocolObject<dyn WKUIDelegate>>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(UiIvars { tab, inner });
        unsafe { msg_send![super(this), init] }
    }
}
