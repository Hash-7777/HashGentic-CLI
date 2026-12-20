"""Exercise keyboard input and tracker opt-in in a native Windows terminal."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
import time

import pyte
from winpty import PtyProcess


class PausedModel(BaseHTTPRequestHandler):
    """Hold the first reply open until the redirected request arrives."""

    def log_message(self, *args):
        pass

    def do_GET(self):
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b'{"default_generation_settings":{"n_ctx":32768}}')

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.requests.append(body["messages"])
        if len(self.server.requests) == 1:
            self.server.release.wait(30)
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        self.wfile.write(b'data: {"choices":[{"index":0,"delta":{"content":"Direction applied"}}]}\n\ndata: [DONE]\n\n')


def check(binary: Path, columns: int, server: ThreadingHTTPServer) -> None:
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder).resolve()
        project = root / "Film Studio"
        project.mkdir()
        tracker = project / "HashGentic tracker.md"
        env = dict(os.environ, HASHGENTIC_HOME=str(root / "state"))
        child = PtyProcess.spawn(
            [str(binary), "--full-screen", "--model", f"local-{server.server_port}/fixture-32b"],
            cwd=folder, env=env, dimensions=(32, columns),
        )
        screen = pyte.Screen(columns, 32)
        stream = pyte.Stream(screen)
        frame = ""

        def consume():
            nonlocal frame
            try:
                while data := child.read(4096):
                    stream.feed(data)
                    frame = "\n".join(screen.display)
            except (EOFError, OSError):
                pass

        def wait_for(condition, step):
            deadline = time.monotonic() + 15
            while not condition():
                if time.monotonic() >= deadline:
                    raise RuntimeError(f"{step} timed out at {columns} columns")
                time.sleep(0.05)

        reader = threading.Thread(target=consume, daemon=True)
        reader.start()
        try:
            wait_for(lambda: "HashGentic" in frame, "startup")
            child.write(f'/project "{project}"\r')
            wait_for(lambda: "folder available" in frame, "project selection")
            if tracker.exists():
                raise RuntimeError("Selecting a project created a tracker")
            if os.name == "nt":
                marker = project / "shell result.txt"
                child.write('!echo ready>"shell result.txt"\r')
                wait_for(lambda: marker.exists() and marker.read_text().strip() == "ready", "sandbox command")
            child.write("/tracker\r")
            wait_for(tracker.is_file, "tracker creation")
            child.write("/new\r")
            wait_for(lambda: "new conversation" in frame, "chat reset")
            child.write("Start a long reply\r")
            wait_for(lambda: len(server.requests) == 1, "first model request")
            child.write("remove-this-message\r")
            wait_for(lambda: "ctrl+x" in frame, "queue controls")
            child.write("\x18")
            wait_for(lambda: "Canceled message" in frame, "queue cancellation")
            child.write("use-new-direction")
            wait_for(lambda: "use-new-direction" in frame, "direction typed")
            child.write("\x13")
            wait_for(lambda: "Direction applied" in frame and "what next?" in frame, "redirect")
            if len(server.requests) != 2 or "use-new-direction" not in server.requests[-1][-1]["content"]:
                raise RuntimeError("Direction did not reach the next request")
            if "remove-this-message" in json.dumps(server.requests):
                raise RuntimeError("Canceled message reached the model")
            child.write("/quit\r")
            wait_for(lambda: not child.isalive(), "shutdown")
            if child.exitstatus != 0:
                raise RuntimeError(f"Unexpected exit status {child.exitstatus}")
        finally:
            child.close(force=True)
            reader.join(timeout=2)
    print(f"Windows terminal passed at {columns} columns")


if __name__ == "__main__":
    for width in (110, 38):
        with ThreadingHTTPServer(("127.0.0.1", 0), PausedModel) as model:
            model.requests = []
            model.release = threading.Event()
            thread = threading.Thread(target=model.serve_forever, daemon=True)
            thread.start()
            try:
                check(Path(sys.argv[1]).resolve(), width, model)
            finally:
                model.release.set()
                model.shutdown()
                thread.join(timeout=2)
