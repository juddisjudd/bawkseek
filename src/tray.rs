use async_channel::Sender;
use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{SHOW_WINDOW_CMD, SW_HIDE, SW_SHOW, ShowWindow};

/// The exe icon that build.rs embeds; winresource gives the main icon this id.
const ICON_RESOURCE: u16 = 1;
const SHOW: &str = "show";
const QUIT: &str = "quit";

#[derive(Clone, Copy)]
pub enum TrayAction {
    Show,
    Quit,
}

/// Dropping it removes the icon from the notification area.
pub struct Tray {
    _icon: TrayIcon,
}

impl Tray {
    pub fn new() -> Option<Self> {
        let menu = Menu::new();
        let items = [
            MenuItem::with_id(SHOW, "show bawkseek", true, None),
            MenuItem::with_id(QUIT, "quit", true, None),
        ];
        for item in &items {
            menu.append(item).ok()?;
        }
        let icon = Icon::from_resource(ICON_RESOURCE, None)
            .map_err(|err| log::warn!("tray icon: {err}"))
            .ok()?;
        TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip("bawkseek")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map(|icon| Self { _icon: icon })
            .map_err(|err| log::warn!("tray icon: {err}"))
            .ok()
    }
}

/// Sends tray clicks and menu picks to `actions`. The handlers are global, so call this once.
pub fn listen(actions: Sender<TrayAction>) {
    let menu_actions = actions.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let action = if event.id == SHOW {
            TrayAction::Show
        } else if event.id == QUIT {
            TrayAction::Quit
        } else {
            return;
        };
        let _ = menu_actions.try_send(action);
    }));
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = actions.try_send(TrayAction::Show);
        }
    }));
}

pub fn hide(window: &Window) {
    show_window(window, SW_HIDE);
}

pub fn show(window: &Window) {
    show_window(window, SW_SHOW);
    window.activate_window();
}

fn show_window(window: &Window, command: SHOW_WINDOW_CMD) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    if let RawWindowHandle::Win32(handle) = handle.as_raw() {
        // SAFETY: the handle belongs to a live gpui window on this thread.
        unsafe { ShowWindow(handle.hwnd.get() as _, command) };
    }
}
