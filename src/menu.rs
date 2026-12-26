//! Native macOS application menu via `muda 0.22` (matching Nuflow and Nufolio).

use crate::i18n::Language;

#[cfg(target_os = "macos")]
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    OpenComics,
    Settings,
    About,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuLabels {
    pub app_name: &'static str,
    pub about: String,
    pub settings: String,
    pub file: &'static str,
    pub open: String,
    pub edit: &'static str,
}

impl MenuLabels {
    pub fn for_language(lang: Language) -> Self {
        let tr = lang.tr();
        Self {
            app_name: "Nuframe",
            about: format!("{} Nuframe", tr.btn_about),
            settings: format!("{}...", tr.btn_settings),
            file: lang.menu_file(),
            open: format!("{}...", tr.btn_add_comics),
            edit: lang.menu_edit(),
        }
    }
}

#[cfg(target_os = "macos")]
pub struct NativeMenu {
    _menu: muda::Menu,
    about_item: muda::MenuItem,
    settings_item: muda::MenuItem,
    file_menu: muda::Submenu,
    open_item: muda::MenuItem,
    edit_menu: muda::Submenu,
}

#[cfg(target_os = "macos")]
impl NativeMenu {
    pub fn update_language(&self, lang: Language) {
        let labels = MenuLabels::for_language(lang);
        self.about_item.set_text(&labels.about);
        self.settings_item.set_text(&labels.settings);
        self.file_menu.set_text(labels.file);
        self.open_item.set_text(&labels.open);
        self.edit_menu.set_text(labels.edit);
    }
}

#[cfg(target_os = "macos")]
impl Drop for NativeMenu {
    fn drop(&mut self) {
        muda::MenuEvent::set_event_handler(None);
    }
}

#[cfg(target_os = "macos")]
pub fn install_native_menu_localized(
    lang: Language,
    on_action: impl Fn(MenuAction) + Send + Sync + 'static,
) -> Option<NativeMenu> {
    use muda::{
        accelerator::{Accelerator, Code, Modifiers},
        Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
    };
    let labels = MenuLabels::for_language(lang);
    let menu = Menu::new();
    let app_menu = Submenu::new(labels.app_name, true);
    let about_item = MenuItem::with_id("about", &labels.about, true, None);
    let settings_item = MenuItem::with_id(
        "settings",
        &labels.settings,
        true,
        Some(Accelerator::new(Modifiers::META, Code::Comma)),
    );
    app_menu.append(&about_item).ok()?;
    app_menu.append(&PredefinedMenuItem::separator()).ok()?;
    app_menu.append(&settings_item).ok()?;
    app_menu.append(&PredefinedMenuItem::separator()).ok()?;
    app_menu.append(&PredefinedMenuItem::quit(None)).ok()?;
    menu.append(&app_menu).ok()?;

    let file_menu = Submenu::new(labels.file, true);
    let open_item = MenuItem::with_id(
        "open",
        &labels.open,
        true,
        Some(Accelerator::new(Modifiers::META, Code::KeyO)),
    );
    file_menu.append(&open_item).ok()?;
    menu.append(&file_menu).ok()?;

    let edit_menu = Submenu::new(labels.edit, true);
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
    Some(NativeMenu {
        _menu: menu,
        about_item,
        settings_item,
        file_menu,
        open_item,
        edit_menu,
    })
}

#[cfg(target_os = "macos")]
pub fn install_native_menu(
    on_action: impl Fn(MenuAction) + Send + Sync + 'static,
) -> Option<NativeMenu> {
    install_native_menu_localized(Language::En, on_action)
}

#[cfg(not(target_os = "macos"))]
pub struct NativeMenu;

#[cfg(not(target_os = "macos"))]
impl NativeMenu {
    pub fn update_language(&self, _lang: Language) {}
}

#[cfg(not(target_os = "macos"))]
pub fn install_native_menu_localized(
    _lang: Language,
    _on_action: impl Fn(MenuAction) + Send + Sync + 'static,
) -> Option<NativeMenu> {
    None
}

#[cfg(not(target_os = "macos"))]
pub fn install_native_menu(
    _on_action: impl Fn(MenuAction) + Send + Sync + 'static,
) -> Option<NativeMenu> {
    None
}
