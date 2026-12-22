//! Native macOS application menu via `muda 0.22` (matching Nuflow and Nufolio).

#[cfg(target_os = "macos")]
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    OpenComics,
    Settings,
    About,
}

#[cfg(target_os = "macos")]
pub struct NativeMenu {
    _menu: muda::Menu,
}

#[cfg(target_os = "macos")]
pub fn install_native_menu(
    on_action: impl Fn(MenuAction) + Send + Sync + 'static,
) -> Option<NativeMenu> {
    use muda::{
        accelerator::{Accelerator, Code, Modifiers},
        Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
    };
    let menu = Menu::new();
    let app_menu = Submenu::new("Nuframe", true);
    let about = MenuItem::with_id("about", "About Nuframe", true, None);
    let prefs = MenuItem::with_id(
        "settings",
        "Settings...",
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::Comma)),
    );
    app_menu.append(&about).ok()?;
    app_menu.append(&PredefinedMenuItem::separator()).ok()?;
    app_menu.append(&prefs).ok()?;
    app_menu.append(&PredefinedMenuItem::separator()).ok()?;
    app_menu.append(&PredefinedMenuItem::quit(None)).ok()?;
    menu.append(&app_menu).ok()?;

    let file_menu = Submenu::new("File", true);
    let open = MenuItem::with_id(
        "open",
        "Add Comics...",
        true,
        Some(Accelerator::new(Some(Modifiers::SUPER), Code::KeyO)),
    );
    file_menu.append(&open).ok()?;
    menu.append(&file_menu).ok()?;

    let edit_menu = Submenu::new("Edit", true);
    edit_menu
        .append(&PredefinedMenuItem::select_all(None))
        .ok()?;
    edit_menu.append(&PredefinedMenuItem::copy(None)).ok()?;
    menu.append(&edit_menu).ok()?;

    menu.init_for_nsapp();
    let handler = Arc::new(move |ev: MenuEvent| match ev.id().as_ref() {
        "open" => on_action(MenuAction::OpenComics),
        "settings" => on_action(MenuAction::Settings),
        "about" => on_action(MenuAction::About),
        _ => {}
    });
    MenuEvent::set_event_handler(Some(handler));
    Some(NativeMenu { _menu: menu })
}

#[cfg(not(target_os = "macos"))]
pub struct NativeMenu;

#[cfg(not(target_os = "macos"))]
pub fn install_native_menu(
    _on_action: impl Fn(MenuAction) + Send + Sync + 'static,
) -> Option<NativeMenu> {
    None
}
