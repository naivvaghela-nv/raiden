use super::{label, style};
use crate::{
    connectivity::Control,
    devices::{self, Action, Snapshot},
};
use anyhow::{Context, Result};
use gtk::{
    Align, Box as Section, Button, Image, Label,
    Orientation::{Horizontal, Vertical},
    Window, gdk, gio, glib,
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    path::Path,
    process::Command,
    rc::Rc,
    time::Duration,
};

struct Panel {
    control: Control,
    window: Window,
    summary: Label,
    message: Label,
    list: Section,
    scan: Button,
    snapshot: RefCell<Option<Snapshot>>,
    loading: Cell<bool>,
    busy: Cell<bool>,
}

fn text(s: &str, class: &str) -> Label {
    let l = label(s, class);
    l.set_xalign(0.);
    l.set_hexpand(true);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l
}

impl Panel {
    fn refresh(self: &Rc<Self>) {
        if self.loading.replace(true) {
            return;
        }
        let view = self.clone();
        let control = self.control;
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || devices::read(control))
                .await
                .unwrap_or(Err("Cannot read devices"));
            view.loading.set(false);
            match result {
                Ok(snapshot) => view.draw(snapshot),
                Err(message) => view.draw(Snapshot {
                    summary: message.into(),
                    rows: vec![],
                    can_scan: false,
                }),
            }
        });
    }

    fn draw(self: &Rc<Self>, snapshot: Snapshot) {
        if self.snapshot.borrow().as_ref() == Some(&snapshot) {
            return;
        }
        self.summary.set_text(&snapshot.summary);
        self.scan
            .set_sensitive(snapshot.can_scan && !self.busy.get());
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        if snapshot.rows.is_empty() {
            let empty = if snapshot.can_scan {
                "No results yet. Choose Scan to search nearby."
            } else {
                "Open Advanced to check your settings."
            };
            let info = label(empty, "count");
            info.set_margin_top(90);
            self.list.append(&info);
        }
        for row in &snapshot.rows {
            let line = Section::new(Horizontal, 14);
            line.add_css_class("result");
            let icon = match (self.control, row.connected) {
                (_, true) => "emblem-ok-symbolic",
                (Control::Network, false) => "network-wireless-symbolic",
                (Control::Bluetooth, false) => "bluetooth-symbolic",
            };
            let image = Image::from_icon_name(icon);
            image.set_pixel_size(20);
            if row.connected {
                line.add_css_class("active");
                image.add_css_class("enter");
            }
            line.append(&image);
            let copy = Section::new(Vertical, 3);
            let name = text(&row.name, "title");
            name.set_tooltip_text(Some(&row.name));
            copy.append(&name);
            copy.append(&text(&row.detail, "count"));
            line.append(&copy);
            let button = Button::with_label(row.action.label());
            button.add_css_class("connection-action");
            button.set_valign(Align::Center);
            let weak = Rc::downgrade(self);
            let action = row.action.clone();
            let target = row.name.clone();
            button.connect_clicked(move |_| {
                if let Some(view) = weak.upgrade() {
                    view.confirm(action.clone(), &target);
                }
            });
            line.append(&button);
            self.list.append(&line);
        }
        self.snapshot.replace(Some(snapshot));
    }

    fn confirm(self: &Rc<Self>, action: Action, name: &str) {
        let dialog = gtk::AlertDialog::builder()
            .modal(true)
            .message(format!("{}  ·  {}?", action.label(), name))
            .detail(match action {
                Action::Wifi { active: true, .. } => "This disconnects the Wi-Fi interface.",
                Action::Wifi { .. } => {
                    "This may switch networks. Complete any password prompt in Kitty."
                }
                Action::Bluetooth { method: "Pair", .. } => {
                    "Check any pairing code on both devices."
                }
                _ => "This changes your Bluetooth connection.",
            })
            .buttons(["Cancel", action.label()])
            .cancel_button(0)
            .default_button(0)
            .build();
        let weak = Rc::downgrade(self);
        dialog.choose(
            Some(&self.window),
            gio::Cancellable::NONE,
            move |response| {
                if let Ok(1) = response
                    && let Some(view) = weak.upgrade()
                {
                    view.request(Some(action));
                }
            },
        );
    }

    fn request(self: &Rc<Self>, action: Option<Action>) {
        if self.busy.replace(true) {
            return;
        }
        self.scan.set_sensitive(false);
        self.list.set_sensitive(false);
        self.message.remove_css_class("failure");
        self.message.set_text(if action.is_none() {
            "Scanning nearby…"
        } else {
            "Waiting for the device…"
        });
        let view = self.clone();
        let control = self.control;
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || match action {
                Some(action) => action.run(),
                None => devices::scan(control),
            })
            .await
            .unwrap_or(Err("Request failed"));
            view.busy.set(false);
            view.list.set_sensitive(true);
            view.scan
                .set_sensitive(view.snapshot.borrow().as_ref().is_some_and(|s| s.can_scan));
            if result.is_err() {
                view.message.add_css_class("failure");
            }
            view.message.set_text(result.unwrap_or_else(|e| e));
            view.refresh();
        });
    }
}

fn build(control: Control) -> Rc<Panel> {
    let (title, icon, command) = match control {
        Control::Network => ("Wi-Fi", "network-wireless-symbolic", "network"),
        Control::Bluetooth => ("Bluetooth", "bluetooth-symbolic", "bluetooth"),
    };
    let window = Window::builder()
        .title(format!("{title} — Raiden"))
        .resizable(false)
        .decorated(false)
        .build();
    window.add_css_class("raiden");
    window.add_css_class("connections");
    let card = Section::new(Vertical, 10);
    card.add_css_class("card");
    card.set_width_request(540);
    let header = Section::new(Horizontal, 14);
    header.add_css_class("header");
    let image = Image::from_icon_name(icon);
    image.set_pixel_size(28);
    header.append(&image);
    let top = Section::new(Vertical, 4);
    top.append(&text(title, "brand"));
    let summary = text("Reading devices…", "count");
    top.append(&summary);
    header.append(&top);
    let scan = Button::with_label("Scan");
    scan.add_css_class("connection-action");
    scan.set_sensitive(false);
    header.append(&scan);
    let close = Button::with_label("Esc");
    close.add_css_class("escape");
    header.append(&close);
    card.append(&header);

    let list = Section::new(Vertical, 4);
    list.add_css_class("results");
    let scroller = gtk::ScrolledWindow::builder()
        .min_content_height(320)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&list)
        .build();
    card.append(&scroller);
    let footer = Section::new(Horizontal, 12);
    footer.add_css_class("footer");
    let message = text("Updates every 5 seconds", "hint");
    message.set_wrap(true);
    message.set_ellipsize(gtk::pango::EllipsizeMode::None);
    message.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    footer.append(&message);
    let advanced = Button::with_label("Advanced ↗");
    advanced.add_css_class("connection-action");
    footer.append(&advanced);
    card.append(&footer);
    window.set_child(Some(&card));
    let keys = gtk::EventControllerKey::new();
    let weak = window.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape
            && let Some(w) = weak.upgrade()
        {
            w.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    let weak = window.downgrade();
    close.connect_clicked(move |_| {
        if let Some(w) = weak.upgrade() {
            w.close()
        }
    });
    let panel = Rc::new(Panel {
        control,
        window,
        summary,
        message,
        list,
        scan,
        snapshot: RefCell::default(),
        loading: Cell::default(),
        busy: Cell::default(),
    });
    let weak = Rc::downgrade(&panel);
    panel.scan.connect_clicked(move |_| {
        if let Some(view) = weak.upgrade() {
            view.request(None)
        }
    });
    let weak = Rc::downgrade(&panel);
    advanced.connect_clicked(move |_| {
        if let Some(view) = weak.upgrade() {
            let child = std::env::current_exe()
                .and_then(|exe| Command::new("kitty").arg(exe).arg(command).spawn());
            match child {
                Ok(_) => view.window.close(),
                Err(_) => view.message.set_text("Could not open Kitty"),
            }
        }
    });
    panel
}

pub fn open(root: &Path, control: Control) -> Result<()> {
    gtk::init().context("connect to your desktop session")?;
    style(&root.join("launcher.css"))?;
    let panel = build(control);
    let main = glib::MainLoop::new(None, false);
    let quit = main.clone();
    panel.window.connect_close_request(move |_| {
        quit.quit();
        glib::Propagation::Proceed
    });
    panel.window.present();
    panel.refresh();
    let weak = Rc::downgrade(&panel);
    let timer = glib::timeout_add_local(Duration::from_secs(5), move || {
        if let Some(panel) = weak.upgrade() {
            panel.refresh();
        }
        glib::ControlFlow::Continue
    });
    main.run();
    timer.remove();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::Row;

    #[test]
    #[ignore = "requires a graphical GTK test display"]
    fn connection_windows() {
        gtk::init().unwrap();
        style(Path::new("config/launcher.css")).unwrap();
        for control in [Control::Network, Control::Bluetooth] {
            let view = build(control);
            view.draw(Snapshot {
                summary: "Offline".into(),
                rows: vec![],
                can_scan: false,
            });
            assert!(!view.scan.is_sensitive());
            let action = match control {
                Control::Network => Action::Wifi {
                    bssid: "02:11:22:33:44:55".into(),
                    interface: "wlan0".into(),
                    active: false,
                },
                Control::Bluetooth => Action::Bluetooth {
                    path: "/test".into(),
                    method: "Pair",
                },
            };
            view.draw(Snapshot {
                summary: "Test".into(),
                rows: (0..10)
                    .map(|i| Row {
                        name: format!("Studio {i}  {}", "x".repeat(65)),
                        detail: "Nearby".into(),
                        connected: false,
                        action: action.clone(),
                    })
                    .collect(),
                can_scan: true,
            });
            assert!(view.scan.is_sensitive());
            let first = view.list.first_child().unwrap();
            let button = first.last_child().unwrap().downcast::<Button>().unwrap();
            assert_eq!(button.label().unwrap(), action.label());
            view.window.present();
            let loop_ = glib::MainLoop::new(None, false);
            let quit = loop_.clone();
            glib::timeout_add_local_once(Duration::from_millis(200), move || quit.quit());
            loop_.run();
            assert!(
                view.window.width() >= 500 && view.window.width() < 700,
                "{}",
                view.window.width()
            );
            assert!(view.window.height() >= 400 && view.window.height() < 650);
            view.window.close();
        }
    }
}
