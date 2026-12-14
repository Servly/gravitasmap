//! The app's windows are not web browser tabs: no browser right-click menu (text boxes keep theirs, for copy and paste) and none of the
//! browser's own keys (Ctrl+R and F5 reload, Ctrl+P prints, Ctrl+F opens a find bar, ...). Copy, paste, cut and select-all stay.
//! A plugin, so it holds for every window, the ones made later included (the map, the menu, the editor).
use tauri::plugin::{Builder, TauriPlugin};
use tauri::Runtime;

/// The right-click menu only opens in a place where one types. (The page's own right-button handling still gets the event.)
const NO_MENU: &str = r#"addEventListener('contextmenu', function (e) {
  var t = e.target;
  if (!(t && t.closest && t.closest('textarea, input:not([type]), input[type=text], input[type=search], input[type=number], input[type=password], input[type=email], input[type=url], [contenteditable=""], [contenteditable="true"]'))) e.preventDefault();
}, true);"#;

pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("calm")
        .js_init_script(NO_MENU)
        .on_webview_ready(|wv| {
            let _ = wv.with_webview(|p| unsafe {
                use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
                use windows::core::Interface;
                let Ok(core) = p.controller().CoreWebView2() else { return };
                let Ok(settings) = core.Settings() else { return };
                if let Ok(s3) = settings.cast::<ICoreWebView2Settings3>() {
                    let _ = s3.SetAreBrowserAcceleratorKeysEnabled(false);
                }
            });
        })
        .build()
}
