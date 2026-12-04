"""scripts/guard.sh for a Bolt service: past its time limit it waits while /health reports a game in play,
and recycles once none is (2026-12-04: the 12-hour limit killed a practice game mid-turn)."""

import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]

# A stand-in service: /health answers games_active from a file, and only with the right key.
FAKE = """
import http.server, sys
flag, port = sys.argv[1], int(sys.argv[2])
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.headers.get("X-Bolt-Key") != "k":
            self.send_response(401); self.end_headers(); return
        n = open(flag).read().strip()
        self.send_response(200); self.end_headers()
        self.wfile.write(('{"ok": true, "games_live": 3, "games_active": %s, "games_limit": 20}' % n).encode())
    def log_message(self, *a): pass
http.server.HTTPServer(("127.0.0.1", port), H).serve_forever()
"""


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


@pytest.mark.skipif(shutil.which("curl") is None, reason="needs curl")
def test_guard_waits_for_games_in_play_then_recycles(tmp_path):
    flag = tmp_path / "active"
    flag.write_text("1")
    fake = tmp_path / "fake.py"
    fake.write_text(FAKE)
    port = free_port()
    env = {"PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "BOLT_PORT": str(port), "BOLT_KEY": "k", "GUARD_CHECK_S": "1",
           "GUARD_HARD_S": "60"}  # fmt: skip
    cmd = ["bash", str(ROOT / "scripts/guard.sh"), "2", "500", "--", sys.executable, str(fake), str(flag), str(port)]
    p = subprocess.Popen(cmd, env=env, stderr=subprocess.PIPE, text=True)
    try:
        time.sleep(6)  # well past the 2 s limit: still running, one game in play
        assert p.poll() is None
        flag.write_text("0")
        assert p.wait(timeout=15) == 124
        err = p.stderr.read()
        assert "1 game(s) in play; waiting" in err and "killed" in err
    finally:
        p.kill()


def test_guard_without_a_service_port_keeps_the_plain_limit(tmp_path):
    env = {"PATH": "/usr/bin:/bin:/usr/sbin:/sbin"}
    p = subprocess.run(["bash", str(ROOT / "scripts/guard.sh"), "1", "500", "--", "sleep", "30"], env=env,
                       capture_output=True, text=True, timeout=20)  # fmt: skip
    assert p.returncode == 124
