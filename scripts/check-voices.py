"""Exercise each narrator from a clean directory with optional external packs."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import wave


def check(binary: Path, packs=None) -> None:
    binary = binary.resolve()
    env = {k: v for k, v in os.environ.items() if not k.startswith("HASHGENTIC_")}
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        env["HASHGENTIC_HOME"] = str(root / "empty")
        if packs is not None:
            env["HASHGENTIC_VOICE_ROOT"] = str(Path(packs).resolve())
        for code, words in [("en-us", "Hello."), ("en-gb", "Hello."), ("es-es", "Hola."), ("it-it", "Ciao.")]:
            (root / "script.txt").write_text(words, encoding="utf-8")
            output = root / f"{code}.wav"
            subprocess.run([str(binary), "--voice", code, "--voice-sample", "script.txt",
                            "--voice-output", output.name], cwd=root, env=env, check=True, timeout=120)
            with wave.open(str(output)) as wav:
                if wav.getparams()[:3] != (2, 3, 48000) or not any(wav.readframes(wav.getnframes())):
                    raise ValueError(f"Invalid {code} narration")


if __name__ == "__main__":
    check(Path(sys.argv[1]), *sys.argv[2:])
