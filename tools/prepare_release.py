import json
import re
import subprocess
import sys
from datetime import date
from pathlib import Path

PROJECT = Path(__file__).resolve().parent.parent
REPOSITORY = "Muhammad-Owais-Warsi/arc"
OWNER = "Muhammad-Owais-Warsi"
SECTIONS = ("new", "better", "fixed")
KINDS = {"new": "new", "added": "new", "better": "better", "improved": "better", "fixed": "fixed"}
NOTES_HEADING = re.compile(r"^\s*release notes\s*:?\s*$", re.IGNORECASE | re.MULTILINE)
NOTE_LINE = re.compile(r"^\s*[-*]\s*(new|added|better|improved|fixed)\s*:\s*(.+?)\s*$", re.IGNORECASE)
NOTHING = re.compile(r"^\s*[-*]\s*n/?a\b", re.IGNORECASE)
HIDDEN = re.compile(r"<!--.*?-->", re.DOTALL)


def gh(*arguments):
    result = subprocess.run(["gh", *arguments], capture_output=True, text=True, encoding="utf-8", check=True)
    return result.stdout


def read_json(name):
    return json.loads((PROJECT / name).read_text(encoding="utf-8"))


def write_json(name, value):
    (PROJECT / name).write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def pull_request_notes(body):
    text = HIDDEN.sub("", body or "")
    heading = NOTES_HEADING.search(text)
    if not heading:
        return None
    notes, says_nothing = [], False
    for line in text[heading.end():].splitlines():
        if match := NOTE_LINE.match(line):
            notes.append((KINDS[match.group(1).lower()], match.group(2)))
        elif NOTHING.match(line):
            says_nothing = True
    if notes:
        return notes
    return [] if says_nothing else None


def credited(note, number, login):
    if login == OWNER:
        return f"{note} (#{number})"
    return f"{note} (#{number}, thanks @{login})"


def is_person(login):
    return not login.endswith("[bot]") and login != "app/dependabot"


def last_release_time():
    return gh("api", f"repos/{REPOSITORY}/releases/latest", "--jq", ".published_at").strip()


def merged_since(moment):
    found = gh(
        "pr", "list", "--repo", REPOSITORY, "--state", "merged", "--base", "master", "--limit", "200",
        "--search", f"merged:>{moment}", "--json", "number,title,body,author,url",
    )
    return sorted(json.loads(found), key=lambda pull: pull["number"])


def gather(pulls, notes):
    missing, thanks = [], []
    for pull in pulls:
        login = pull["author"]["login"]
        found = pull_request_notes(pull["body"])
        if found is None:
            missing.append(pull)
            continue
        for section, note in found:
            notes[section].append(credited(note, pull["number"], login))
        if found and login != OWNER and is_person(login) and login not in thanks:
            thanks.append(login)
    return missing, thanks


def bump(version):
    cargo = PROJECT / "Cargo.toml"
    text = cargo.read_text(encoding="utf-8")
    cargo.write_text(re.sub(r'(?m)^version = "[^"]+"', f'version = "{version}"', text, count=1), encoding="utf-8")
    lock = PROJECT / "Cargo.lock"
    text = lock.read_text(encoding="utf-8")
    lock.write_text(re.sub(r'(name = "arc"\nversion = )"[^"]+"', rf'\1"{version}"', text, count=1), encoding="utf-8")


def show(release):
    print(f"Arc {release['version']}, {release['date']}")
    for section in SECTIONS:
        for note in release[section]:
            print(f"  {section}: {note}")
    if release["thanks"]:
        print("  thanks: " + ", ".join(f"@{login}" for login in release["thanks"]))


def main(version, dry_run):
    releases = read_json("releases.json")
    if releases[0]["version"] == version:
        sys.exit(f"releases.json already has {version}")
    unreleased = read_json("unreleased.json")
    notes = {section: list(unreleased.get(section, [])) for section in SECTIONS}
    missing, thanks = gather(merged_since(last_release_time()), notes)
    if missing:
        print("These merged pull requests have no release notes. Add a line or N/A to each, then run this again:")
        for pull in missing:
            print(f"  #{pull['number']} {pull['title']} by @{pull['author']['login']}  {pull['url']}")
        sys.exit(1)
    if not any(notes.values()):
        sys.exit("Nothing to release: unreleased.json and the merged pull requests have no notes")
    release = {"version": version, "date": date.today().isoformat()}
    release.update({section: notes[section] for section in SECTIONS if notes[section]})
    release["thanks"] = thanks
    show({**{section: [] for section in SECTIONS}, **release})
    if dry_run:
        print("Dry run: nothing written")
        return
    if not release["thanks"]:
        del release["thanks"]
    write_json("releases.json", [release, *releases])
    write_json("unreleased.json", {section: [] for section in SECTIONS})
    bump(version)
    print("Written releases.json, unreleased.json, Cargo.toml and Cargo.lock. Read the notes, then commit and run release.yml.")


if __name__ == "__main__":
    arguments = [argument for argument in sys.argv[1:] if not argument.startswith("--")]
    if len(arguments) != 1:
        sys.exit("Usage: python tools/prepare_release.py <version> [--dry-run]")
    main(arguments[0], "--dry-run" in sys.argv)
