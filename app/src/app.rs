use std::fs;
use std::time::Instant;

use anyhow::{Context, Result};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use wry::WebContext;

use crate::{config, logging, memory, platform, tray, webview, window};

#[derive(Clone, Debug)]
pub enum UserEvent {
    Show,
    Hide,
    Reload,
    Quit,
    About,
    OpenDataFolder,
    PageFinished,
    AudioChanged(bool),
    BackToSpotify,
    #[cfg(feature = "extensions")]
    ExtensionPage(String),
    #[cfg(feature = "extensions")]
    ExtensionReady(String),
}

pub fn run() -> Result<()> {
    let started = Instant::now();
    logging::mark_start(started);

    let options = config::Options::from_env();
    fs::create_dir_all(&options.data_dir)
        .with_context(|| format!("could not create {}", options.data_dir.display()))?;
    logging::init(&options.log_path);
    logging::log(format!(
        "start pid={} version={} data_dir={} start_url={}",
        std::process::id(),
        config::APP_VERSION,
        options.data_dir.display(),
        options.start_url
    ));
    logging::log(format!(
        "policy trim_sec={} pause_sec={} gap_sec={}",
        options.trim_interval.as_secs(),
        options.pause_debounce.as_secs(),
        options.post_gap_delay.as_secs()
    ));
    if let Some(page) = &options.extension_page {
        logging::log(format!("extension_page_requested name={page}"));
    }

    if !platform::acquire_single_instance() {
        logging::log("another instance is already running");
        return Ok(());
    }

    let state = config::WindowState::load(&options.data_dir);
    logging::log(format!(
        "window_state width={:.0} height={:.0} maximized={} position={:?}",
        state.width, state.height, state.maximized, state.position
    ));

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = window::create(&event_loop, &state)?;

    let mut context = WebContext::new(Some(options.data_dir.join("WebView2")));
    let webview = webview::build(&mut context, &window, &options, proxy.clone())?;
    window::layout(&window, &webview);

    if let Err(error) = webview::watch_audio(&webview, proxy.clone()) {
        logging::log(format!("audio_watch_error={error}"));
    }

    if state.maximized {
        window.set_maximized(true);
        logging::log("window_maximized_from_state");
    }
    window.set_visible(true);
    window.set_focus();

    let client = window.inner_size();
    let outer = window.outer_size();
    logging::log(format!(
        "window_ready_ms={} client={}x{} outer={}x{}",
        started.elapsed().as_millis(),
        client.width,
        client.height,
        outer.width,
        outer.height
    ));

    let tray = match tray::setup(proxy.clone()) {
        Ok(tray) => Some(tray),
        Err(error) => {
            logging::log(format!("tray_error={error:#}"));
            None
        }
    };

    let data_dir = options.data_dir.clone();
    let start_url = options.start_url.clone();
    #[cfg(feature = "extensions")]
    let mut pending_page = options.extension_page.clone();
    let mut policy = if options.no_trim {
        logging::log("memory policy disabled by --no-trim");
        None
    } else {
        Some(memory::TrimPolicy::new(
            options.trim_interval,
            options.pause_debounce,
            options.post_gap_delay,
        ))
    };
    let mut playing = false;
    let mut hidden = false;
    // `ControlFlow::Exit` must not be overwritten by the memory-policy deadline
    // below, otherwise the tray Close item only saves state and the process
    // keeps running in the background.
    let mut should_exit = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                window::save_state(&window, &data_dir);
                if tray.is_some() {
                    window::hide(&window);
                    hidden = true;
                    if !playing {
                        memory::park(&webview);
                    }
                    logging::log("close_requested_hidden_to_tray");
                } else {
                    logging::log("close_requested_exit");
                    should_exit = true;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                window::layout(&window, &webview);
            }
            Event::WindowEvent {
                event: WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                window::layout(&window, &webview);
                logging::log("scale_factor_changed");
            }
            Event::UserEvent(UserEvent::Show) => {
                if hidden {
                    hidden = false;
                    memory::wake(&webview);
                }
                window::show(&window);
                logging::log("window_shown");
            }
            Event::UserEvent(UserEvent::Hide) => {
                window::hide(&window);
                hidden = true;
                if !playing {
                    memory::park(&webview);
                }
                window::save_state(&window, &data_dir);
                logging::log("window_hidden");
            }
            Event::UserEvent(UserEvent::Reload) => {
                let _ = webview.reload();
                logging::log("reload_requested");
            }
            Event::UserEvent(UserEvent::Quit) => {
                window::save_state(&window, &data_dir);
                logging::log("quit_requested");
                should_exit = true;
            }
            Event::UserEvent(UserEvent::About) => {
                platform::show_about();
            }
            Event::UserEvent(UserEvent::OpenDataFolder) => {
                platform::open_path(&data_dir);
            }
            Event::UserEvent(UserEvent::BackToSpotify) => {
                let _ = webview.load_url(&start_url);
                logging::log("navigate=spotify");
            }
            #[cfg(feature = "extensions")]
            Event::UserEvent(UserEvent::ExtensionPage(folder)) => {
                if let Some(url) = crate::extensions::settings_url(&folder) {
                    let _ = webview.load_url(&url);
                    logging::log(format!("navigate=extension name={folder} url={url}"));
                } else {
                    // The extension finished registering before the click, or
                    // has no settings page of its own.
                    pending_page = Some(folder.clone());
                    logging::log(format!("extension_page_pending name={folder}"));
                }
            }
            #[cfg(feature = "extensions")]
            Event::UserEvent(UserEvent::ExtensionReady(folder)) => {
                if pending_page
                    .as_deref()
                    .is_some_and(|pending| pending.eq_ignore_ascii_case(&folder))
                {
                    if let Some(url) = crate::extensions::settings_url(&folder) {
                        pending_page = None;
                        let _ = webview.load_url(&url);
                        logging::log(format!("navigate=extension name={folder} url={url}"));
                    }
                }
            }
            Event::UserEvent(UserEvent::PageFinished) => {
                if let Some(policy) = policy.as_mut() {
                    policy.on_page_finished(Instant::now());
                }
                logging::log("page_finished_tracked");
            }
            Event::UserEvent(UserEvent::AudioChanged(is_playing)) => {
                if is_playing {
                    memory::wake(&webview);
                }
                playing = is_playing;
                if let Some(policy) = policy.as_mut() {
                    policy.on_audio_changed(Instant::now(), is_playing);
                }
                logging::log(format!("audio_playing={is_playing}"));
            }
            Event::LoopDestroyed => {
                window::save_state(&window, &data_dir);
                logging::log("loop_destroyed");
            }
            _ => {}
        }

        if should_exit {
            *control_flow = ControlFlow::Exit;
            return;
        }

        if let Some(policy) = policy.as_mut() {
            let action = policy.poll(Instant::now());
            memory::apply(&webview, action);
            *control_flow = ControlFlow::WaitUntil(policy.next_deadline());
        }
    });
}
