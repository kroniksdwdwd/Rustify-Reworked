use anyhow::{Context, Result};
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
    let quit = MenuItem::with_id("quit", "Quit", true, None);
    let separator_one = PredefinedMenuItem::separator();
    let separator_two = PredefinedMenuItem::separator();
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
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let mapped = match event.id().as_ref() {
            "show" => Some(UserEvent::Show),
            "hide" => Some(UserEvent::Hide),
            "reload" => Some(UserEvent::Reload),
            "data" => Some(UserEvent::OpenDataFolder),
            "about" => Some(UserEvent::About),
            "quit" => Some(UserEvent::Quit),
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
