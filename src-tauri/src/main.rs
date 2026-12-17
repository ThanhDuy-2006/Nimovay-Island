// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

const LOW_MEM_WEBVIEW2_ARGS: &str = concat!(
    "--renderer-process-limit=3 ",
    "--js-flags=--max-old-space-size=256 ",
    "--disk-cache-size=16777216 ",
    "--media-cache-size=16777216 ",
    "--disable-extensions ",
    "--disable-sync ",
    "--disable-component-update ",
    "--disable-background-networking ",
    "--disable-default-apps ",
    "--disable-domain-reliability ",
    "--no-pings ",
    "--disable-speech-api ",
    "--disable-features=msWebOOUI,msPdfOOUI,Translate,AutofillServerCommunication,OptimizationHints,MediaRouter,DialMediaRouteProvider,SpareRendererForSitePerProcess,BackForwardCache"
);

fn main() {
    if let Some(code) = island_lib::maybe_run_web_login_from_args() {
        std::process::exit(code);
    }
    unsafe {
        std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "0");
        if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", LOW_MEM_WEBVIEW2_ARGS);
        }
    }
    island_lib::run()
}
