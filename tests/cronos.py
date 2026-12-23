"""Exercise only private test PTYs and an isolated runtime directory."""
import fcntl
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import tempfile
import termios
import time

binary = Path("target/release/cronos").resolve()
root = tempfile.TemporaryDirectory()
env = dict(PATH="/usr/bin:/bin", HOME=root.name, SHELL="/bin/sh",
           XDG_RUNTIME_DIR=root.name, TERM="xterm-256color", PS1="$ ")
if os.getenv("TEST_NU"):
    env.update(PATH=os.environ["PATH"], HOME=os.environ["HOME"],
               RAIDEN_EXE=str(binary.parent/"raiden"), RAIDEN_CONFIG_DIR=root.name)
    subprocess.run([env["RAIDEN_EXE"], "init"], env=env, capture_output=True, check=True)


def run(*args):
    return subprocess.check_output([binary, *args], env=env, timeout=5)


def start(*args):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 26, 92, 0, 0))
    proc = subprocess.Popen([binary, *args], env=env, stdin=slave, stdout=slave,
                            stderr=slave, close_fds=True)
    os.close(slave)
    return master, proc


def expect(data):
    output = b""
    deadline = time.monotonic()+5
    while time.monotonic() < deadline:
        if select.select([fd], [], [], .15)[0]:
            try:
                output += os.read(fd, 65536)
            except OSError as e:
                raise AssertionError((proc.poll(),output[-400:])) from e
            if data in output:
                return
    raise AssertionError((data, output[-220:]))


def send(data):
    os.write(fd, data)


def close():
    send(b"\x02d")
    assert proc.wait(timeout=3) == 0
    os.close(fd)


assert run("list") == b""
fd, proc = start("create", "demo")
try:
    expect(b"\x1b[?1049h")
    time.sleep(.35)
    send(b"echo alpha-1\r")
    expect(b"alpha-1")
    send(b"\x02|")
    expect("│".encode())
    time.sleep(.35)
    send(b"echo beta-2\r")
    expect(b"beta-2")
    send(b"\x02p\x02z")
    expect(b"alpha-1")
    send(b"\x02z")
    expect(b"beta-2")
    send(b"\x02o\x02x\x02-")
    expect("─".encode())
    time.sleep(.35)
    send(b"echo gamma-3\r")
    expect(b"gamma-3")
    close()
    sid, name = run("list").decode().strip().split()
    assert name == "demo"
    fd, proc = start("attach", sid)
    expect(b"gamma-3")
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 35, 115, 0, 0))
    time.sleep(.5)
    send(b"\x02[\x02]\x02x")
    expect(b"alpha-1")
    if not os.getenv("TEST_NU"):
        send(b"sleep .2 && echo STILL_$((6*7))\r")
        close()
        time.sleep(.4)
        fd, proc = start("attach", name)
        expect(b"STILL_42")
    send(b"\x02k")
    assert proc.wait(timeout=3) == 0
    os.close(fd)
    time.sleep(.1)
    assert run("list") == b""
    print("Cronos PTY, layouts, zoom, scroll, detach and reattach passed")
finally:
    for line in run("list").splitlines():
        run("kill", line.split()[0])
    root.cleanup()
