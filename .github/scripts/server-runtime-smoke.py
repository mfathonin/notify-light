"""Exercise startup, loopback health, database reopen and process shutdown."""

import http.client
import json
import select
import signal
import sqlite3
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory


def run_server(command, stop_signal):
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
        run_server(command, signal.SIGTERM)
        assert database.is_file()
        run_server(command, signal.SIGINT)
        print("Server startup, health, database reopen and shutdown passed.")


if __name__ == "__main__":
    main(sys.argv[1])
