import subprocess
import sys

SECONDS = 20


def main(program):
    running = subprocess.Popen([program], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    try:
        output, _ = running.communicate(timeout=SECONDS)
    except subprocess.TimeoutExpired:
        running.kill()
        print(f"Arc stayed open for {SECONDS} seconds")
        return
    print(output.decode(errors="replace"))
    sys.exit(f"Arc closed by itself with code {running.returncode}")


if __name__ == "__main__":
    main(sys.argv[1])
