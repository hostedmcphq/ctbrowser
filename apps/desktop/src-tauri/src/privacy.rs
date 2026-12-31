//! Do Not Track, Global Privacy Control and Block WebRTC (docs/09 §11.4; Android TabWebViews
//! `privacyHeaders` and `applyPrefs`): two request headers on the loads the app starts, and
//! document-start scripts in every frame, the data saver's among them.
use ct_core::domain::model::Settings;
use tauri::Url;

/// Android `DO_NOT_TRACK_JS`.
pub const DO_NOT_TRACK_JS: &str = "try{Object.defineProperty(Navigator.prototype,'doNotTrack',{get:function(){return '1';},configurable:true});}catch(e){}";
/// Android `GPC_JS`.
pub const GPC_JS: &str = "try{Object.defineProperty(Navigator.prototype,'globalPrivacyControl',{get:function(){return true;},configurable:true,enumerable:true});}catch(e){}";
/// Android's Block WebRTC script: the API goes from the window and from the frames the page makes.
const NO_WEBRTC_JS: &str = include_str!("../../../android/app/src/main/assets/js/no_webrtc.js");

/// The headers of a load the app starts, the only loads that can carry them: `DNT` with Send a
/// "Do Not Track" request, `Sec-GPC` with Ask sites not to sell or share my data.
pub fn headers(s: &Settings) -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    if s.do_not_track {
        out.push(("DNT", "1"));
    }
    if s.gpc {
        out.push(("Sec-GPC", "1"));
    }
    out
}

/// `headers` for a load of `url` with the settings as saved; none for an address that is no web
/// page.
pub fn load_headers(url: &Url) -> Vec<(&'static str, &'static str)> {
    if !matches!(url.scheme(), "http" | "https") {
        return Vec::new();
    }
    ct_core::api::settings::get_settings()
        .map(|s| headers(&s))
        .unwrap_or_default()
}

/// The document-start scripts the three switches ask for, for every frame of a page.
pub fn switches(s: &Settings) -> Vec<&'static str> {
    let mut out = Vec::new();
    if s.do_not_track {
        out.push(DO_NOT_TRACK_JS);
    }
    if s.gpc {
        out.push(GPC_JS);
    }
    if s.block_webrtc {
        out.push(NO_WEBRTC_JS);
    }
    out
}

/// The script that makes videos wait for a tap, for every frame of a page while the data saver
/// holds (`metered`: the network costs money).
pub fn saver(s: &Settings, metered: bool) -> Option<String> {
    s.saves_data(metered)
        .then(ct_core::api::settings::video_script)
}

/// Both: what the engines put into every frame of a page. Windows keeps the two apart, because
/// only the data saver's follows the network.
#[cfg_attr(windows, allow(dead_code))]
pub fn scripts(s: &Settings, metered: bool) -> Vec<String> {
    let mut out: Vec<String> = switches(s).into_iter().map(String::from).collect();
    out.extend(saver(s, metered));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(do_not_track: bool, gpc: bool, block_webrtc: bool) -> Settings {
        Settings {
            do_not_track,
            gpc,
            block_webrtc,
            ..Default::default()
        }
    }

    #[test]
    fn headers_follow_the_two_switches() {
        assert!(headers(&with(false, false, true)).is_empty());
        assert_eq!(headers(&with(true, false, false)), [("DNT", "1")]);
        assert_eq!(
            headers(&with(true, true, false)),
            [("DNT", "1"), ("Sec-GPC", "1")]
        );
        // As saved by a new install: Global Privacy Control alone.
        assert_eq!(headers(&Settings::default()), [("Sec-GPC", "1")]);
    }

    #[test]
    fn videos_wait_while_the_data_saver_holds() {
        let holds = |data_saver: &str, metered| {
            let s = Settings {
                data_saver: data_saver.into(),
                ..with(false, false, false)
            };
            scripts(&s, metered) == [ct_core::api::settings::video_script()]
        };
        assert!(!holds("off", true));
        assert!(!holds("mobile", false));
        assert!(holds("mobile", true));
        assert!(holds("always", false));
    }

    #[test]
    fn scripts_follow_their_switches() {
        let scripts = |s: &Settings| scripts(s, true);
        assert!(scripts(&with(false, false, false)).is_empty());
        let webrtc = scripts(&with(false, false, true));
        assert_eq!(webrtc.len(), 1);
        assert!(webrtc[0].contains("RTCPeerConnection"));
        let gpc = scripts(&with(false, true, false));
        assert_eq!(gpc.len(), 1);
        assert!(gpc[0].contains("globalPrivacyControl"));
        let dnt = scripts(&with(true, false, false));
        assert_eq!(dnt.len(), 1);
        assert!(dnt[0].contains("doNotTrack"));
        assert_eq!(scripts(&with(true, true, true)).len(), 3);
    }

    /// The two one-line scripts are Android's, letter for letter.
    #[test]
    fn the_scripts_are_android_s() {
        let android = include_str!(
            "../../../android/app/src/main/kotlin/com/ctbrowser/browser/TabWebViews.kt"
        );
        assert!(android.contains(DO_NOT_TRACK_JS));
        assert!(android.contains(GPC_JS));
    }

    #[test]
    fn only_web_pages_get_headers() {
        assert!(load_headers(&"about:blank".parse().unwrap()).is_empty());
        assert!(load_headers(&"file:///tmp/a.html".parse().unwrap()).is_empty());
    }
}
