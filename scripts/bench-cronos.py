"""Compare direct CLI list latency against a warm, isolated original daemon."""
import sys, time, subprocess as sp, statistics, tempfile
from pathlib import Path
old=Path(sys.argv[1])/"build"
new=Path("target/release/cronos").resolve()
with tempfile.TemporaryDirectory() as home:
    sock=Path(home)/"old.sock"
    env={"PATH":"/usr/bin:/bin","MUX_SOCK":str(sock),"XDG_RUNTIME_DIR":home,"SHELL":"/bin/sh","HOME":home}
    (Path(home)/"raiden-cronos").mkdir(mode=0o700)
    daemon=sp.Popen([old/"muxd","-f"],env=env,stderr=sp.DEVNULL)
    try:
        for i in range(100):
            if sock.is_socket():break
            time.sleep(.01)
        assert sock.is_socket()
        samples=[[],[]]
        for n in range(110):
            for k in (n%2,1-n%2):
                start=time.perf_counter_ns()
                sp.check_output([[old/"mux",new][k],"list"],env=env)
                if n>=10:samples[k].append((time.perf_counter_ns()-start)/1000000)
        for v,s in zip(["original","rust"],samples):print(v,"100 list median ms",round(statistics.median(s),3),"p95",round(sorted(s)[94],3))
    finally:
        daemon.terminate()
        daemon.wait(timeout=5)
