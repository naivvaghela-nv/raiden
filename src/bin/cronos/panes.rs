use super::tty::{self, Size};
use anyhow::Result;
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    os::fd::{AsRawFd, RawFd},
    os::unix::net::UnixStream,
    process::{Child, Command},
};

struct Pane {
    child: Child,
    pty: File,
    vt: vt100::Parser,
    offset: usize,
}
impl Pane {
    fn open(size: Size) -> Result<Self> {
        let mut cmd = if let Some(exe) = env::var_os("RAIDEN_EXE") {
            let mut c = Command::new(exe);
            c.arg("term");
            c
        } else {
            Command::new(env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into()))
        };
        cmd.env("CRONOS_PANE", "1")
            .env("TERM", "xterm-256color")
            .env_remove("KITTY_WINDOW_ID");
        let (child, pty) = tty::spawn(cmd, size)?;
        Ok(Self {
            child,
            pty,
            vt: vt100::Parser::new(size.0, size.1, 1000),
            offset: 0,
        })
    }
    fn scroll(&mut self, offset: usize) {
        self.vt.screen_mut().set_scrollback(offset);
        self.offset = self.vt.screen().scrollback();
    }
}
impl Drop for Pane {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

#[derive(Clone, Copy)]
struct Rect {
    y: u16,
    x: u16,
    h: u16,
    w: u16,
}
pub struct Layout {
    panes: Vec<Pane>,
    focus: usize,
    size: Size,
    columns: bool,
    zoom: bool,
    prefix: bool,
    last: Vec<Vec<u8>>,
}
impl Layout {
    pub fn new() -> Result<Self> {
        let size = (24, 80);
        Ok(Self {
            panes: vec![Pane::open(size)?],
            size,
            focus: 0,
            columns: true,
            zoom: false,
            prefix: false,
            last: vec![],
        })
    }
    pub fn empty(&self) -> bool {
        self.panes.is_empty()
    }
    pub fn fds(&self) -> impl Iterator<Item = RawFd> + '_ {
        self.panes.iter().map(|p| p.pty.as_raw_fd())
    }
    // Ordinary input changes the display only once the shell responds.
    pub fn needs_refresh(&self) -> bool {
        self.last.is_empty()
    }
    pub fn detach(&mut self) {
        self.last.clear();
        self.prefix = false;
    }
    fn rect(&self, i: usize) -> Option<Rect> {
        let (h, w) = self.size;
        let n = self.panes.len() as u16;
        if self.zoom || n == 1 || if self.columns { w < 12 * n } else { h < 4 * n } {
            return (i == self.focus).then_some(Rect { y: 0, x: 0, h, w });
        }
        let i = i as u16;
        let length = if self.columns { w } else { h };
        let start = length * i / n;
        let end = length * (i + 1) / n - u16::from(i + 1 < n);
        Some(if self.columns {
            Rect {
                x: start,
                y: 0,
                h,
                w: end - start,
            }
        } else {
            Rect {
                y: start,
                x: 0,
                h: end - start,
                w,
            }
        })
    }
    pub fn resize(&mut self, size: Size) {
        self.size = size;
        self.last.clear();
        for i in 0..self.panes.len() {
            if let Some(r) = self.rect(i) {
                let p = &mut self.panes[i];
                if p.vt.screen().size() != (r.h, r.w) {
                    p.vt.screen_mut().set_size(r.h, r.w);
                    tty::resize(p.pty.as_raw_fd(), (r.h, r.w));
                }
            }
        }
    }
    fn remove(&mut self, i: usize) {
        self.panes.remove(i);
        self.focus = self.focus.saturating_sub(usize::from(i <= self.focus));
        self.zoom = false;
        self.resize(self.size);
    }
    pub fn read(&mut self, ready: &[bool], buf: &mut [u8]) -> bool {
        let mut dirty = false;
        for (i, _) in ready.iter().enumerate().rev().filter(|(_, b)| **b) {
            let p = &mut self.panes[i];
            match p.pty.read(buf) {
                Ok(0) => self.remove(i),
                Ok(n) => {
                    let data = &buf[..n];
                    p.vt.process(data);
                    // Answer cursor reports requested by interactive line editors.
                    if data.windows(4).any(|s| s == b"\x1b[6n") {
                        let (r, c) = p.vt.screen().cursor_position();
                        let _ = write!(p.pty, "\x1b[{};{}R", r + 1, c + 1);
                    }
                    if data.windows(4).any(|s| s == b"\x1b[?u") {
                        let _ = p.pty.write_all(b"\x1b[?0u\x1b[?1;2c");
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => self.remove(i),
            }
            dirty = true;
        }
        dirty
    }
    pub fn input(&mut self, mut data: &[u8]) -> Result<bool> {
        while !data.is_empty() && !self.empty() {
            if !self.prefix {
                let n = data.iter().position(|b| *b == 2).unwrap_or(data.len());
                if n != 0 {
                    let p = &mut self.panes[self.focus];
                    if p.offset != 0 {
                        p.scroll(0);
                        self.last.clear();
                    }
                    p.pty.write_all(&data[..n])?;
                }
                if n == data.len() {
                    break;
                }
                self.prefix = true;
                data = &data[n + 1..];
                continue;
            }
            self.prefix = false;
            let key = data[0];
            data = &data[1..];
            let n = self.panes.len();
            match key {
                b'd' => return Ok(false),
                b'k' => {
                    self.panes.clear();
                    return Ok(false);
                }
                b'|' | b'-' if n < 8 => {
                    let new = Pane::open(self.size)?;
                    self.columns = key == b'|';
                    self.zoom = false;
                    self.focus += 1;
                    self.panes.insert(self.focus, new);
                }
                b'o' | b'\t' => self.focus = (self.focus + 1) % n,
                b'p' => self.focus = (self.focus + n - 1) % n,
                b'x' => self.remove(self.focus),
                b'z' => self.zoom = !self.zoom,
                b'[' | b']' => {
                    let p = &mut self.panes[self.focus];
                    let step = usize::from(p.vt.screen().size().0) / 2;
                    p.scroll(if key == b'[' {
                        p.offset + step
                    } else {
                        p.offset.saturating_sub(step)
                    });
                }
                2 => self.panes[self.focus].pty.write_all(&[2])?,
                _ => continue,
            }
            self.resize(self.size);
        }
        Ok(true)
    }
    pub fn render(&mut self, socket: &mut UnixStream) -> io::Result<()> {
        let mut rows = vec![Vec::new(); self.size.0 as usize];
        let mut cursor = None;
        for (i, p) in self.panes.iter().enumerate() {
            let Some(rect) = self.rect(i) else { continue };
            let screen = p.vt.screen();
            let (y, x) = screen.cursor_position();
            if i == self.focus && !screen.hide_cursor() && p.offset == 0 {
                cursor = Some((rect.y + y + 1, rect.x + x.min(rect.w - 1) + 1));
            }
            if rect.y > 0 {
                let line = &mut rows[usize::from(rect.y) - 1];
                write!(
                    line,
                    "\x1b[35m{}{}\x1b[0m",
                    if i == self.focus { "▼" } else { "▲" },
                    "─".repeat(usize::from(rect.w) - 1)
                )?;
            }
            for (r, content) in screen.rows_formatted(0, rect.w).enumerate() {
                let line = &mut rows[r + usize::from(rect.y)];
                if rect.x > 0 {
                    let marker = if r == 0 {
                        if i == self.focus { "▶" } else { "◀" }
                    } else {
                        "│"
                    };
                    write!(line, "\x1b[{}G\x1b[35m{marker}\x1b[0m", rect.x)?;
                }
                write!(line, "\x1b[{}G\x1b[0m", rect.x + 1)?;
                line.extend(content);
            }
        }
        let mut frame = Vec::new();
        frame.extend(b"\x1b[?25l");
        for (i, row) in rows.iter().enumerate() {
            if self.last.get(i) != Some(row) {
                write!(frame, "\x1b[{};1H\x1b[0m\x1b[2K", i + 1)?;
                frame.extend(row);
            }
        }
        if let Some((y, x)) = cursor {
            write!(frame, "\x1b[{y};{x}H\x1b[?25h")?;
        }
        self.last = rows;
        socket.write_all(&frame)
    }
}
