use anyhow::{Context, Result};
use tao::event_loop::EventLoopProxy;
use tao::window::Window;
use url::Url;
use webview2_com::{
    IsDocumentPlayingAudioChangedEventHandler,
    Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2_8},
};
use windows::core::Interface;
use wry::{
    NewWindowResponse, PageLoadEvent, PermissionResponse, Theme, WebContext, WebView,
    WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows,
};

use crate::app::UserEvent;
use crate::config::{is_allowed_host, Options};
use crate::logging;
use crate::platform;
use crate::window;

const BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI --autoplay-policy=no-user-gesture-required";

/// Scoped cosmetic rule requested for the rework: hide Spotify's Premium upsell
/// surfaces (nav button, Premium offer dialog) and the "install/download app"
/// link. It does not touch playback, the player, audio-stream ads or any other
/// page UI.
const UPSELL_FILTER_JS: &str = r#"
(function () {
  var css = [
    'button[data-testid="upgrade-button"]',
    '[data-testid="global-nav-bar"] a[href="/download"]',
    'a[href="/download"]',
    '[data-testid*="upsell"]',
    '[data-testid*="premium-upsell"]',
    '[role="dialog"]:has(a[href*="/premium"])',
    '[role="dialog"]:has(button[data-testid*="upgrade"])',
    '[aria-modal="true"]:has(a[href*="/premium"])'
  ].join(',') + '{display:none !important}';
  var OFFER = /(Получи 3 месяца|3 месяца Premium|Бери музыку с собой|Premium за \$?0)/i;
  function apply() {
    if (!document.head) return;
    if (document.getElementById('rustify-hide-upsells')) return;
    var el = document.createElement('style');
    el.id = 'rustify-hide-upsells';
    el.textContent = css;
    document.head.appendChild(el);
  }
  function hideOfferDialogs() {
    var nodes = document.querySelectorAll(
      '[role="dialog"],[aria-modal="true"],[data-testid*="modal"],[data-testid*="upsell"],[class*="upsell"]'
    );
    for (var i = 0; i < nodes.length; i++) {
      var el = nodes[i];
      if (el.getAttribute('data-rustify-hidden') === '1') continue;
      var text = (el.innerText || '').slice(0, 600);
      if (OFFER.test(text) && el.querySelector('a[href*="/premium"], button[data-testid*="upgrade"], button')) {
        el.setAttribute('data-rustify-hidden', '1');
        el.style.setProperty('display', 'none', 'important');
      }
    }
  }
  function start() {
    apply();
    hideOfferDialogs();
    if (document.head) {
      new MutationObserver(apply).observe(document.head, { childList: true });
    }
    if (document.body) {
      var scheduled = false;
      new MutationObserver(function () {
        if (scheduled) return;
        scheduled = true;
        setTimeout(function () {
          scheduled = false;
          hideOfferDialogs();
        }, 300);
      }).observe(document.body, { childList: true, subtree: true });
    }
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', start, { once: true });
  } else {
    start();
  }
})();
"#;

pub fn build(
    context: &mut WebContext,
    window: &Window,
    options: &Options,
    proxy: EventLoopProxy<UserEvent>,
) -> Result<WebView> {
    let mut browser_args = String::from(BROWSER_ARGS);
    if let Some(port) = &options.cdp_port {
        browser_args.push_str(&format!(" --remote-debugging-port={port}"));
    }
    logging::log(format!("browser_args={browser_args}"));

    let navigation_proxy = proxy.clone();
    let load_proxy = proxy.clone();
    #[cfg(feature = "extensions")]
    let install_proxy = proxy.clone();
    let popup_proxy = proxy;

    #[allow(unused_mut)]
    let mut builder = WebViewBuilder::new_with_web_context(context)
        .with_url(&options.start_url)
        .with_bounds(window::initial_content_rect(window))
        .with_theme(Theme::Dark)
        .with_background_color((12, 12, 12, 255))
        .with_autoplay(true)
        .with_devtools(cfg!(any(debug_assertions, feature = "bench")))
        .with_additional_browser_args(&browser_args)
        .with_initialization_script_for_main_only(UPSELL_FILTER_JS, true)
        .with_navigation_handler(move |target: String| {
            let parsed = match Url::parse(&target) {
                Ok(parsed) => parsed,
                Err(_) => {
                    logging::log("nav blocked: invalid url");
                    return false;
                }
            };
            if parsed.scheme() == "https" && is_allowed_host(parsed.host_str()) {
                return true;
            }
            // Extension settings pages (`chrome-extension://<id>/...`) are the
            // only way to reach an extension's own UI in WebView2, because the
            // control has no toolbar or extension manager.
            if parsed.scheme() == "chrome-extension" {
                logging::log(format!("extension_page_open url={target}"));
                return true;
            }
            let host = parsed.host_str().unwrap_or("unknown");
            logging::log(format!(
                "nav blocked host={host} scheme={}",
                parsed.scheme()
            ));
            if matches!(parsed.scheme(), "http" | "https") {
                platform::open_external(parsed.as_str());
            }
            let _ = navigation_proxy.send_event(UserEvent::Show);
            false
        })
        .with_on_page_load_handler(move |event, target: String| {
            let host = Url::parse(&target)
                .ok()
                .and_then(|parsed| parsed.host_str().map(str::to_owned))
                .unwrap_or_else(|| "unknown".to_string());
            let label = match event {
                PageLoadEvent::Started => "started",
                PageLoadEvent::Finished => "finished",
            };
            logging::log(format!("page_load={label} host={host}"));
            if matches!(event, PageLoadEvent::Finished) {
                let _ = load_proxy.send_event(UserEvent::PageFinished);
            }
        })
        .with_permission_handler(|_| PermissionResponse::Deny)
        .with_new_window_req_handler(move |target: String, _features| {
            let host = Url::parse(&target)
                .ok()
                .and_then(|parsed| parsed.host_str().map(str::to_owned))
                .unwrap_or_else(|| "unknown".to_string());
            logging::log(format!("popup blocked host={host}"));
            let _ = popup_proxy.send_event(UserEvent::Show);
            NewWindowResponse::Deny
        })
        .with_download_started_handler(move |target: String, _path| {
            let host = Url::parse(&target)
                .ok()
                .and_then(|parsed| parsed.host_str().map(str::to_owned))
                .unwrap_or_else(|| "unknown".to_string());
            logging::log(format!("download blocked host={host}"));
            false
        });

    #[cfg(feature = "extensions")]
    let extensions = crate::extensions::discover();
    #[cfg(feature = "extensions")]
    if !extensions.is_empty() {
        builder = builder.with_browser_extensions_enabled(true);
        logging::log(format!(
            "browser_extensions_enabled count={}",
            extensions.len()
        ));
    }

    let webview = builder
        .build_as_child(window)
        .context("could not create the Spotify WebView2")?;
    logging::log("player_webview_ready");

    #[cfg(feature = "extensions")]
    if !extensions.is_empty() {
        if let Err(error) = crate::extensions::install(&webview, &extensions, install_proxy) {
            logging::log(format!("extension_install_error={error:#}"));
        }
    }

    Ok(webview)
}

pub fn watch_audio(webview: &WebView, proxy: EventLoopProxy<UserEvent>) -> Result<()> {
    let core: ICoreWebView2_8 = webview
        .webview()
        .cast()
        .context("WebView2 runtime does not expose ICoreWebView2_8")?;

    let handler_proxy = proxy.clone();
    let handler = IsDocumentPlayingAudioChangedEventHandler::create(Box::new(
        move |sender: Option<ICoreWebView2>, _args| {
            if let Some(sender) = sender {
                if let Ok(core) = sender.cast::<ICoreWebView2_8>() {
                    if let Some(playing) = read_playing(&core) {
                        let _ = handler_proxy.send_event(UserEvent::AudioChanged(playing));
                    }
                }
            }
            Ok(())
        },
    ));

    let mut token = 0i64;
    unsafe {
        core.add_IsDocumentPlayingAudioChanged(&handler, &mut token)
            .context("could not subscribe to WebView2 audio state")?;
    }

    if let Some(playing) = read_playing(&core) {
        let _ = proxy.send_event(UserEvent::AudioChanged(playing));
    }
    logging::log(format!("audio_watch_ready token={token}"));
    Ok(())
}

fn read_playing(core: &ICoreWebView2_8) -> Option<bool> {
    let mut playing = windows::core::BOOL::default();
    unsafe { core.IsDocumentPlayingAudio(&mut playing) }.ok()?;
    Some(playing.as_bool())
}
