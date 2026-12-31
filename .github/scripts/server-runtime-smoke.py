"""Exercise loopback startup, authenticated ingress and process shutdown."""

import http.client
import json
import select
import signal
import sqlite3
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory


def check_ingress(connection, token, duplicate):
    event = {"request_id": "backup-1-update-1", "correlation": "backup-1",
             "kind": "progress", "progress": 60}

    def submit(body, credential):
        headers = {"Content-Type": "application/json"}
        if credential is not None:
            headers["Authorization"] = f"Bearer {credential}"
        connection.request("POST", "/v1/events", json.dumps(body), headers)
        response = connection.getresponse()
        return response.status, json.loads(response.read())

    assert submit(event, None)[0] == 401
    assert submit(event, "f" * 64)[0] == 401
    assert submit({**event, "target": "other"}, token)[0] == 422
    assert submit({**event, "correlation": "x" * 4096}, token)[0] == 413
    assert submit(event, token) == (
        200 if duplicate else 201, {"revision": 1, "duplicate": duplicate}
    )
    assert submit(event, token) == (200, {"revision": 1, "duplicate": True})
    assert submit({**event, "progress": 61}, token)[0] == 409


def run_server(command, stop_signal, token, duplicate=False):
    with subprocess.Popen(command, stderr=subprocess.PIPE, text=True) as server:
        try:
            assert select.select([server.stderr], [], [], 8)[0], "server did not start"
            startup = server.stderr.readline().strip()
            prefix = "notify-light-server listening on 127.0.0.1:"
            assert startup.startswith(prefix), startup
            port = int(startup.removeprefix(prefix))
            connection = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
            try:
                connection.request("GET", "/healthz")
                response = connection.getresponse()
                assert response.status == 200, response.status
                assert response.getheader("content-type") == "application/json"
                assert json.loads(response.read()) == {"status": "ok"}
                connection.request("POST", "/healthz")
                response = connection.getresponse()
                assert response.status == 405, response.status
                response.read()
                check_ingress(connection, token, duplicate)
            finally:
                connection.close()
            server.send_signal(stop_signal)
            assert server.wait(timeout=7) == 0, server.stderr.read()
        finally:
            if server.poll() is None:
                server.kill()


def main(binary):
    with TemporaryDirectory(prefix="notify-light-server-") as root:
        root = Path(root)
        config = root / "server.toml"
        database = root / "events.sqlite"
        command = [binary, "--config", str(config)]

        def write_config(listen, path=database):
            config.write_text(f'listen = "{listen}"\ndatabase = {json.dumps(str(path))}\n')

        write_config("0.0.0.0:0")
        result = subprocess.run(command, capture_output=True, text=True, timeout=8)
        assert result.returncode == 3 and "loopback" in result.stderr, result
        assert not database.exists()

        foreign = root / "foreign.sqlite"
        with sqlite3.connect(foreign) as connection:
            connection.execute("CREATE TABLE unrelated (id INTEGER)")
        write_config("127.0.0.1:0", foreign)
        result = subprocess.run(command, capture_output=True, text=True, timeout=8)
        assert result.returncode == 1 and "cannot open database" in result.stderr, result
        assert "listening on" not in result.stderr

        write_config("127.0.0.1:0")
        token = "a" * 64
        token_file = root / "producer.token"
        token_file.write_text(token + "\n")
        with config.open("a") as stream:
            stream.write('\n[[producers]]\nsource = "backup"\ntarget = "ring"\npriority = 10\n')
            stream.write(f'token_file = {json.dumps(str(token_file))}\n')
        token_file.chmod(0o644)
        result = subprocess.run(command, capture_output=True, text=True, timeout=8)
        assert result.returncode == 1 and "private regular file" in result.stderr, result
        assert not database.exists()
        token_file.chmod(0o600)

        run_server(command, signal.SIGTERM, token)
        assert database.is_file()
        run_server(command, signal.SIGINT, token, duplicate=True)
        with sqlite3.connect(database) as connection:
            rows = connection.execute(
                "SELECT source, target, priority, progress FROM event_updates"
            ).fetchall()
            assert rows == [("backup", "ring", 10, 60.0)], rows
        print("Server startup, health, database reopen and shutdown passed.")
        print("Authenticated ingress, producer scope and durable retry passed.")


if __name__ == "__main__":
    main(sys.argv[1])
