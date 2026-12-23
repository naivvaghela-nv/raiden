use super::{label, style};
use crate::config::Settings;
use anyhow::{Context, Result, ensure};
use gtk::{
    Box as Section, Button, Label,
    Orientation::{Horizontal, Vertical},
    Window, gdk, gio, glib,
    prelude::*,
};
use std::{cell::RefCell, fs, io::Write, path::Path, process::Command, rc::Rc};

// Preserve comments, formatting, and unsaved external edits.
fn save(file: &Path, original: &str, width: i32, rows: usize) -> Result<String> {
    ensure!(!file.is_symlink(), "Edit the linked profile at its source.");
    let mut doc = original.parse::<toml_edit::DocumentMut>()?;
    for (key, n) in [("width", width as i64), ("rows", rows as i64)] {
        let item = doc[key].as_value_mut().context("Expected a number")?;
        let decor = item.decor().clone();
        *item = toml_edit::Value::from(n);
        *item.decor_mut() = decor;
    }
    let next = doc.to_string();
    Settings::parse(&next)?;
    let parent = file.parent().context("Missing profile directory")?;
    ensure!(
        fs::read_to_string(file)? == original,
        "File changed. Reopen Settings."
    );
    if next == original {
        return Ok(next);
    }
    let mut backup = tempfile::Builder::new()
        .prefix("raiden.toml.before-")
        .tempfile_in(parent)?;
    backup.write_all(original.as_bytes())?;
    backup.as_file().sync_all()?;
    backup.keep()?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(next.as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist(file)?;
    Ok(next)
}

pub(super) fn button(title: &str) -> Button {
    let b = Button::with_label(title);
    b.add_css_class("connection-action");
    b
}
pub(super) fn shell(title: &str) -> (Window, Section, Label) {
    let window = Window::builder()
        .title(title)
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("raiden");
    window.add_css_class("connections");
    let card = Section::new(Vertical, 10);
    card.set_width_request(570);
    card.add_css_class("card");
    let heading = Section::new(Horizontal, 12);
    heading.add_css_class("header");
    let name = label(title, "brand");
    name.set_hexpand(true);
    name.set_xalign(0.);
    heading.append(&name);
    let close = button("Esc");
    let weak = window.downgrade();
    close.connect_clicked(move |_| {
        if let Some(w) = weak.upgrade() {
            w.close()
        }
    });
    heading.append(&close);
    card.append(&heading);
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
    let content = Section::new(Vertical, 8);
    content.add_css_class("results");
    let scroll = gtk::ScrolledWindow::builder()
        .min_content_height(390)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&content)
        .build();
    card.append(&scroll);
    let status = label("", "footer");
    status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    status.set_xalign(0.);
    card.append(&status);
    window.set_child(Some(&card));
    (window, content, status)
}

pub(super) fn run(window: &Window) {
    let main = glib::MainLoop::new(None, false);
    let quit = main.clone();
    window.connect_close_request(move |_| {
        quit.quit();
        glib::Propagation::Proceed
    });
    window.present();
    main.run();
}

fn row(content: &Section, icon: &str, title: &str) -> Section {
    let line = Section::new(Horizontal, 10);
    line.add_css_class("result");
    let image = gtk::Image::from_icon_name(icon);
    image.add_css_class("enter");
    image.set_pixel_size(20);
    line.append(&image);
    let l = label(title, "title");
    l.set_hexpand(true);
    l.set_xalign(0.);
    line.append(&l);
    content.append(&line);
    line
}

fn execute(mut cmd: Command, label: &Label, success: &'static str, done: impl FnOnce() + 'static) {
    let label = label.clone();
    label.set_text("Applying…");
    glib::spawn_future_local(async move {
        let ok = gio::spawn_blocking(move || cmd.output().is_ok_and(|o| o.status.success()))
            .await
            .unwrap_or(false);
        label.set_text(if ok {
            success
        } else {
            "Could not apply. Check the required tool or service."
        });
        done();
    });
}

fn build(root: &Path) -> Result<Window> {
    let file = root.join("raiden.toml");
    let source = fs::read_to_string(&file)?;
    let settings = Settings::parse(&source)?;
    let (window, content, status) = shell("Settings");
    status.set_text("Changes to the launcher take effect next time it opens.");
    let wall = row(
        &content,
        "preferences-desktop-wallpaper-symbolic",
        "Wallpaper & colors",
    );
    let choose = button("Choose image");
    wall.append(&choose);
    let weak = window.downgrade();
    let note = status.clone();
    choose.connect_clicked(move |_| {
        if let Some(w) = weak.upgrade() {
            let note = note.clone();
            let filter = gtk::FileFilter::new();
            filter.add_pixbuf_formats();
            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            gtk::FileDialog::builder()
                .title("Choose wallpaper")
                .filters(&filters)
                .build()
                .open(Some(&w), gio::Cancellable::NONE, move |result| {
                    if let Some(path) = result.ok().and_then(|f| f.path()) {
                        let script = glib::user_config_dir().join("hypr/apply-theme.sh");
                        if !script.is_file() {
                            note.set_text("Set up hypr/apply-theme.sh to change wallpapers.");
                            return;
                        }
                        let mut cmd = Command::new(script);
                        cmd.arg(path);
                        execute(cmd, &note, "Wallpaper and colors updated", || {});
                    }
                });
        }
    });
    let layout = row(&content, "view-list-symbolic", "Launcher");
    let width = gtk::SpinButton::with_range(320., 1400., 10.);
    width.set_value(settings.width as f64);
    let rows = gtk::SpinButton::with_range(2., 12., 1.);
    rows.set_value(settings.rows as f64);
    layout.append(&width);
    layout.append(&label("px", "count"));
    layout.append(&rows);
    layout.append(&label("rows", "count"));
    let apply = button("Save");
    let text = Rc::new(RefCell::new(source));
    let note = status.clone();
    apply.connect_clicked(move |_| {
        let saved = save(
            &file,
            &text.borrow(),
            width.value_as_int(),
            rows.value_as_int() as usize,
        );
        match saved {
            Ok(s) => {
                text.replace(s);
                note.set_text("Saved. Reopen the launcher to use this layout.")
            }
            Err(e) => note.set_text(&e.to_string()),
        }
    });
    layout.append(&apply);

    for (title, icon, target) in [
        (
            "Output",
            "audio-volume-high-symbolic",
            "@DEFAULT_AUDIO_SINK@",
        ),
        (
            "Microphone",
            "audio-input-microphone-symbolic",
            "@DEFAULT_AUDIO_SOURCE@",
        ),
    ] {
        let line = row(&content, icon, title);
        let level = label("…", "count");
        line.append(&level);
        let update = Rc::new(move || {
            let l = level.clone();
            glib::spawn_future_local(async move {
                if let Ok(Some(s)) = gio::spawn_blocking(move || {
                    crate::probe::probe("wpctl", &["get-volume", target])
                })
                .await
                {
                    if let Some(value) = s
                        .split_whitespace()
                        .nth(1)
                        .and_then(|n| n.parse::<f32>().ok())
                    {
                        let state = if s.contains("MUTED") { "Muted" } else { "" };
                        l.set_text(&format!("{:.0}% {state}", 100. * value));
                    }
                } else {
                    l.set_text("Unavailable")
                }
            });
        });
        update();
        for (caption, value) in [("−", "5%-"), ("+", "5%+"), ("Mute / unmute", "toggle")] {
            let b = button(caption);
            let note = status.clone();
            let update = update.clone();
            b.connect_clicked(move |_| {
                let mut cmd = Command::new("wpctl");
                if value == "toggle" {
                    cmd.args(["set-mute", target, value]);
                } else {
                    cmd.args(["set-volume", "--limit", "1.0", target, value]);
                }
                let update = update.clone();
                execute(cmd, &note, "Audio updated", move || update());
            });
            line.append(&b);
        }
    }

    for (title, icon, args) in [
        (
            "Network & Wi-Fi",
            "network-wireless-symbolic",
            &["network", "panel"][..],
        ),
        (
            "Bluetooth",
            "bluetooth-symbolic",
            &["bluetooth", "panel"][..],
        ),
        (
            "Installed packages",
            "system-software-install-symbolic",
            &["uninstall"][..],
        ),
    ] {
        let line = row(&content, icon, title);
        let b = button("Manage");
        let note = status.clone();
        b.connect_clicked(move |_| {
            let child =
                std::env::current_exe().and_then(|exe| Command::new(exe).args(args).spawn());
            match child {
                Ok(mut child) => {
                    std::thread::spawn(move || {
                        let _ = child.wait();
                    });
                }
                Err(_) => note.set_text("Could not open panel"),
            }
        });
        line.append(&b);
    }
    Ok(window)
}

pub fn open(root: &Path) -> Result<()> {
    gtk::init().context("connect to desktop")?;
    let _palette = style(&root.join("launcher.css"))?;
    run(&build(root)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a graphical GTK test display"]
    fn settings_window() {
        gtk::init().unwrap();
        let _watch = style(Path::new("config/launcher.css")).unwrap();
        let w = build(Path::new("config")).unwrap();
        w.present();
        let main = glib::MainLoop::new(None, false);
        let quit = main.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || quit.quit());
        main.run();
        assert!((500..750).contains(&w.width()), "{}", w.width());
        w.close();
    }
    #[test]
    fn keeps_comments_backs_up_and_refuses_stale_edits() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("raiden.toml");
        let original =
            include_str!("../../config/raiden.toml").replace("rows = 6", "rows = 6 # custom");
        fs::write(&file, &original).unwrap();
        let next = save(&file, &original, 600, 7).unwrap();
        assert!(next.contains("rows = 7 # custom"));
        assert!(save(&file, &original, 400, 5).is_err());
        assert!(save(&file, &next, 600, 90).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), next);
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 2);
    }
}
