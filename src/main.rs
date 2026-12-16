mod i18n;
mod import;
mod paths;
mod qr;
mod settings;
mod store;
mod totp;
mod window;

use gtk::prelude::*;

use crate::window::APP_ID;

const ICON_RESOURCE_PATH: &str = "/io/github/nebugodanesser/OneTimePasswords/icons";
const CSS_RESOURCE_PATH: &str = "/io/github/nebugodanesser/OneTimePasswords/css/style.css";

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();

    if let Err(error) = adw::init() {
        eprintln!("one-time-passwords: cannot initialise libadwaita: {error}");
        return glib::ExitCode::FAILURE;
    }
    if let Err(error) = gio::resources_register_include!("one_time_passwords.gresource") {
        eprintln!("one-time-passwords: cannot register resources: {error}");
        return glib::ExitCode::FAILURE;
    }

    glib::set_application_name("OneTimePasswords");
    glib::set_prgname(Some("one-time-passwords"));
    gtk::Window::set_default_icon_name(APP_ID);

    let app = adw::Application::builder().application_id(APP_ID).build();

    app.connect_startup(|_| {
        let Some(display) = gtk::gdk::Display::default() else {
            eprintln!("one-time-passwords: no display available");
            return;
        };

        let icon_theme = gtk::IconTheme::for_display(&display);
        icon_theme.add_resource_path(ICON_RESOURCE_PATH);

        let provider = gtk::CssProvider::new();
        provider.load_from_resource(CSS_RESOURCE_PATH);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });

    app.connect_activate(|app| {
        window::show_main_window(app);
    });

    app.run_with_args(&args)
}
