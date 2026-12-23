// A session owns one private socket and one event loop. Idle and detached
// sessions block in poll, and no global server is needed for list or startup.
mod panes;
mod tty;
use anyhow::{Context, Result, bail, ensure};
use panes::Layout;
use std::{
    env, fs,
    io::{self, BufRead, IsTerminal, Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{DirBuilderExt, MetadataExt},
            net::{UnixListener, UnixStream},
            process::CommandExt,
        },
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

fn directory(create: bool) -> Result<PathBuf> {
    let root = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .context("missing runtime directory")?;
    ensure!(root.is_absolute(), "expected an absolute runtime directory");
    let path = root.join("raiden-cronos");
    let m = match path.symlink_metadata() {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if !create {
                return Ok(path);
            }
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&path)?;
            path.symlink_metadata()?
        }
        Err(e) => return Err(e.into()),
    };
    // SAFETY: geteuid has no preconditions.
    ensure!(
        m.is_dir() && m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o077 == 0,
        "unsafe session directory"
    );
    Ok(path)
}

fn valid(name: &str) -> bool {
    (1..=63).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        && !matches!(name, "." | "..")
}
fn sessions(root: &Path) -> Result<Vec<(String, String, PathBuf)>> {
    let mut out = vec![];
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e.into()),
    };
    for item in entries {
        let path = item?.path();
        if path.extension().and_then(|e| e.to_str()) == Some("sock")
            && let Some((id, name)) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.split_once('-'))
            && let Ok(pid) = id.parse::<u32>()
            && Path::new("/proc").join(pid.to_string()).exists()
        {
            out.push((id.to_owned(), name.to_owned(), path));
        }
    }
    out.sort();
    Ok(out)
}
fn connect(root: &Path, id: &str) -> Result<UnixStream> {
    let list = sessions(root)?;
    let mut matches = list.iter().filter(|(i, n, _)| i == id || n == id);
    let (_, _, path) = matches.next().context("no such session")?;
    ensure!(
        matches.next().is_none(),
        "ambiguous session name, use the numeric ID"
    );
    Ok(UnixStream::connect(path)?)
}
fn create(name: &str) -> Result<UnixStream> {
    ensure!(
        valid(name),
        "use 1–63 letters, digits, dots, underscores or hyphens"
    );
    let mut command = Command::new(env::current_exe()?);
    command
        .args(["__serve", name])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // SAFETY: setsid is async-signal-safe and detaches from the launching TTY.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    let mut server = command.spawn()?;
    let mut line = String::new();
    io::BufReader::new(server.stdout.take().unwrap()).read_line(&mut line)?;
    ensure!(line.trim() == "ready", "could not start the shell");
    UnixStream::connect(directory(false)?.join(format!("{}-{name}.sock", server.id())))
        .context("connect to session")
}

fn write_size(socket: &mut UnixStream, (r, c): tty::Size) -> io::Result<()> {
    socket.write_all(&[b'W', (r >> 8) as u8, r as u8, (c >> 8) as u8, c as u8])
}
fn attach(mut socket: UnixStream) -> Result<()> {
    let mut size = tty::size();
    write_size(&mut socket, size)?;
    let mut answer = [0];
    socket.read_exact(&mut answer)?;
    ensure!(answer[0] == b'+', "session already attached");
    let _raw = tty::Raw::enter()?;
    let mut buf = [0; 32768];
    let mut out = io::stdout().lock();
    let mut checked = std::time::Instant::now();
    loop {
        let ready = tty::wait(&[0, socket.as_raw_fd()], 400)?;
        if ready[1] {
            let n = socket.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            out.flush()?;
        }
        if checked.elapsed() >= Duration::from_millis(250) {
            checked = std::time::Instant::now();
            let current = tty::size();
            if size != current {
                size = current;
                write_size(&mut socket, size)?
            }
        }
        if ready[0] {
            let n = io::stdin().read(&mut buf[3..])?;
            if n == 0 {
                break;
            }
            buf[..3].copy_from_slice(&[b'D', (n >> 8) as u8, n as u8]);
            socket.write_all(&buf[..n + 3])?;
        }
    }
    Ok(())
}

struct Endpoint(PathBuf);
impl Drop for Endpoint {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn dimensions(stream: &mut impl Read) -> io::Result<tty::Size> {
    let mut b = [0; 4];
    stream.read_exact(&mut b)?;
    Ok((
        u16::from_be_bytes([b[0], b[1]]).clamp(2, 200),
        u16::from_be_bytes([b[2], b[3]]).clamp(4, 600),
    ))
}
fn serve(root: &Path, name: &str) -> Result<()> {
    ensure!(valid(name), "invalid name");
    let path = root.join(format!("{}-{name}.sock", std::process::id()));
    let listener = UnixListener::bind(&path)?;
    let _endpoint = Endpoint(path);
    let mut view = Layout::new()?;
    let mut client: Option<io::BufReader<UnixStream>> = None;
    let mut buf = [0; 32768];
    println!("ready");
    io::stdout().flush()?;
    while !view.empty() {
        let mut fds = vec![
            listener.as_raw_fd(),
            client.as_ref().map_or(-1, |s| s.get_ref().as_raw_fd()),
        ];
        fds.extend(view.fds());
        let buffered = client.as_ref().is_some_and(|s| !s.buffer().is_empty());
        let ready = tty::wait(&fds, if buffered { 0 } else { -1 })?;
        let mut update = view.read(&ready[2..], &mut buf);
        if (ready[1] || buffered)
            && let Some(socket) = client.as_mut()
        {
            let mut read = || -> Result<bool> {
                let mut op = [0];
                socket.read_exact(&mut op)?;
                match op[0] {
                    b'W' => view.resize(dimensions(socket)?),
                    b'D' => {
                        let mut len = [0; 2];
                        socket.read_exact(&mut len)?;
                        let data = buf
                            .get_mut(..u16::from_be_bytes(len) as usize)
                            .context("invalid data frame")?;
                        socket.read_exact(data)?;
                        return view.input(data);
                    }
                    _ => bail!("unexpected message"),
                }
                Ok(true)
            };
            if !read().unwrap_or(false) {
                client = None;
                view.detach();
            }
            update |= view.needs_refresh();
        }
        if ready[0] {
            let (mut socket, _) = listener.accept()?;
            socket.set_read_timeout(Some(Duration::from_secs(1)))?;
            socket.set_write_timeout(Some(Duration::from_secs(1)))?;
            let mut op = [0];
            if socket.read_exact(&mut op).is_ok() {
                match op[0] {
                    b'K' => break,
                    b'W' if client.is_none() => {
                        if let Ok(size) = dimensions(&mut socket)
                            && socket.write_all(b"+").is_ok()
                        {
                            view.resize(size);
                            client = Some(io::BufReader::new(socket));
                            update = true;
                        }
                    }
                    _ => {
                        let _ = socket.write_all(b"-");
                    }
                }
            }
        }
        if update
            && let Some(socket) = client.as_mut()
            && !view.empty()
            && view.render(socket.get_mut()).is_err()
        {
            client = None;
            view.detach();
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("create");
    let id = args.get(1).map(String::as_str);
    let root = directory(matches!(cmd, "create" | "__serve"))?;
    match cmd {
        "create" | "attach" => {
            ensure!(
                io::stdin().is_terminal() && io::stdout().is_terminal(),
                "open an interactive terminal"
            );
            ensure!(env::var_os("CRONOS_PANE").is_none(), "already in a pane");
            let socket = if cmd == "create" {
                create(id.unwrap_or("shell"))?
            } else {
                connect(&root, id.context("missing ID")?)?
            };
            attach(socket)
        }
        "list" => {
            for (id, name, _) in sessions(&root)? {
                println!("{id}\t{name}");
            }
            Ok(())
        }
        "kill" => {
            connect(&root, id.context("missing ID")?)?.write_all(b"K")?;
            Ok(())
        }
        "__serve" => serve(&root, id.context("missing name")?),
        _ => bail!("cronos create [name] | list | attach ID | kill ID"),
    }
}
