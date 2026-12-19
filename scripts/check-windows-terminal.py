"""Exercise keyboard input and tracker opt-in in a native Windows terminal."""
import os
from pathlib import Path
import sys
import tempfile
import threading
import time

import pyte
from winpty import PtyProcess


def check(binary: Path, columns: int) -> None:
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder).resolve()
        project = root / "Film Studio"
        project.mkdir()
        tracker = project / "HashGentic tracker.md"
        env = dict(os.environ, HASHGENTIC_HOME=str(root / "state"))
        child = PtyProcess.spawn(
            [str(binary), "--full-screen", "--model", "offline"],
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
        check(Path(sys.argv[1]).resolve(), width)
