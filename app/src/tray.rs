use anyhow::{Context, Result};
#[cfg(feature = "extensions")]
use muda::Submenu;
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tao::event_loop::EventLoopProxy;
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::app::UserEvent;
use crate::assets;
use crate::config::APP_NAME;

pub fn setup(proxy: EventLoopProxy<UserEvent>) -> Result<TrayIcon> {
    let show = MenuItem::with_id("show", "Show Rustify Reworked", true, None);
    let hide = MenuItem::with_id("hide", "Hide to tray", true, None);
    let reload = MenuItem::with_id("reload", "Reload player", true, None);
    let data = MenuItem::with_id("data", "Open data folder", true, None);
    let about = MenuItem::with_id("about", "About Rustify Reworked", true, None);
    let quit = MenuItem::with_id("quit", "Close Rustify Reworked", true, None);
    let separator_one = PredefinedMenuItem::separator();
    let separator_two = PredefinedMenuItem::separator();

    #[cfg(feature = "extensions")]
    let extensions_menu = Submenu::new("Extensions", true);
    #[cfg(feature = "extensions")]
    let extension_names = crate::extensions::names();
    #[cfg(feature = "extensions")]
    {
        if extension_names.is_empty() {
            extensions_menu.append(&MenuItem::with_id(
                "ext:none",
                "No extensions loaded",
                false,
                None,
            ))?;
        }
        for (index, name) in extension_names.iter().enumerate() {
            extensions_menu.append(&MenuItem::with_id(
                format!("ext:{index}"),
                format!("{name} settings…"),
                true,
                None,
            ))?;
        }
    }

    #[cfg(feature = "extensions")]
    let home = MenuItem::with_id("home", "Back to Spotify", true, None);
    #[cfg(feature = "extensions")]
    let separator_three = PredefinedMenuItem::separator();

    #[cfg(feature = "extensions")]
    let menu = Menu::with_items(&[
        &show,
        &hide,
        &reload,
        &home,
        &separator_three,
        &extensions_menu,
        &separator_one,
        &data,
        &about,
        &separator_two,
        &quit,
    ])?;
    #[cfg(not(feature = "extensions"))]
    let menu = Menu::with_items(&[
        &show,
        &hide,
        &reload,
        &separator_one,
        &data,
        &about,
        &separator_two,
        &quit,
    ])?;

    let click_proxy = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        let opened = matches!(
            event,
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            }
        );
        if opened {
            let _ = click_proxy.send_event(UserEvent::Show);
        }
    }));

    let menu_proxy = proxy;
    #[cfg(feature = "extensions")]
    let menu_extensions = extension_names;
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let id = event.id().as_ref().to_string();
        #[cfg(feature = "extensions")]
        if let Some(index) = id
            .strip_prefix("ext:")
            .and_then(|value| value.parse::<usize>().ok())
        {
            if let Some(name) = menu_extensions.get(index) {
                let _ = menu_proxy.send_event(UserEvent::ExtensionPage(name.clone()));
            }
            return;
        }
        let mapped = match id.as_str() {
            "show" => Some(UserEvent::Show),
            "hide" => Some(UserEvent::Hide),
            "reload" => Some(UserEvent::Reload),
            "data" => Some(UserEvent::OpenDataFolder),
            "about" => Some(UserEvent::About),
            "quit" => Some(UserEvent::Quit),
            "home" => Some(UserEvent::BackToSpotify),
            _ => None,
        };
        if let Some(event) = mapped {
            let _ = menu_proxy.send_event(event);
        }
    }));

    let icon = assets::tray_icon()?;
    TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon(icon)
        .with_tooltip(APP_NAME)
        .with_menu_on_left_click(false)
        .build()
        .context("could not create the system tray icon")
}
