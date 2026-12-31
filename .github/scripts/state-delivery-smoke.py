"""Verify enrollment, long-poll state and foreground agent recovery on loopback."""

import concurrent.futures
import http.client
import json
import select
import signal
import subprocess
import sys
import time
from pathlib import Path
from tempfile import TemporaryDirectory


def line(pipe):
    assert select.select([pipe], [], [], 10)[0], "process output timeout"
    return pipe.readline().decode().strip()


def stop(process, force=False):
    if process.poll() is None:
        process.kill() if force else process.send_signal(signal.SIGTERM)
        try:
            process.wait(timeout=32 if not force else 5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)
            raise


def main(server_bin, agent_bin):
    with TemporaryDirectory() as temp:
        root = Path(temp)
        for name, char in (("write", "a"), ("other", "b"), ("read", "c")):
            path = root / f"{name}.token"
            path.write_text(char * 64)
            path.chmod(0o600)

        config = root / "server.toml"
        port = 0

        def start(device_token="read"):
            config.write_text(f'''
listen = "127.0.0.1:{port}"
database = "{root / 'state.sqlite'}"
[[producers]]
source = "backup"
target = "ring"
priority = 1
token_file = "{root / 'write.token'}"
[[producers]]
source = "other"
target = "other"
priority = 0
token_file = "{root / 'other.token'}"
[[devices]]
target = "ring"
token_file = "{root / (device_token + '.token')}"
''')
            process = subprocess.Popen([server_bin, "-c", str(config)], stderr=subprocess.PIPE, bufsize=0)
            return process

        def request(method, path, token, *, body=None, tag=None):
            headers = {"Authorization": f"Bearer {token * 64}"}
            if tag:
                headers["If-None-Match"] = tag
            if body:
                headers["Content-Type"] = "application/json"
                body = json.dumps(body)
            conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
            try:
                conn.request(method, path, body, headers)
                response = conn.getresponse()
                raw = response.read()
                return response.status, response.getheader("ETag"), json.loads(raw) if raw else None
            finally:
                conn.close()

        def send(request_id, percent, token="a", **extra):
            body = {
                "request_id": request_id, "correlation": "work", "kind": "progress",
                "progress": percent, **extra,
            }
            for _ in range(20):
                status = request("POST", "/v1/events", token, body=body)[0]
                if status != 503:
                    return status
                time.sleep(0.05)
            raise AssertionError("storage remained busy")

        rejected = start("write")
        try:
            assert "tokens must be unique" in line(rejected.stderr)
            assert rejected.wait(timeout=3) != 0
        finally:
            stop(rejected, force=True)

        server = start()
        agent = None
        try:
            port = int(line(server.stderr).rsplit(":", 1)[-1])
            assert request("GET", "/v1/state", "a")[0] == 401
            assert send("invalid", 5, token="c") == 401
            status, idle_tag, body = request("GET", "/v1/state", "c")
            assert (status, body) == (200, {"kind": "idle"})
            assert send("unrelated", 99, token="b") == 201
            assert request("GET", "/v1/state", "c")[2] == {"kind": "idle"}

            with concurrent.futures.ThreadPoolExecutor(max_workers=1) as executor:
                waiting = executor.submit(request, "GET", "/v1/state", "c", tag=idle_tag)
                try:
                    waiting.result(timeout=0.1)
                except concurrent.futures.TimeoutError:
                    pass
                else:
                    raise AssertionError("conditional request returned without a change")
                assert send("unrelated-while-waiting", 49, token="b") == 201
                assert send("unrelated-while-waiting", 49, token="b") == 200
                assert not waiting.done()
                assert send("expiring", 60, expires_at=int(time.time()) + 3) == 201
                status, progress_tag, body = waiting.result(timeout=5)
                assert (status, body) == (200, {"kind": "progress", "percent": 60.0})
                # Expiry wakes a held request without an incoming event.
                status, _, body = request("GET", "/v1/state", "c", tag=progress_tag)
                assert (status, body) == (200, {"kind": "idle"})

            assert send("durable", 70) == 201
            agent = subprocess.Popen([
                agent_bin, "agent", "--server", f"127.0.0.1:{port}",
                "--token-file", str(root / "read.token"),
            ], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, bufsize=0)
            assert "following" in line(agent.stdout)
            assert "70.00%" in line(agent.stdout)
            stop(server, force=True)
            server = start()
            assert line(server.stderr).endswith(f":{port}")
            # Change the desired frame after reconnect. A needless replay of
            # 70% would be the next observed line and fail this assertion.
            assert send("after-reconnect", 80) == 201
            assert "80.00%" in line(agent.stdout)
            agent.send_signal(signal.SIGTERM)
            # Wake the outstanding request so shutdown need not wait 25s.
            assert send("cleanup", 90) == 201
            assert agent.wait(timeout=6) == 0
        finally:
            stop(server, force=True)
            if agent is not None:
                stop(agent, force=True)
    print("Device enrollment, role isolation, expiry, agent recovery and shutdown passed.")


if __name__ == "__main__":
    main(*sys.argv[1:])
