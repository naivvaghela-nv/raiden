pub mod connections;
pub mod packages;
pub mod settings;
use crate::{config::Settings, search};
use anyhow::{Context, Result, ensure};
use gtk::{
    Align, Box as Section, Button, Entry, Image, Label, Orientation, Window, gdk, gio, glib,
    prelude::*,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::{Cell, OnceCell, RefCell},
    env,
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
};

enum Target {
    App(gio::AppInfo),
    Action(Vec<String>),
}

struct Item {
    title: String,
    key: String,
    icon: Option<gio::Icon>,
    target: Target,
}

impl Item {
    fn activate(&self, root: &Path) -> Result<()> {
        match &self.target {
            Target::App(app) => app.launch(&[], None::<&gio::AppLaunchContext>)?,
            Target::Action(argv) => {
                let exe = env::current_exe()?;
                let resolve = |arg: &String| {
                    if arg == "@raiden" {
                        exe.clone()
                    } else {
                        PathBuf::from(arg)
                    }
                };
                // No shell expansion. The action may outlive this short-lived launcher.
                Command::new(resolve(&argv[0]))
                    .args(argv[1..].iter().map(resolve))
                    .env("RAIDEN_CONFIG_DIR", root)
                    .spawn()
                    .with_context(|| format!("Could not run {}", argv[0]))?;
            }
        }
        Ok(())
    }
}

fn applications(favorites: &[String]) -> Vec<Item> {
    let mut entries: Vec<_> = gio::AppInfo::all()
        .into_iter()
        .filter(|app| app.should_show())
        .map(|app| {
            let id = app.id().unwrap_or_default();
            let priority = favorites
                .iter()
                .position(|v| v == id.as_str())
                .unwrap_or(usize::MAX);
            let title = app.display_name().to_string();
            (
                priority,
                Item {
                    key: title.to_lowercase(),
                    title,
                    icon: app.icon(),
                    target: Target::App(app),
                },
            )
        })
        .collect();
    for (id, title, key, icon, command) in [
        (
            "@files",
            "Files",
            "files yazi file manager",
            "system-file-manager-symbolic",
            vec!["kitty", "@raiden", "files"],
        ),
        (
            "@settings",
            "Settings",
            "settings preferences wallpaper sound",
            "preferences-system-symbolic",
            vec!["@raiden", "settings"],
        ),
    ] {
        if let Some(priority) = favorites.iter().position(|v| v == id) {
            entries.push((
                priority,
                Item {
                    title: title.into(),
                    key: key.into(),
                    icon: Some(gio::ThemedIcon::new(icon).upcast()),
                    target: Target::Action(command.into_iter().map(str::to_owned).collect()),
                },
            ));
        }
    }
    entries.sort_by(|(a, one), (b, two)| a.cmp(b).then_with(|| one.key.cmp(&two.key)));
    entries.into_iter().map(|(_, item)| item).collect()
}

// Reuse a bounded set of widgets while the query and selection change.
struct Row {
    button: Button,
    title: Label,
    icon: Image,
    enter: Label,
}

impl Row {
    fn new() -> Self {
        let button = Button::new();
        button.set_focusable(false);
        button.add_css_class("result");
        let content = Section::new(Orientation::Horizontal, 14);
        let icon = Image::new();
        icon.set_size_request(28, 28);
        let title = label("", "title");
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title.set_xalign(0.0);
        title.set_hexpand(true);
        let enter = label("↵", "enter");
        content.append(&icon);
        content.append(&title);
        content.append(&enter);
        button.set_child(Some(&content));
        Self {
            button,
            title,
            icon,
            enter,
        }
    }

    fn show(&self, item: &Item, selected: bool) {
        self.button.set_visible(true);
        self.enter.set_visible(selected);
        if selected {
            self.button.add_css_class("active");
        } else {
            self.button.remove_css_class("active");
        }
        self.title.set_text(&item.title);
        self.icon
            .set_pixel_size(if matches!(item.target, Target::Action(_)) {
                20
            } else {
                26
            });
        if let Some(icon) = &item.icon {
            self.icon.set_from_gicon(icon);
        } else {
            self.icon
                .set_icon_name(Some("application-x-executable-symbolic"));
        }
    }
}

struct View {
    root: PathBuf,
    favorites: Vec<String>,
    apps: OnceCell<Vec<Item>>,
    actions: Vec<Item>,
    panel: Cell<bool>,
    results: RefCell<Vec<usize>>,
    selected: Cell<usize>,
    input: Entry,
    tabs: [Button; 2],
    list: Section,
    rows: Vec<Row>,
    count: Label,
    status: Label,
    main: glib::MainLoop,
}

impl View {
    fn items(&self) -> &[Item] {
        if self.panel.get() {
            &self.actions
        } else {
            self.apps.get_or_init(|| applications(&self.favorites))
        }
    }

    fn switch(&self, panel: bool) {
        self.panel.set(panel);
        for (i, tab) in self.tabs.iter().enumerate() {
            if i == usize::from(panel) {
                tab.add_css_class("current");
            } else {
                tab.remove_css_class("current");
            }
        }
        self.input.set_placeholder_text(Some(if panel {
            "Search controls"
        } else {
            "Search applications"
        }));
        self.input.grab_focus();
        if self.input.text().is_empty() {
            self.search();
        } else {
            self.input.set_text(""); // Emits changed.
        }
    }

    fn search(&self) {
        let keys = self.items().iter().map(|item| item.key.as_str());
        self.results.replace(search::rank(keys, &self.input.text()));
        self.selected.set(0);
        self.draw();
    }

    fn scroll(&self, delta: isize) {
        let len = self.results.borrow().len();
        if len > 0 {
            self.selected
                .set((self.selected.get() as isize + delta).rem_euclid(len as isize) as usize);
            self.draw();
        }
    }

    fn first(&self) -> usize {
        self.selected.get().saturating_sub(self.rows.len() - 1)
    }

    fn draw(&self) {
        let results = self.results.borrow();
        let total = results.len();
        let selected = self.selected.get();
        self.count.set_text(&format!(
            "{} / {total}",
            if total == 0 { 0 } else { selected + 1 }
        ));
        self.status.remove_css_class("failure");
        self.status.set_text(if total == 0 {
            "No matches. Try a different search."
        } else {
            "↑ ↓  Move       ↵  Open       Tab  Switch"
        });
        for (offset, row) in self.rows.iter().enumerate() {
            let index = self.first() + offset;
            if let Some(&id) = results.get(index) {
                row.show(&self.items()[id], index == selected);
            } else {
                row.button.set_visible(false);
            }
        }
    }

    fn launch(&self, index: usize) {
        if let Some(&id) = self.results.borrow().get(index) {
            match self.items()[id].activate(&self.root) {
                Ok(()) => self.main.quit(),
                Err(err) => {
                    self.status.add_css_class("failure");
                    self.status.set_text(&format!("{err:#}"));
                }
            }
        }
    }

    fn connect(self: &Rc<Self>, window: &Window, card: &Section) {
        let view = self.clone();
        self.input.connect_changed(move |_| view.search());
        for (index, tab) in self.tabs.iter().enumerate() {
            let view = self.clone();
            tab.connect_clicked(move |_| view.switch(index == 1));
        }
        for (offset, row) in self.rows.iter().enumerate() {
            let view = self.clone();
            row.button
                .connect_clicked(move |_| view.launch(view.first() + offset));
        }

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let view = self.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            use gdk::Key;
            match key {
                Key::Escape => view.main.quit(),
                Key::Up => view.scroll(-1),
                Key::Down => view.scroll(1),
                Key::Tab | Key::ISO_Left_Tab => view.switch(!view.panel.get()),
                Key::Return | Key::KP_Enter => view.launch(view.selected.get()),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        window.add_controller(keys);

        let scroll = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE,
        );
        let view = self.clone();
        scroll.connect_scroll(move |_, _, dy| {
            if dy != 0.0 {
                view.scroll(dy.signum() as isize);
            }
            glib::Propagation::Stop
        });
        self.list.add_controller(scroll);

        let outside = gtk::GestureClick::new();
        outside.set_propagation_phase(gtk::PropagationPhase::Capture);
        let card = card.clone();
        let main = self.main.clone();
        outside.connect_pressed(move |gesture, _, x, y| {
            if let Some(widget) = gesture.widget()
                && let Some(bounds) = card.compute_bounds(&widget)
                && !bounds.contains_point(&gtk::graphene::Point::new(x as f32, y as f32))
            {
                main.quit();
            }
        });
        window.add_controller(outside);
        let main = self.main.clone();
        window.connect_close_request(move |_| {
            main.quit();
            glib::Propagation::Proceed
        });
    }
}

fn label(text: &str, class: &str) -> Label {
    let label = Label::new(Some(text));
    label.add_css_class(class);
    label
}

fn style(path: &Path) -> Result<gio::FileMonitor> {
    let provider = gtk::CssProvider::new();
    let errors = Rc::new(RefCell::new(Vec::new()));
    let report = errors.clone();
    provider.connect_parsing_error(move |_, section, error| {
        report.borrow_mut().push(format!("{section}: {error}"));
    });
    provider.load_from_path(path);
    ensure!(errors.borrow().is_empty(), "{}", errors.borrow().join("\n"));
    let display = gdk::Display::default().context("no display")?;
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    // Matugen can replace the palette atomically. Monitor the parent so
    // replacement and subsequent changes reach the same open window.
    let folder = path.parent().context("no profile directory")?;
    let palette = gio::File::for_path(folder.join("palette.css"));
    let monitor = gio::File::for_path(folder)
        .monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)?;
    let css = path.to_owned();
    let pending = Rc::new(Cell::new(false));
    monitor.connect_changed(move |_, file, other, _| {
        if (file.equal(&palette) || other.is_some_and(|f| f.equal(&palette)))
            && !pending.replace(true)
        {
            let (provider, css, pending, errors) = (
                provider.clone(),
                css.clone(),
                pending.clone(),
                errors.clone(),
            );
            glib::timeout_add_local_once(std::time::Duration::from_millis(100), move || {
                pending.set(false);
                errors.borrow_mut().clear();
                provider.load_from_path(&css);
            });
        }
    });
    Ok(monitor)
}

pub fn open(root: &Path, settings: Settings, panel: bool) -> Result<()> {
    gtk::init().context("connect to your Wayland session")?;
    ensure!(
        gtk4_layer_shell::is_supported(),
        "this compositor must support wlr-layer-shell"
    );
    let _palette = style(&root.join("launcher.css"))?;

    let window = Window::new();
    window.init_layer_shell();
    window.set_namespace(Some("raiden"));
    window.set_layer(Layer::Overlay);
    window.set_keyboard_mode(KeyboardMode::Exclusive);
    window.set_exclusive_zone(-1);
    for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
        window.set_anchor(edge, true);
    }
    window.add_css_class("raiden");

    let card = Section::new(Orientation::Vertical, 0);
    card.set_halign(Align::Center);
    card.set_valign(Align::Center);
    card.set_width_request(settings.width);
    card.add_css_class("card");
    let header = Section::new(Orientation::Horizontal, 12);
    header.add_css_class("header");
    let glass = Image::from_icon_name("system-search-symbolic");
    glass.set_pixel_size(22);
    header.append(&glass);
    let input = Entry::new();
    input.set_hexpand(true);
    header.append(&input);
    let escape = Button::with_label("Esc");
    escape.add_css_class("escape");
    escape.set_focusable(false);
    header.append(&escape);
    card.append(&header);

    let switcher = Section::new(Orientation::Horizontal, 5);
    switcher.add_css_class("switcher");
    let tabs = [
        Button::with_label("Applications"),
        Button::with_label("Controls"),
    ];
    for tab in &tabs {
        tab.set_focusable(false);
        switcher.append(tab);
    }
    let count = label("", "count");
    count.set_hexpand(true);
    count.set_xalign(1.0);
    switcher.append(&count);
    card.append(&switcher);
    let list = Section::new(Orientation::Vertical, 2);
    list.add_css_class("results");
    let rows = (0..settings.rows)
        .map(|_| {
            let row = Row::new();
            list.append(&row.button);
            row
        })
        .collect();
    card.append(&list);
    let footer = Section::new(Orientation::Horizontal, 10);
    footer.add_css_class("footer");
    let status = label("", "hint");
    status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    status.set_hexpand(true);
    status.set_xalign(0.0);
    footer.append(&status);
    card.append(&footer);
    window.set_child(Some(&card));

    let actions = settings
        .actions
        .into_iter()
        .map(|action| Item {
            key: action.name.to_lowercase(),
            title: action.name,
            icon: Some(gio::ThemedIcon::new(&action.icon).upcast()),
            target: Target::Action(action.command),
        })
        .collect();
    let main = glib::MainLoop::new(None, false);
    let quit = main.clone();
    escape.connect_clicked(move |_| quit.quit());
    let view = Rc::new(View {
        root: root.to_owned(),
        favorites: settings.favorites,
        apps: OnceCell::new(),
        actions,
        panel: Cell::new(panel),
        results: RefCell::default(),
        selected: Cell::default(),
        input,
        tabs,
        list,
        rows,
        count,
        status,
        main,
    });
    view.connect(&window, &card);
    view.switch(panel);
    window.present();
    view.main.run();
    window.close();
    Ok(())
}
