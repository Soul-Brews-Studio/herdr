#!/usr/bin/env python3
"""Preview the calendar version (Bangkok) of the Soul Brews build of herdr, or write it to SB_VERSION.

Upstream's own version stays in Cargo.toml. This one names our build:
HERDR_BUILD_CHANNEL=sb HERDR_BUILD_ID=$(cat SB_VERSION) gives "0.9.5-sb.27.1.1-alpha.2100".
It never commits, tags or publishes."""
import argparse
import os
import re
import subprocess
from datetime import datetime, timedelta, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VERSION = ROOT / "SB_VERSION"
BANGKOK = timezone(timedelta(hours=7))
SHAPE = re.compile(r"(\d{2})\.(\d+)\.(\d+)(?:-alpha\.(\d+))?")


def version_key(version):
    match = SHAPE.fullmatch(version)
    if not match:
        raise SystemExit(f"Invalid version: {version!r}")
    year, month, day, alpha = match.groups()
    return int(year), int(month), int(day), alpha is None, int(alpha or 0)


def target_version(stable):
    clock = os.getenv("SB_CALVER_NOW")
    if clock:
        now = datetime.fromisoformat(clock.replace("Z", "+00:00"))
        now = now.astimezone(BANGKOK) if now.tzinfo else now.replace(tzinfo=BANGKOK)
    else:
        now = datetime.now(BANGKOK)
    date = f"{now:%y}.{now.month}.{now.day}"
    return date if stable else f"{date}-alpha.{now.hour * 100 + now.minute}"


def newest_tag():
    """Our newest tag. Upstream's v0.9.5 and the like have a one-digit first number and do not count."""
    tags = subprocess.run(
        ["git", "tag", "--list", "v[0-9][0-9].*"],
        cwd=ROOT, capture_output=True, text=True, check=True,
    ).stdout.split()
    ours = [tag[1:] for tag in tags if SHAPE.fullmatch(tag[1:])]
    return max(ours, key=version_key, default=None)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true", help="preview only (default)")
    mode.add_argument("--apply", action="store_true", help="write SB_VERSION and stop")
    parser.add_argument("--stable", action="store_true", help="omit the alpha suffix")
    args = parser.parse_args()

    current = VERSION.read_text().strip() if VERSION.exists() else None
    newest = newest_tag()
    target = target_version(args.stable)
    print(f"current     {'v' + current if current else 'none'}  (SB_VERSION)")
    print(f"newest tag  {'v' + newest if newest else 'none'}")
    print(f"target      v{target}")
    for known in filter(None, (current, newest)):
        if version_key(target) <= version_key(known):
            raise SystemExit(f"The target is not after v{known}")
    if args.apply:
        VERSION.write_text(target + "\n")


if __name__ == "__main__":
    main()
