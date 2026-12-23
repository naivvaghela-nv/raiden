"""Measure two-pane round trips, with five warmups and 30 samples per binary."""
import sys, os, time, subprocess as sp, statistics, tempfile, fcntl, termios, struct, pty, select
from pathlib import Path
old=Path(sys.argv[1])/"build"
new=Path("target/release/cronos").resolve()
with tempfile.TemporaryDirectory() as home:
    sock=Path(home)/"old.sock"
    env={"PATH":"/usr/bin:/bin","MUX_SOCK":str(sock),"XDG_RUNTIME_DIR":home,"SHELL":"/bin/sh","HOME":home,"PS1":"$ ","TERM":"xterm-256color"}
    daemon=sp.Popen([old/"muxd","-f"],env=env,stderr=sp.DEVNULL)
    try:
        for i in range(100):
            if sock.is_socket():break
            time.sleep(.01)
        assert sock.is_socket()
        for binary in (old/"mux",new):
            fd,slave=pty.openpty()
            fcntl.ioctl(slave,termios.TIOCSWINSZ,struct.pack("HHHH",40,140,0,0))
            proc=sp.Popen([binary,"create","bench"],env=env,stdin=slave,stdout=slave,stderr=slave)
            os.close(slave)
            def drain():
                while select.select([fd],[],[],.025)[0]:
                    os.read(fd,65536)
            try:
                time.sleep(.15)
                drain()
                os.write(fd,b"\x02|")
                time.sleep(.25)
                drain()
                os.write(fd,b"stty -echo\r")
                time.sleep(.1)
                drain()
                times=[]
                volume=[]
                for i in range(35):
                    stamp=time.perf_counter_ns()
                    os.write(fd,("echo bench$((400+%d))\r"%i).encode())
                    data=b""
                    target=("bench%d"%(400+i)).encode()
                    while target not in data:
                        assert select.select([fd],[],[],2)[0] and len(data)<1000000, "response timeout"
                        data+=os.read(fd,65536)
                    ms=(time.perf_counter_ns()-stamp)/1e6
                    if i>=5:
                        times.append(ms)
                        volume.append(len(data))
                    drain()
                print(binary.name, "split prompt median ms",round(statistics.median(times),3),"median bytes to first result",statistics.median(volume))
            finally:
                os.write(fd,b"\x02k")
                proc.wait(timeout=4)
                os.close(fd)
    finally:
        daemon.terminate()
        daemon.wait(timeout=5)
