import os
import subprocess
from pathlib import Path

PROJECT = Path(__file__).resolve().parent.parent
TOOL_FOLDER = PROJECT / "tools" / "sign"
TOOL = TOOL_FOLDER / "target" / "release" / f"arc-sign{'.exe' if os.name == 'nt' else ''}"
PUBLIC_KEY = PROJECT / "assets" / "update" / "arc-updates.pub"
TEST_KEYS = PROJECT / "target" / "test-update-keys"


def run(*words):
    if not TOOL.exists():
        subprocess.run(["cargo", "build", "--release", "--locked", "--quiet"], cwd=TOOL_FOLDER, check=True)
    done = subprocess.run([str(TOOL), *map(str, words)], capture_output=True, text=True)
    if done.returncode:
        raise SystemExit(done.stderr.strip())
    return done.stdout.strip()


def sign(private_key, file):
    run("sign", private_key, file)
    return Path(f"{file}.sig")


def verify(public_key, file):
    run("verify", public_key, file)


def test_key(name="test"):
    private, public = TEST_KEYS / f"{name}.key", TEST_KEYS / f"{name}.pub"
    if not private.exists():
        TEST_KEYS.mkdir(parents=True, exist_ok=True)
        run("keygen", private, public)
    return private, public.read_text().strip()
