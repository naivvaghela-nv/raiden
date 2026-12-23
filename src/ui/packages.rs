// The graphical process never runs as root. Only a confirmed, single-target
// transaction reaches pacman in a separate interactive terminal.
use super::{
    settings::{button, run, shell},
    style,
};
use crate::probe::probe;
use anyhow::{Context, Result};
use gtk::{Box as Section, Label, Orientation, Window, gio, glib, prelude::*};
use std::{path::Path, process::Command};

const PACMAN: &str = "/usr/bin/pacman";
fn allowed(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['-', '.'])
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"@._+-".contains(&b))
        && !matches!(
            name,
            "base"
                | "base-devel"
                | "pacman"
                | "systemd"
                | "sudo"
                | "glibc"
                | "zsh"
                | "bash"
                | "hyprland"
                | "kitty"
                | "networkmanager"
                | "grub"
                | "waybar"
                | "ironbar"
                | "nushell"
                | "polkit"
                | "mkinitcpio"
        )
        && !name.starts_with("linux")
}

fn candidates() -> Option<Vec<(String, String)>> {
    Some(
        probe(PACMAN, &["-Qet"])?
            .lines()
            .filter_map(|line| {
                let (name, version) = line.split_once(' ')?;
                allowed(name).then(|| (name.to_string(), version.to_string()))
            })
            .collect(),
    )
}

fn preview(name: &str, version: &str) -> bool {
    allowed(name)
        && probe(
            PACMAN,
            &["-R", "--print", "--print-format", "%n %v", "--", name],
        )
        .is_some_and(|s| s == format!("{name} {version}"))
}

fn review(window: &Window, status: &Label, name: String, version: String) {
    let window = window.downgrade();
    let status = status.clone();
    glib::spawn_future_local(async move {
        let (pkg, ver) = (name.clone(), version.clone());
        let valid = gio::spawn_blocking(move || preview(&pkg, &ver))
            .await
            .unwrap_or(false);
        let Some(window) = window.upgrade() else {
            return;
        };
        if !valid {
            status.set_text("Cannot remove safely. Check dependencies or reopen this list.");
            return;
        }
        gtk::AlertDialog::builder().message(format!("Remove {name} {version}?"))
            .detail("Pacman will request administrator access and confirmation in Kitty. Only this package is targeted. Review the final transaction there.")
            .buttons(["Cancel","Review in Kitty"]).cancel_button(0).default_button(0).build()
            .choose(Some(&window),gio::Cancellable::NONE,move|choice|{
                if !matches!(choice,Ok(1)){return}
                match Command::new("kitty").args(["--hold","/usr/bin/sudo","--",PACMAN,"-R","--",&name]).spawn(){
                    Ok(mut child)=>{
                        status.set_text("Review in Kitty. Reopen this list after the transaction.");
                        std::thread::spawn(move||{let _=child.wait();});
                    }
                    Err(_)=>status.set_text("Could not open Kitty."),
                }
            });
    });
}

fn build() -> Window {
    let (window, content, status) = shell("Installed packages");
    let query = gtk::SearchEntry::new();
    query.set_placeholder_text(Some("Search by package name"));
    query.set_margin_start(12);
    query.set_margin_end(12);
    content.append(&query);
    let list = Section::new(Orientation::Vertical, 2);
    content.append(&list);
    let results = list.clone();
    query.connect_search_changed(move |entry| {
        let q = entry.text().to_lowercase();
        let mut child = results.first_child();
        while let Some(item) = child {
            item.set_visible(item.widget_name().to_lowercase().contains(&q));
            child = item.next_sibling();
        }
    });
    status.set_text("Reading local package database…");
    query.set_sensitive(false);
    let weak = window.downgrade();
    glib::spawn_future_local(async move {
        let Ok(Some(items)) = gio::spawn_blocking(candidates).await else {
            status.set_text("Unable to read pacman database.");
            return;
        };
        status.set_text(&format!(
            "{} explicit packages without dependents · Review before removal",
            items.len()
        ));
        for (name, version) in items {
            let row = Section::new(Orientation::Horizontal, 10);
            row.set_widget_name(&name);
            row.add_css_class("result");
            let text = Label::new(Some(&format!("{name}    {version}")));
            text.set_ellipsize(gtk::pango::EllipsizeMode::End);
            text.set_hexpand(true);
            text.set_xalign(0.);
            row.append(&text);
            let b = button("Review");
            let weak = weak.clone();
            let status = status.clone();
            b.connect_clicked(move |_| {
                if let Some(w) = weak.upgrade() {
                    review(&w, &status, name.clone(), version.clone());
                }
            });
            row.append(&b);
            list.append(&row);
        }
        query.set_sensitive(true);
        query.grab_focus();
    });
    window
}

pub fn open(root: &Path) -> Result<()> {
    gtk::init().context("connect to desktop")?;
    let _palette = style(&root.join("launcher.css"))?;
    run(&build());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_options_paths_and_core_packages() {
        for n in [
            "",
            "--noconfirm",
            "x y",
            "/tmp/file",
            "base",
            "pacman",
            "linux-lts",
            "hyprland",
            "x;id",
        ] {
            assert!(!allowed(n));
        }
        assert!(allowed("example-app-git"));
    }
    #[test]
    #[ignore = "requires a local Arch package database"]
    fn package_preview_only() {
        let (name, version) = candidates().unwrap().into_iter().next().unwrap();
        assert!(preview(&name, &version));
        assert!(!preview(&name, "wrong-version"));
    }
}
