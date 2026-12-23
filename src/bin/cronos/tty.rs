// Linux terminal calls are kept here. The rest of Cronos owns ordinary files.
use anyhow::{Result, ensure};
use std::{
    fs::File,
    io::{self, Write},
    os::{
        fd::{FromRawFd, RawFd},
        unix::process::CommandExt,
    },
    process::{Child, Command},
};

pub type Size = (u16, u16);
pub fn size() -> Size {
    let mut w = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: TIOCGWINSZ writes one winsize to the provided address.
    unsafe {
        libc::ioctl(0, libc::TIOCGWINSZ, &mut w);
    }
    (w.ws_row.clamp(2, 200), w.ws_col.clamp(4, 600))
}
pub fn resize(fd: RawFd, (rows, cols): Size) {
    let w = libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: TIOCSWINSZ reads the live winsize by reference.
    unsafe {
        libc::ioctl(fd, libc::TIOCSWINSZ, &w);
    }
}
pub fn spawn(mut cmd: Command, size: Size) -> Result<(Child, File)> {
    let (mut master, mut slave) = (-1, -1);
    // SAFETY: openpty initializes two distinct owned descriptors on success.
    let (master, slave) = unsafe {
        if libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
        ) < 0
        {
            return Err(io::Error::last_os_error().into());
        }
        resize(master, size);
        libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(slave, libc::F_SETFD, libc::FD_CLOEXEC);
        (File::from_raw_fd(master), File::from_raw_fd(slave))
    };
    cmd.stdin(slave.try_clone()?)
        .stdout(slave.try_clone()?)
        .stderr(slave);
    // SAFETY: only async-signal-safe syscalls between fork and exec. The
    // child's descriptor 0 has already been replaced with the PTY slave.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    Ok((cmd.spawn()?, master))
}
pub fn wait(fds: &[RawFd], timeout: i32) -> io::Result<Vec<bool>> {
    let mut events: Vec<_> = fds
        .iter()
        .map(|fd| libc::pollfd {
            fd: *fd,
            events: libc::POLLIN,
            revents: 0,
        })
        .collect();
    // SAFETY: the event array is allocated for exactly this many entries.
    let n = unsafe { libc::poll(events.as_mut_ptr(), events.len() as _, timeout) };
    if n < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
        return Err(io::Error::last_os_error());
    }
    Ok(events.iter().map(|e| e.revents != 0).collect())
}

pub struct Raw(libc::termios);
impl Raw {
    pub fn enter() -> Result<Self> {
        let mut attrs = std::mem::MaybeUninit::uninit();
        // SAFETY: termios is read only after successful initialization.
        let guard = unsafe {
            ensure!(
                libc::tcgetattr(0, attrs.as_mut_ptr()) == 0,
                "use a terminal to attach"
            );
            let saved = attrs.assume_init();
            let mut raw = saved;
            libc::cfmakeraw(&mut raw);
            ensure!(
                libc::tcsetattr(0, libc::TCSANOW, &raw) == 0,
                "cannot enter raw mode"
            );
            Self(saved)
        };
        io::stdout().write_all(b"\x1b[?1049h\x1b[H\x1b[2J")?;
        io::stdout().flush()?;
        Ok(guard)
    }
}
impl Drop for Raw {
    fn drop(&mut self) {
        // SAFETY: saved termios came from this terminal.
        unsafe {
            libc::tcsetattr(0, libc::TCSANOW, &self.0);
        }
        let _ = io::stdout()
            .write_all(b"\x1b[0m\x1b[?25h\x1b[?2004l\x1b[?1000l\x1b[?1002l\x1b[?1006l\x1b[?1049l");
        let _ = io::stdout().flush();
    }
}
