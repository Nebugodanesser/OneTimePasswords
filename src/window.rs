use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::time::Duration;

use adw::prelude::*;

use crate::i18n::I18n;
use crate::import::{self, ImportError, ImportedAccounts};
use crate::paths;
use crate::qr;
use crate::settings::{Appearance, Language, Settings};
use crate::store::{self, Account};
use crate::totp;

pub const APP_ID: &str = "io.github.nebugodanesser.OneTimePasswords";

thread_local! {
    static MAIN_WINDOW: RefCell<Option<Rc<MainWindow>>> = const { RefCell::new(None) };
}

struct AccountRow {
    code_label: gtk::Label,
    countdown_label: gtk::Label,
    ring: gtk::DrawingArea,
    fraction: Rc<Cell<f64>>,
    last_counter: Cell<u64>,
    last_remaining: Cell<u64>,
}

pub struct MainWindow {
    window: adw::ApplicationWindow,
    toast_overlay: adw::ToastOverlay,
    header_title: adw::WindowTitle,
    add_button: gtk::Button,
    menu_button: gtk::MenuButton,

    empty_box: gtk::Box,
    empty_title: gtk::Label,
    empty_hint: gtk::Label,
    empty_button: gtk::Button,
    accounts_box: gtk::Box,

    settings_window: adw::Window,
    settings_group: adw::PreferencesGroup,
    appearance_row: adw::ComboRow,
    language_row: adw::ComboRow,
    data_group: adw::PreferencesGroup,
    data_row: adw::ActionRow,
    data_button: gtk::Button,

    add_window: adw::Window,
    add_group: adw::PreferencesGroup,
    add_name_row: adw::ActionRow,
    add_name_entry: gtk::Entry,
    add_secret_row: adw::ActionRow,
    add_secret_entry: gtk::Entry,
    add_hint: gtk::Label,
    add_error: gtk::Label,
    add_cancel: gtk::Button,
    add_confirm: gtk::Button,

    import_window: adw::Window,
    import_hint: gtk::Label,
    import_choose: gtk::Button,
    import_choose_content: adw::ButtonContent,
    import_paste: gtk::Button,
    import_paste_content: adw::ButtonContent,

    settings: RefCell<Settings>,
    i18n: RefCell<I18n>,
    accounts: RefCell<Vec<Account>>,
    rows: RefCell<Vec<AccountRow>>,
    updating: Cell<bool>,
    self_weak: RefCell<Weak<MainWindow>>,
}

impl MainWindow {
    fn new(app: &adw::Application) -> Rc<Self> {
        let settings = Settings::load();
        let i18n = I18n::load(settings.language);
        let (accounts, accounts_error) = match store::load() {
            Ok(accounts) => (accounts, None),
            Err(error) => (Vec::new(), Some(error.to_string())),
        };

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title(i18n.t("window_title"))
            .default_width(440)
            .default_height(560)
            .icon_name(APP_ID)
            .build();

        let header = adw::HeaderBar::new();
        let header_title = adw::WindowTitle::new(&i18n.t("app_name"), &i18n.t("app_subtitle"));
        header.set_title_widget(Some(&header_title));

        let add_button = gtk::Button::builder()
            .icon_name("list-add-symbolic")
            .build();
        add_button.add_css_class("suggested-action");
        add_button.add_css_class("header-add-button");
        add_button.set_valign(gtk::Align::Center);
        add_button.set_tooltip_text(Some(&i18n.t("add_account")));
        header.pack_end(&add_button);

        let menu_button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .build();
        menu_button.set_tooltip_text(Some(&i18n.t("menu")));
        header.pack_end(&menu_button);

        let empty_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        empty_box.set_halign(gtk::Align::Center);
        empty_box.set_margin_top(48);
        empty_box.set_margin_bottom(32);
        empty_box.set_margin_start(20);
        empty_box.set_margin_end(20);
        let empty_icon = gtk::Image::from_icon_name("dialog-password-symbolic");
        empty_icon.set_pixel_size(48);
        empty_icon.add_css_class("dim-label");
        let empty_title = gtk::Label::new(Some(&i18n.t("empty_title")));
        empty_title.add_css_class("empty-title");
        let empty_hint = gtk::Label::new(Some(&i18n.t("empty_hint")));
        empty_hint.add_css_class("empty-hint");
        empty_hint.add_css_class("dim-label");
        empty_hint.set_wrap(true);
        empty_hint.set_justify(gtk::Justification::Center);
        empty_hint.set_max_width_chars(38);
        let empty_button = gtk::Button::with_label(&i18n.t("add_first"));
        empty_button.add_css_class("suggested-action");
        empty_button.add_css_class("pill");
        empty_button.set_halign(gtk::Align::Center);
        empty_box.append(&empty_icon);
        empty_box.append(&empty_title);
        empty_box.append(&empty_hint);
        empty_box.append(&empty_button);

        let accounts_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        accounts_box.set_valign(gtk::Align::Start);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.set_margin_top(14);
        content.set_margin_bottom(14);
        content.set_margin_start(14);
        content.set_margin_end(14);
        content.append(&empty_box);
        content.append(&accounts_box);

        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_vexpand(true);
        scrolled.set_child(Some(&content));

        let toast_overlay = adw::ToastOverlay::new();
        toast_overlay.set_child(Some(&scrolled));
        toast_overlay.set_vexpand(true);

        let toolbar = gtk::Box::new(gtk::Orientation::Vertical, 0);
        toolbar.append(&header);
        toolbar.append(&toast_overlay);
        window.set_content(Some(&toolbar));

        // ----- settings window --------------------------------------------
        let settings_window = adw::Window::builder()
            .application(app)
            .transient_for(&window)
            .title(i18n.t("settings"))
            .default_width(440)
            .default_height(365)
            .modal(true)
            .build();
        settings_window.set_hide_on_close(true);
        let settings_header = adw::HeaderBar::new();
        let settings_toolbar = gtk::Box::new(gtk::Orientation::Vertical, 0);
        settings_toolbar.append(&settings_header);
        let settings_page = adw::PreferencesPage::new();

        let settings_group = adw::PreferencesGroup::new();
        settings_group.set_title(&gtk::glib::markup_escape_text(&i18n.t("group_interface")));
        let appearance_row = adw::ComboRow::new();
        appearance_row.add_prefix(&gtk::Image::from_icon_name(
            "applications-graphics-symbolic",
        ));
        let language_row = adw::ComboRow::new();
        language_row.add_prefix(&gtk::Image::from_icon_name(
            "preferences-desktop-locale-symbolic",
        ));
        settings_group.add(&appearance_row);
        settings_group.add(&language_row);
        settings_page.add(&settings_group);

        let data_group = adw::PreferencesGroup::new();
        data_group.set_title(&gtk::glib::markup_escape_text(&i18n.t("group_data")));
        let data_row = adw::ActionRow::new();
        data_row.set_title(&i18n.t("data_folder"));
        data_row.set_activatable(false);
        let data_button = gtk::Button::builder()
            .icon_name("folder-open-symbolic")
            .build();
        data_button.add_css_class("flat");
        data_button.set_valign(gtk::Align::Center);
        data_button.set_tooltip_text(Some(&i18n.t("open_data_folder")));
        data_row.add_suffix(&data_button);
        data_group.add(&data_row);
        settings_page.add(&data_group);

        settings_toolbar.append(&settings_page);
        settings_window.set_content(Some(&settings_toolbar));

        // ----- add-account window -----------------------------------------
        let add_window = adw::Window::builder()
            .application(app)
            .transient_for(&window)
            .title(i18n.t("add_account_title"))
            .default_width(380)
            .default_height(300)
            .modal(true)
            .build();
        add_window.set_hide_on_close(true);
        let add_header = adw::HeaderBar::new();
        add_header.set_show_start_title_buttons(false);
        add_header.set_show_end_title_buttons(false);
        let add_cancel = gtk::Button::with_label(&i18n.t("cancel"));
        add_header.pack_start(&add_cancel);
        let add_confirm = gtk::Button::with_label(&i18n.t("add"));
        add_confirm.add_css_class("suggested-action");
        add_header.pack_end(&add_confirm);

        let add_toolbar = gtk::Box::new(gtk::Orientation::Vertical, 0);
        add_toolbar.append(&add_header);
        let add_page = adw::PreferencesPage::new();
        let add_group = adw::PreferencesGroup::new();
        add_group.set_title(&gtk::glib::markup_escape_text(&i18n.t("group_account")));

        let add_name_row = adw::ActionRow::new();
        add_name_row.set_title(&i18n.t("name"));
        add_name_row.set_activatable(false);
        let add_name_entry = gtk::Entry::new();
        add_name_entry.set_placeholder_text(Some("GitHub"));
        add_name_entry.set_width_chars(16);
        add_name_entry.set_hexpand(false);
        add_name_entry.set_halign(gtk::Align::End);
        add_name_entry.set_valign(gtk::Align::Center);
        add_name_row.add_suffix(&add_name_entry);

        let add_secret_row = adw::ActionRow::new();
        add_secret_row.set_title(&i18n.t("secret"));
        add_secret_row.set_activatable(false);
        add_secret_row.set_tooltip_text(Some(&i18n.t("secret_hint")));
        let add_secret_entry = gtk::Entry::new();
        add_secret_entry.set_placeholder_text(Some("L6M2Q6LTRO5YVJIR"));
        add_secret_entry.set_width_chars(16);
        add_secret_entry.set_hexpand(false);
        add_secret_entry.set_halign(gtk::Align::End);
        add_secret_entry.set_valign(gtk::Align::Center);
        add_secret_entry.add_css_class("monospace");
        add_secret_row.add_suffix(&add_secret_entry);

        let entry_group = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        entry_group.add_widget(&add_name_entry);
        entry_group.add_widget(&add_secret_entry);

        add_group.add(&add_name_row);
        add_group.add(&add_secret_row);
        add_page.add(&add_group);

        let add_hint = gtk::Label::new(Some(&i18n.t("secret_hint")));
        add_hint.add_css_class("add-hint");
        add_hint.add_css_class("dim-label");
        add_hint.set_wrap(true);
        add_hint.set_xalign(0.0);
        add_hint.set_margin_top(6);
        add_hint.set_margin_start(16);
        add_hint.set_margin_end(16);

        let add_error = gtk::Label::new(None);
        add_error.add_css_class("error");
        add_error.set_wrap(true);
        add_error.set_xalign(0.0);
        add_error.set_margin_top(4);
        add_error.set_margin_start(16);
        add_error.set_margin_end(16);
        add_error.set_visible(false);

        let add_content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        add_content.append(&add_page);
        add_content.append(&add_hint);
        add_content.append(&add_error);
        add_toolbar.append(&add_content);
        add_window.set_content(Some(&add_toolbar));
        add_window.set_default_widget(Some(&add_confirm));

        // ----- import-from-QR window --------------------------------------
        let import_window = adw::Window::builder()
            .application(app)
            .transient_for(&window)
            .title(i18n.t("import_qr_title"))
            .default_width(400)
            .modal(true)
            .build();
        import_window.set_hide_on_close(true);
        let import_header = adw::HeaderBar::new();
        let import_toolbar = gtk::Box::new(gtk::Orientation::Vertical, 0);
        import_toolbar.append(&import_header);

        let import_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
        import_box.set_margin_top(18);
        import_box.set_margin_bottom(18);
        import_box.set_margin_start(18);
        import_box.set_margin_end(18);
        let import_hint = gtk::Label::new(Some(&i18n.t("qr_hint")));
        import_hint.add_css_class("dim-label");
        import_hint.set_wrap(true);
        import_hint.set_xalign(0.0);
        import_hint.set_max_width_chars(44);

        let import_choose_content = adw::ButtonContent::new();
        import_choose_content.set_icon_name("image-x-generic-symbolic");
        import_choose_content.set_label(&i18n.t("qr_choose_image"));
        let import_choose = gtk::Button::builder().child(&import_choose_content).build();
        import_choose.add_css_class("suggested-action");
        import_choose.add_css_class("pill");

        let import_paste_content = adw::ButtonContent::new();
        import_paste_content.set_icon_name("edit-paste-symbolic");
        import_paste_content.set_label(&i18n.t("qr_paste_clipboard"));
        let import_paste = gtk::Button::builder().child(&import_paste_content).build();
        import_paste.add_css_class("pill");

        import_box.append(&import_hint);
        import_box.append(&import_choose);
        import_box.append(&import_paste);
        import_toolbar.append(&import_box);
        import_window.set_content(Some(&import_toolbar));
        import_window.set_default_widget(Some(&import_choose));

        let this = Rc::new(Self {
            window,
            toast_overlay,
            header_title,
            add_button,
            menu_button,
            empty_box,
            empty_title,
            empty_hint,
            empty_button,
            accounts_box,
            settings_window,
            settings_group,
            appearance_row,
            language_row,
            data_group,
            data_row,
            data_button,
            add_window,
            add_group,
            add_name_row,
            add_name_entry,
            add_secret_row,
            add_secret_entry,
            add_hint,
            add_error,
            add_cancel,
            add_confirm,
            import_window,
            import_hint,
            import_choose,
            import_choose_content,
            import_paste,
            import_paste_content,
            settings: RefCell::new(settings),
            i18n: RefCell::new(i18n),
            accounts: RefCell::new(accounts),
            rows: RefCell::new(Vec::new()),
            updating: Cell::new(false),
            self_weak: RefCell::new(Weak::new()),
        });
        *this.self_weak.borrow_mut() = Rc::downgrade(&this);

        this.register_actions(app);
        this.wire_actions();
        this.wire_settings();
        this.wire_window();
        this.apply_appearance();
        this.retranslate();
        this.rebuild_accounts();
        this.start_tick();

        if let Some(error) = accounts_error {
            let weak = this.weak();
            gtk::glib::idle_add_local_once(move || {
                if let Some(this) = weak.upgrade() {
                    let text = this
                        .i18n
                        .borrow()
                        .tf("storage_load_error", &[("error", error)]);
                    this.toast(&text, 10);
                }
            });
        }

        this
    }

    fn weak(&self) -> Weak<MainWindow> {
        self.self_weak.borrow().clone()
    }

    fn present(&self) {
        self.window.present();
    }

    fn register_actions(&self, app: &adw::Application) {
        let add_action = gio::SimpleAction::new("add", None);
        let weak = self.weak();
        add_action.connect_activate(move |_, _| {
            if let Some(this) = weak.upgrade() {
                this.open_add_dialog();
            }
        });
        self.window.add_action(&add_action);
        app.set_accels_for_action("win.add", &["<Control>n"]);

        let settings_action = gio::SimpleAction::new("settings", None);
        let weak = self.weak();
        settings_action.connect_activate(move |_, _| {
            if let Some(this) = weak.upgrade() {
                this.settings_window.present();
            }
        });
        self.window.add_action(&settings_action);
        app.set_accels_for_action("win.settings", &["<Control>comma"]);

        let open_folder_action = gio::SimpleAction::new("open-folder", None);
        let weak = self.weak();
        open_folder_action.connect_activate(move |_, _| {
            if let Some(this) = weak.upgrade() {
                this.open_data_folder();
            }
        });
        self.window.add_action(&open_folder_action);

        let import_action = gio::SimpleAction::new("import", None);
        let weak = self.weak();
        import_action.connect_activate(move |_, _| {
            if let Some(this) = weak.upgrade() {
                this.open_import_dialog();
            }
        });
        self.window.add_action(&import_action);
        app.set_accels_for_action("win.import", &["<Control>i"]);

        let about_action = gio::SimpleAction::new("about", None);
        let weak = self.weak();
        about_action.connect_activate(move |_, _| {
            if let Some(this) = weak.upgrade() {
                this.show_about();
            }
        });
        self.window.add_action(&about_action);

        let quit_action = gio::SimpleAction::new("quit", None);
        let weak = self.weak();
        quit_action.connect_activate(move |_, _| {
            if let Some(this) = weak.upgrade() {
                this.window.close();
            }
        });
        self.window.add_action(&quit_action);
        app.set_accels_for_action("win.quit", &["<Control>q"]);
    }

    fn wire_actions(&self) {
        let weak = self.weak();

        let this = weak.clone();
        self.add_button.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                this.open_add_dialog();
            }
        });

        let this = weak.clone();
        self.empty_button.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                this.open_add_dialog();
            }
        });

        let this = weak.clone();
        self.add_cancel.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                this.add_window.set_visible(false);
            }
        });

        let this = weak.clone();
        self.add_confirm.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                this.submit_add();
            }
        });

        let this = weak.clone();
        self.add_name_entry.connect_activate(move |_| {
            if let Some(this) = this.upgrade() {
                this.add_secret_entry.grab_focus();
            }
        });

        let this = weak.clone();
        self.add_secret_entry.connect_activate(move |_| {
            if let Some(this) = this.upgrade() {
                this.submit_add();
            }
        });

        let this = weak.clone();
        self.add_name_entry.connect_changed(move |_| {
            if let Some(this) = this.upgrade() {
                this.update_add_sensitivity();
            }
        });

        let this = weak.clone();
        self.add_secret_entry.connect_changed(move |_| {
            if let Some(this) = this.upgrade() {
                this.update_add_sensitivity();
            }
        });

        let this = weak.clone();
        self.data_button.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                this.open_data_folder();
            }
        });

        let this = weak.clone();
        self.import_choose.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                this.choose_qr_image();
            }
        });

        let this = weak.clone();
        self.import_paste.connect_clicked(move |_| {
            if let Some(this) = this.upgrade() {
                this.paste_qr_clipboard();
            }
        });
    }

    fn wire_settings(&self) {
        let weak = self.weak();

        let this = weak.clone();
        self.appearance_row.connect_selected_notify(move |row| {
            if let Some(this) = this.upgrade() {
                if this.updating.get() {
                    return;
                }
                this.settings.borrow_mut().appearance = match row.selected() {
                    1 => Appearance::Light,
                    2 => Appearance::Dark,
                    _ => Appearance::System,
                };
                this.apply_appearance();
                this.save_settings();
            }
        });

        let this = weak.clone();
        self.language_row.connect_selected_notify(move |row| {
            let Some(this) = this.upgrade() else {
                return;
            };
            if this.updating.get() {
                return;
            }
            let language = I18n::language_from_index(row.selected());
            // Retranslating rebuilds this combo row's model. Wait until the
            // signal has been handled to avoid re-entering the list view.
            gtk::glib::idle_add_local_once(move || this.change_language(language));
        });
    }

    fn wire_window(&self) {
        let weak = self.weak();
        self.window.connect_close_request(move |window| {
            let Some(this) = weak.upgrade() else {
                return gtk::glib::Propagation::Proceed;
            };
            forget_main_window(&this);
            if let Some(app) = window.application() {
                gtk::glib::idle_add_local_once(move || app.quit());
            }
            gtk::glib::Propagation::Proceed
        });
    }

    fn start_tick(&self) {
        let weak = self.weak();
        gtk::glib::timeout_add_local(Duration::from_millis(250), move || {
            let Some(this) = weak.upgrade() else {
                return gtk::glib::ControlFlow::Break;
            };
            this.update_codes();
            gtk::glib::ControlFlow::Continue
        });
    }

    // ------------------------------------------------------------------
    // Appearance, language and settings
    // ------------------------------------------------------------------

    fn apply_appearance(&self) {
        let scheme = match self.settings.borrow().appearance {
            Appearance::System => adw::ColorScheme::Default,
            Appearance::Light => adw::ColorScheme::ForceLight,
            Appearance::Dark => adw::ColorScheme::ForceDark,
        };
        adw::StyleManager::default().set_color_scheme(scheme);
    }

    fn save_settings(&self) {
        if let Err(error) = self.settings.borrow().save() {
            let text = self
                .i18n
                .borrow()
                .tf("settings_error", &[("error", error.to_string())]);
            self.toast(&text, 6);
        }
    }

    fn rebuild_menu(&self) {
        let i18n = self.i18n.borrow();
        let main = gio::Menu::new();
        main.append(Some(&i18n.t("add_account")), Some("win.add"));
        main.append(Some(&i18n.t("import_qr")), Some("win.import"));
        main.append(Some(&i18n.t("settings")), Some("win.settings"));
        main.append(Some(&i18n.t("open_data_folder")), Some("win.open-folder"));

        let about = gio::Menu::new();
        about.append(Some(&i18n.t("about")), Some("win.about"));

        let quit = gio::Menu::new();
        quit.append(Some(&i18n.t("quit")), Some("win.quit"));

        let menu = gio::Menu::new();
        menu.append_section(None, &main);
        menu.append_section(None, &about);
        menu.append_section(None, &quit);
        self.menu_button.set_menu_model(Some(&menu));
    }

    fn change_language(&self, language: Language) {
        self.settings.borrow_mut().language = language;
        self.save_settings();
        *self.i18n.borrow_mut() = I18n::load(language);
        self.retranslate();
        self.rebuild_accounts();
    }

    fn retranslate(&self) {
        self.updating.set(true);
        let i18n = self.i18n.borrow();

        self.window.set_title(Some(&i18n.t("window_title")));
        self.header_title.set_title(&i18n.t("app_name"));
        self.header_title.set_subtitle(&i18n.t("app_subtitle"));
        self.add_button
            .set_tooltip_text(Some(&i18n.t("add_account")));
        self.menu_button.set_tooltip_text(Some(&i18n.t("menu")));
        self.rebuild_menu();

        self.empty_title.set_text(&i18n.t("empty_title"));
        self.empty_hint.set_text(&i18n.t("empty_hint"));
        self.empty_button.set_label(&i18n.t("add_first"));

        self.settings_window.set_title(Some(&i18n.t("settings")));
        self.settings_group
            .set_title(&gtk::glib::markup_escape_text(&i18n.t("group_interface")));
        self.appearance_row.set_title(&i18n.t("appearance"));
        self.language_row.set_title(&i18n.t("language"));
        self.data_group
            .set_title(&gtk::glib::markup_escape_text(&i18n.t("group_data")));
        self.data_row.set_title(&i18n.t("data_folder"));
        self.data_button
            .set_tooltip_text(Some(&i18n.t("open_data_folder")));
        self.update_data_subtitle();

        self.add_window
            .set_title(Some(&i18n.t("add_account_title")));
        self.add_group
            .set_title(&gtk::glib::markup_escape_text(&i18n.t("group_account")));
        self.add_name_row.set_title(&i18n.t("name"));
        self.add_secret_row.set_title(&i18n.t("secret"));
        self.add_secret_row
            .set_tooltip_text(Some(&i18n.t("secret_hint")));
        self.add_hint.set_text(&i18n.t("secret_hint"));
        self.add_cancel.set_label(&i18n.t("cancel"));
        self.add_confirm.set_label(&i18n.t("add"));
        self.add_error.set_visible(false);

        self.import_window
            .set_title(Some(&i18n.t("import_qr_title")));
        self.import_hint.set_text(&i18n.t("qr_hint"));
        self.import_choose_content
            .set_label(&i18n.t("qr_choose_image"));
        self.import_paste_content
            .set_label(&i18n.t("qr_paste_clipboard"));

        let appearance_labels = [
            i18n.t("appearance_system"),
            i18n.t("appearance_light"),
            i18n.t("appearance_dark"),
        ];
        let language_labels = [
            i18n.t("language_system"),
            i18n.t("language_english"),
            i18n.t("language_russian"),
            i18n.t("language_chinese"),
            i18n.t("language_spanish"),
            i18n.t("language_french"),
            i18n.t("language_german"),
        ];

        apply_combo(
            &self.appearance_row,
            &appearance_labels
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            match self.settings.borrow().appearance {
                Appearance::System => 0,
                Appearance::Light => 1,
                Appearance::Dark => 2,
            },
        );
        apply_combo(
            &self.language_row,
            &language_labels
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            I18n::language_index(self.settings.borrow().language),
        );

        drop(i18n);
        self.updating.set(false);
    }

    fn update_data_subtitle(&self) {
        let path = paths::display_path(&paths::data_dir());
        let text = self.i18n.borrow().tf("data_folder_hint", &[("path", path)]);
        self.data_row.set_subtitle(&text);
    }

    // ------------------------------------------------------------------
    // Account list
    // ------------------------------------------------------------------

    fn rebuild_accounts(&self) {
        self.rows.borrow_mut().clear();
        while let Some(child) = self.accounts_box.first_child() {
            self.accounts_box.remove(&child);
        }

        let accounts = self.accounts.borrow();
        let empty = accounts.is_empty();
        self.empty_box.set_visible(empty);
        self.accounts_box.set_visible(!empty);

        if !empty {
            for (index, account) in accounts.iter().enumerate() {
                let (card, row) = self.build_account_card(index, account);
                self.accounts_box.append(&card);
                self.rows.borrow_mut().push(row);
            }
        }
        drop(accounts);
        self.update_codes();
    }

    fn build_account_card(&self, index: usize, account: &Account) -> (gtk::Box, AccountRow) {
        let i18n = self.i18n.borrow();

        let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
        card.add_css_class("account-card");
        let inner = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        inner.set_margin_top(9);
        inner.set_margin_bottom(9);
        inner.set_margin_start(12);
        inner.set_margin_end(8);
        card.append(&inner);

        let text_box = gtk::Box::new(gtk::Orientation::Vertical, 1);
        text_box.set_hexpand(true);
        text_box.set_valign(gtk::Align::Center);
        let name_label = gtk::Label::new(Some(&account.name));
        name_label.set_xalign(0.0);
        name_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        name_label.add_css_class("account-name");
        let code_label = gtk::Label::new(Some("------"));
        code_label.set_xalign(0.0);
        code_label.add_css_class("account-code");
        text_box.append(&name_label);
        text_box.append(&code_label);

        let (ring_overlay, ring, countdown_label, fraction) = build_countdown_ring();

        let copy_button = gtk::Button::builder()
            .icon_name("edit-copy-symbolic")
            .build();
        copy_button.add_css_class("flat");
        copy_button.add_css_class("circular");
        copy_button.set_valign(gtk::Align::Center);
        copy_button.set_tooltip_text(Some(&i18n.t("copy_code")));
        let weak = self.weak();
        let secret = account.secret.clone();
        copy_button.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.copy_code(&secret);
            }
        });

        let menu_button = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .build();
        menu_button.add_css_class("flat");
        menu_button.add_css_class("circular");
        menu_button.set_valign(gtk::Align::Center);

        let popover = gtk::Popover::new();
        let menu_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        menu_box.set_margin_top(6);
        menu_box.set_margin_bottom(6);
        menu_box.set_margin_start(6);
        menu_box.set_margin_end(6);
        let delete_button = gtk::Button::with_label(&i18n.t("delete"));
        delete_button.add_css_class("flat");
        delete_button.add_css_class("delete-button");
        delete_button.set_halign(gtk::Align::Fill);
        menu_box.append(&delete_button);
        popover.set_child(Some(&menu_box));
        menu_button.set_popover(Some(&popover));

        let weak = self.weak();
        let popover_for_click = popover.clone();
        delete_button.connect_clicked(move |_| {
            popover_for_click.popdown();
            if let Some(this) = weak.upgrade() {
                this.confirm_delete(index);
            }
        });

        inner.append(&text_box);
        inner.append(&ring_overlay);
        inner.append(&copy_button);
        inner.append(&menu_button);

        (
            card,
            AccountRow {
                code_label,
                countdown_label,
                ring,
                fraction,
                last_counter: Cell::new(u64::MAX),
                last_remaining: Cell::new(u64::MAX),
            },
        )
    }

    fn update_codes(&self) {
        let now = totp::unix_now();
        let remaining = totp::seconds_remaining(now);
        let counter = totp::counter_at(now);
        let accounts = self.accounts.borrow();
        let mut rows = self.rows.borrow_mut();

        for (index, row) in rows.iter_mut().enumerate() {
            let Some(account) = accounts.get(index) else {
                continue;
            };

            if row.last_counter.get() != counter {
                row.last_counter.set(counter);
                let code = totp::code_at(&account.secret, now)
                    .map(|code| totp::format_code(&code))
                    .unwrap_or_else(|_| "------".to_string());
                row.code_label.set_text(&code);
            }

            if row.last_remaining.get() != remaining {
                row.last_remaining.set(remaining);
                row.countdown_label.set_text(&remaining.to_string());
                row.fraction.set(remaining as f64 / totp::PERIOD as f64);
                row.ring.queue_draw();
                if remaining <= 5 {
                    row.code_label.add_css_class("expiring");
                } else {
                    row.code_label.remove_css_class("expiring");
                }
            }
        }
    }

    fn copy_code(&self, secret: &str) {
        match totp::code_now(secret) {
            Ok(code) => {
                self.window.clipboard().set_text(&code);
                let text = self.i18n.borrow().t("code_copied");
                self.toast(&text, 3);
            }
            Err(_) => {
                let text = self.i18n.borrow().t("secret_invalid");
                self.toast(&text, 4);
            }
        }
    }

    // ------------------------------------------------------------------
    // Adding, deleting and importing accounts
    // ------------------------------------------------------------------

    fn open_add_dialog(&self) {
        self.add_name_entry.set_text("");
        self.add_secret_entry.set_text("");
        self.add_error.set_visible(false);
        self.add_confirm.set_sensitive(false);
        self.add_window.present();
        self.add_name_entry.grab_focus();
    }

    fn update_add_sensitivity(&self) {
        let name = self.add_name_entry.text();
        let secret = self.add_secret_entry.text();
        self.add_confirm
            .set_sensitive(!name.trim().is_empty() && !secret.trim().is_empty());
    }

    fn show_add_error(&self, key: &str) {
        let text = self.i18n.borrow().t(key);
        self.add_error.set_text(&text);
        self.add_error.set_visible(true);
    }

    fn submit_add(&self) {
        let name = self.add_name_entry.text().trim().to_string();
        let secret = totp::normalize_secret(&self.add_secret_entry.text());

        if name.is_empty() {
            self.show_add_error("add_error_name");
            return;
        }
        if totp::validate_secret(&secret).is_err() {
            self.show_add_error("add_error_secret");
            return;
        }

        let account = Account { name, secret };
        if self
            .accounts
            .borrow()
            .iter()
            .any(|existing| existing.name == account.name && existing.secret == account.secret)
        {
            let text = self.i18n.borrow().t("account_exists");
            self.toast(&text, 4);
            return;
        }

        let mut accounts = self.accounts.borrow().clone();
        accounts.push(account);
        match store::save(&accounts) {
            Ok(()) => {
                *self.accounts.borrow_mut() = accounts;
                self.rebuild_accounts();
                self.add_window.set_visible(false);
                let text = self.i18n.borrow().t("account_added");
                self.toast(&text, 3);
            }
            Err(error) => {
                let text = self
                    .i18n
                    .borrow()
                    .tf("storage_error", &[("error", error.to_string())]);
                self.toast(&text, 6);
            }
        }
    }

    fn confirm_delete(&self, index: usize) {
        let i18n = self.i18n.borrow();
        let Some(account) = self.accounts.borrow().get(index).cloned() else {
            return;
        };
        let title = i18n.tf("delete_account_title", &[("name", account.name)]);
        let dialog = gtk::MessageDialog::builder()
            .transient_for(&self.window)
            .modal(true)
            .message_type(gtk::MessageType::Question)
            .buttons(gtk::ButtonsType::None)
            .text(&title)
            .secondary_text(i18n.t("delete_account_body"))
            .build();
        dialog.add_button(&i18n.t("cancel"), gtk::ResponseType::Cancel);
        let delete_button = dialog.add_button(&i18n.t("delete"), gtk::ResponseType::Accept);
        delete_button.add_css_class("destructive-action");
        drop(i18n);

        let weak = self.weak();
        dialog.connect_response(move |dialog, response| {
            dialog.close();
            if response == gtk::ResponseType::Accept {
                if let Some(this) = weak.upgrade() {
                    this.delete_account(index);
                }
            }
        });
        dialog.present();
    }

    fn delete_account(&self, index: usize) {
        let mut accounts = self.accounts.borrow().clone();
        if index >= accounts.len() {
            return;
        }
        accounts.remove(index);
        match store::save(&accounts) {
            Ok(()) => {
                *self.accounts.borrow_mut() = accounts;
                self.rebuild_accounts();
                let text = self.i18n.borrow().t("account_deleted");
                self.toast(&text, 3);
            }
            Err(error) => {
                let text = self
                    .i18n
                    .borrow()
                    .tf("storage_error", &[("error", error.to_string())]);
                self.toast(&text, 6);
            }
        }
    }

    fn open_data_folder(&self) {
        let dir = paths::data_dir();
        if let Err(error) = std::fs::create_dir_all(&dir) {
            let text = self
                .i18n
                .borrow()
                .tf("storage_error", &[("error", error.to_string())]);
            self.toast(&text, 6);
            return;
        }
        let uri = gio::File::for_path(&dir).uri();
        if gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>).is_err() {
            let text = self.i18n.borrow().t("open_folder_failed");
            self.toast(&text, 5);
        }
    }

    fn open_import_dialog(&self) {
        self.import_window.present();
    }

    fn choose_qr_image(&self) {
        let i18n = self.i18n.borrow();
        let title = i18n.t("import_qr_title");
        let cancel = i18n.t("cancel");
        let open = i18n.t("open");
        let dialog = gtk::FileChooserDialog::new(
            Some(&title),
            Some(&self.import_window),
            gtk::FileChooserAction::Open,
            &[
                (&cancel, gtk::ResponseType::Cancel),
                (&open, gtk::ResponseType::Accept),
            ],
        );
        dialog.set_modal(true);
        add_image_filter(&dialog, &i18n.t("qr_image_files"), &i18n.t("all_files"));
        let _ = dialog.set_current_folder(Some(&gio::File::for_path(paths::home_dir())));
        drop(i18n);

        let weak = self.weak();
        dialog.connect_response(move |dialog, response| {
            let path = if response == gtk::ResponseType::Accept {
                dialog.file().and_then(|file| file.path())
            } else {
                None
            };
            dialog.close();
            let (Some(path), Some(this)) = (path, weak.upgrade()) else {
                return;
            };
            this.import_qr_file(path);
        });
        dialog.present();
    }

    fn import_qr_file(&self, path: PathBuf) {
        match qr::decode_file(&path) {
            Ok(contents) => self.handle_qr_contents(&contents),
            Err(error) => self.qr_image_error(&error),
        }
    }

    fn paste_qr_clipboard(&self) {
        let clipboard = self.window.clipboard();
        let weak = self.weak();
        let fallback_clipboard = clipboard.clone();
        clipboard.read_texture_async(None::<&gio::Cancellable>, move |result| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            match result {
                Ok(Some(texture)) => {
                    let png = texture.save_to_png_bytes();
                    let bytes: &[u8] = png.as_ref();
                    match qr::decode_bytes(bytes) {
                        Ok(contents) => this.handle_qr_contents(&contents),
                        Err(error) => this.qr_image_error(&error),
                    }
                }
                _ => read_clipboard_text(&fallback_clipboard, this.weak()),
            }
        });
    }

    fn qr_image_error(&self, error: &str) {
        let text = self
            .i18n
            .borrow()
            .tf("qr_image_error", &[("error", error.to_string())]);
        self.toast(&text, 8);
    }

    fn handle_qr_contents(&self, contents: &[String]) {
        if contents.is_empty() {
            let text = self.i18n.borrow().t("qr_no_code");
            self.toast(&text, 5);
            return;
        }

        let mut last_error = ImportError::Unsupported;
        for content in contents {
            match import::parse_content(content) {
                Ok(imported) => {
                    self.apply_imported(imported);
                    return;
                }
                Err(error) => last_error = error,
            }
        }

        let key = match last_error {
            ImportError::NoAccounts => "qr_no_accounts",
            ImportError::Unsupported => "qr_unsupported",
        };
        let text = self.i18n.borrow().t(key);
        self.toast(&text, 6);
    }

    fn apply_imported(&self, imported: ImportedAccounts) {
        let mut accounts = self.accounts.borrow().clone();
        let mut added = 0usize;
        for account in imported.accounts {
            if !accounts
                .iter()
                .any(|existing| existing.name == account.name && existing.secret == account.secret)
            {
                accounts.push(account);
                added += 1;
            }
        }

        if added == 0 {
            let text = self.i18n.borrow().t("import_none");
            self.toast(&text, 4);
            return;
        }

        match store::save(&accounts) {
            Ok(()) => {
                *self.accounts.borrow_mut() = accounts;
                self.rebuild_accounts();
                self.import_window.set_visible(false);
                let text = if imported.skipped > 0 {
                    self.i18n.borrow().tf(
                        "imported_skipped",
                        &[
                            ("count", added.to_string()),
                            ("skipped", imported.skipped.to_string()),
                        ],
                    )
                } else {
                    self.i18n
                        .borrow()
                        .tf("imported", &[("count", added.to_string())])
                };
                self.toast(&text, 4);
            }
            Err(error) => {
                let text = self
                    .i18n
                    .borrow()
                    .tf("storage_error", &[("error", error.to_string())]);
                self.toast(&text, 6);
            }
        }
    }

    // ------------------------------------------------------------------
    // About and toasts
    // ------------------------------------------------------------------

    fn show_about(&self) {
        let i18n = self.i18n.borrow();
        let about = gtk::AboutDialog::builder()
            .program_name(i18n.t("app_name"))
            .logo_icon_name(APP_ID)
            .version(env!("CARGO_PKG_VERSION"))
            .comments(i18n.t("about_comments"))
            .license_type(gtk::License::MitX11)
            .modal(true)
            .transient_for(&self.window)
            .build();
        about.present();
    }

    fn toast(&self, text: &str, seconds: u32) {
        let toast = adw::Toast::new(text);
        toast.set_timeout(seconds);
        self.toast_overlay.add_toast(toast);
    }
}

// ----------------------------------------------------------------------
// Helpers
// ----------------------------------------------------------------------

fn build_countdown_ring() -> (gtk::Overlay, gtk::DrawingArea, gtk::Label, Rc<Cell<f64>>) {
    let ring = gtk::DrawingArea::new();
    ring.set_content_width(34);
    ring.set_content_height(34);
    ring.set_size_request(34, 34);

    let fraction = Rc::new(Cell::new(1.0f64));
    let fraction_for_draw = fraction.clone();
    ring.set_draw_func(move |_, context, width, height| {
        let width = width as f64;
        let height = height as f64;
        let center_x = width / 2.0;
        let center_y = height / 2.0;
        let radius = width.min(height) / 2.0 - 2.0;
        if radius <= 0.0 {
            return;
        }

        context.set_line_width(2.5);
        context.set_line_cap(cairo::LineCap::Round);

        context.set_source_rgba(0.5, 0.5, 0.5, 0.28);
        context.arc(center_x, center_y, radius, 0.0, std::f64::consts::TAU);
        let _ = context.stroke();

        let value = fraction_for_draw.get().clamp(0.0, 1.0);
        if value > 0.0 {
            if value * totp::PERIOD as f64 <= 5.0 {
                context.set_source_rgba(0.88, 0.11, 0.14, 1.0);
            } else {
                context.set_source_rgba(0.21, 0.52, 0.89, 1.0);
            }
            context.arc(
                center_x,
                center_y,
                radius,
                -std::f64::consts::FRAC_PI_2,
                -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * value,
            );
            let _ = context.stroke();
        }
    });

    let countdown_label = gtk::Label::new(Some("30"));
    countdown_label.add_css_class("countdown-label");
    countdown_label.set_halign(gtk::Align::Center);
    countdown_label.set_valign(gtk::Align::Center);

    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&ring));
    overlay.add_overlay(&countdown_label);
    overlay.set_valign(gtk::Align::Center);
    overlay.set_size_request(34, 34);

    (overlay, ring, countdown_label, fraction)
}

fn read_clipboard_text(clipboard: &gtk::gdk::Clipboard, weak: Weak<MainWindow>) {
    clipboard.read_text_async(None::<&gio::Cancellable>, move |result| {
        let Some(this) = weak.upgrade() else {
            return;
        };
        let content = match result {
            Ok(Some(text)) => text.to_string(),
            _ => String::new(),
        };
        if content.trim().is_empty() {
            let text = this.i18n.borrow().t("qr_clipboard_empty");
            this.toast(&text, 5);
            return;
        }
        this.handle_qr_contents(&[content]);
    });
}

fn add_image_filter(dialog: &gtk::FileChooserDialog, image_label: &str, all_label: &str) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(image_label));
    for pattern in ["*.png", "*.jpg", "*.jpeg", "*.webp", "*.bmp", "*.gif"] {
        filter.add_pattern(pattern);
        filter.add_pattern(&pattern.to_ascii_uppercase());
    }
    for mime in [
        "image/png",
        "image/jpeg",
        "image/webp",
        "image/bmp",
        "image/gif",
    ] {
        filter.add_mime_type(mime);
    }
    dialog.add_filter(&filter);

    let all = gtk::FileFilter::new();
    all.set_name(Some(all_label));
    all.add_pattern("*");
    dialog.add_filter(&all);
}

fn apply_combo(row: &adw::ComboRow, labels: &[&str], selected: u32) {
    let model = gtk::StringList::new(labels);
    row.set_model(Some(&model));
    row.set_selected(selected);
}

fn forget_main_window(window: &Rc<MainWindow>) {
    MAIN_WINDOW.with(|slot| {
        let is_current = slot
            .borrow()
            .as_ref()
            .is_some_and(|current| Rc::ptr_eq(current, window));
        if is_current {
            *slot.borrow_mut() = None;
        }
    });
}

pub fn show_main_window(app: &adw::Application) {
    if let Some(window) = MAIN_WINDOW.with(|slot| slot.borrow().clone()) {
        window.present();
        return;
    }

    let window = MainWindow::new(app);
    MAIN_WINDOW.with(|slot| *slot.borrow_mut() = Some(window.clone()));
    window.present();
}
