#!/usr/bin/env python3
"""Builds SuperJam and installs it as a Mac app, the same way SuperBrick installs.

    python3 tools/install.py            optimised build, /Applications/SuperJam.app,
                                        `superjam` and `sj` commands in ~/.local/bin
    python3 tools/install.py --plugin   also build the opencode plugin and add it to
                                        ~/.config/opencode/opencode.jsonc (a backup is kept)
    python3 tools/install.py --dev      a quicker debug build instead of an optimised one
    python3 tools/install.py --no-build use what is already in target/
    python3 tools/install.py --dir dist put SuperJam.app somewhere else (Finder is not told)

The app holds the window (`superjam`), the agent's command line (`sj`) and the
Faust compiler (Contents/Resources/faust), so it runs without this repository.
The drum kit, grooves and bass samples live in ~/Library/Application Support/superjam;
`sj check` says what is missing. A project is a folder named `<name>.sj`; the app
declares that as a package, so Finder shows each project as one file.
"""
import argparse
import ctypes
import os
import plistlib
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MARK = "# SuperJam launcher"
LSREGISTER = ("/System/Library/Frameworks/CoreServices.framework/Frameworks/"
              "LaunchServices.framework/Support/lsregister")
FAUST_FILES = ["compile.mjs", "package.json", "package-lock.json"]
FAUST_DIRS = ["libs", "node_modules"]


def version():
    for line in (ROOT / "Cargo.toml").read_text().splitlines():
        if line.strip().startswith("version") and "=" in line:
            return line.split("=", 1)[1].strip().strip('"')
    return "0.1.0"


def run(cmd, cwd=ROOT):
    print("+", " ".join(str(c) for c in cmd))
    subprocess.run(cmd, cwd=cwd, check=True)


def node_path():
    found = shutil.which("node")
    for p in [found, "/opt/homebrew/bin/node", "/usr/local/bin/node"]:
        if p and Path(p).exists():
            return str(Path(p).resolve())
    return None


def faust_ready():
    faust = ROOT / "tools" / "faust"
    if not (faust / "node_modules" / "@grame" / "faustwasm").exists():
        run(["npm", "ci" if (faust / "package-lock.json").exists() else "install"], cwd=faust)
    if not (faust / "libs").exists() or not any((faust / "libs").glob("*.lib")):
        run(["node", "compile.mjs", "libs", "libs"], cwd=faust)
    return faust


def info_plist(v, node):
    info = {
        "CFBundleName": "SuperJam",
        "CFBundleDisplayName": "SuperJam",
        "CFBundleIdentifier": "app.superjam.SuperJam",
        "CFBundleExecutable": "superjam",
        "CFBundleIconFile": "SuperJam",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": v,
        "CFBundleVersion": v,
        "LSMinimumSystemVersion": "12.0",
        "LSApplicationCategoryType": "public.app-category.music",
        "NSHighResolutionCapable": True,
        "NSSupportsAutomaticGraphicsSwitching": True,
        "NSMicrophoneUsageDescription": "SuperJam listens to your guitar or microphone so it can keep what you play.",
        "CFBundleDocumentTypes": [
            {
                "CFBundleTypeName": "SuperJam Project",
                "CFBundleTypeRole": "Editor",
                "LSHandlerRank": "Owner",
                "LSTypeIsPackage": True,
                "LSItemContentTypes": ["app.superjam.project"],
                "CFBundleTypeIconFile": "SuperJam",
            }
        ],
        "UTExportedTypeDeclarations": [
            {
                "UTTypeIdentifier": "app.superjam.project",
                "UTTypeDescription": "SuperJam Project",
                "UTTypeConformsTo": ["com.apple.package", "public.composite-content"],
                "UTTypeIconFile": "SuperJam",
                "UTTypeTagSpecification": {"public.filename-extension": ["sj"]},
            }
        ],
    }
    if node:
        # Finder starts apps with a bare PATH: tell the Faust compiler where Node is.
        info["LSEnvironment"] = {"SJ_NODE": node}
    return info


def tidy_target(remove_release):
    """Keeps the build folder from growing without end: the release build is only needed while installing, and
    cargo keeps every older test, program and example binary in target/debug/deps and examples after the code changes (one per
    change, 25-45 MB each). The newest binary of each name stays; cargo rebuilds any it still wants."""
    freed = 0
    release = ROOT / "target" / "release"
    if remove_release and release.is_dir():
        freed += sum(f.stat().st_size for f in release.rglob("*") if f.is_file() and not f.is_symlink())
        shutil.rmtree(release, ignore_errors=True)
    for deps in (ROOT / "target" / "debug" / "deps", ROOT / "target" / "debug" / "examples"):
        freed += tidy_binaries(deps)
    if freed:
        print(f"freed {freed / 2**30:.1f} GB of build files")


def tidy_binaries(deps):
    """Removes all but the newest executable of each name in one build folder. Returns the bytes freed."""
    freed = 0
    newest = {}
    if deps.is_dir():
        for f in deps.iterdir():
            name, _, h = f.name.rpartition("-")
            if not name or len(h) != 16 or "." in h or not f.is_file() or not os.access(f, os.X_OK):
                continue
            newest.setdefault(name, []).append(f)
        for name, fs in newest.items():
            fs.sort(key=lambda f: f.stat().st_mtime, reverse=True)
            for old in fs[1:]:
                try:
                    size = old.stat().st_size
                    old.unlink()
                    freed += size
                except OSError:
                    pass
    return freed


def build_app(bins, folder, register):
    """Assemble SuperJam.app in a temporary folder beside the target, then swap it into place."""
    icns = ROOT / "app" / "assets" / "SuperJam.icns"
    if not icns.exists():
        run([sys.executable, str(ROOT / "tools" / "icon.py")])
    faust = faust_ready()
    folder.mkdir(parents=True, exist_ok=True)
    target = folder / "SuperJam.app"
    staging = Path(tempfile.mkdtemp(prefix=".SuperJam-", dir=folder)) / "SuperJam.app"
    contents = staging / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources" / "faust").mkdir(parents=True)
    for name in ("superjam", "sj"):
        shutil.copy2(bins / name, contents / "MacOS" / name)
    shutil.copy2(icns, contents / "Resources" / "SuperJam.icns")
    for name in FAUST_FILES:
        if (faust / name).exists():
            shutil.copy2(faust / name, contents / "Resources" / "faust" / name)
    for name in FAUST_DIRS:
        shutil.copytree(faust / name, contents / "Resources" / "faust" / name, symlinks=True)
    # The built-in kits (assets/kits/<id>/kit.json and its WAVs), found at Contents/Resources/kits.
    if (ROOT / "assets" / "kits").is_dir():
        shutil.copytree(ROOT / "assets" / "kits", contents / "Resources" / "kits")
    # The `superjam` Python package for song scripts (`sj run`, `sj package`), found at Contents/Resources/python.
    shutil.copytree(ROOT / "python" / "superjam", contents / "Resources" / "python" / "superjam",
                    ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
    # The agent skills (skills/<name>/SKILL.md) ship with the app, so an agent never reads about tools that the
    # installed SuperJam does not have yet; `link_skills` points ~/.claude/skills at these copies.
    if (ROOT / "skills").is_dir():
        shutil.copytree(ROOT / "skills", contents / "Resources" / "skills",
                        ignore=shutil.ignore_patterns("__pycache__", "*.pyc", ".DS_Store"))
    with open(contents / "Info.plist", "wb") as f:
        plistlib.dump(info_plist(version(), node_path()), f)
    # An ad hoc signature: enough for the Mac to remember the microphone permission for this app.
    run(["codesign", "--force", "--deep", "--sign", "-", str(staging)])
    swap_into_place(staging, target)
    shutil.rmtree(staging.parent, ignore_errors=True)
    if register and os.path.exists(LSREGISTER):
        subprocess.run([LSREGISTER, "-f", str(target)], check=False)
    return target


def link_skills(app):
    """Points ~/.claude/skills/<name> (read by Claude Code and opencode) at the installed app's copy of each skill.
    A link is replaced; a real folder of that name is left alone and named."""
    home = Path.home() / ".claude" / "skills"
    for skill in sorted((app / "Contents" / "Resources" / "skills").glob("*/SKILL.md")):
        src = skill.parent
        link = home / src.name
        if link.exists() and not link.is_symlink():
            print(f"left {link} alone: it is a folder, not a link to SuperJam's skill")
            continue
        home.mkdir(parents=True, exist_ok=True)
        tmp = home / f".{src.name}.new"
        if tmp.is_symlink() or tmp.exists():
            tmp.unlink()
        tmp.symlink_to(src)
        os.replace(tmp, link)
        print(f"linked {link} -> {src}")


def swap_into_place(staging, target):
    """Puts the new app at `target` in one step, so whatever starts SuperJam during the install finds
    the old app or the new one, never neither. Programs already running keep their old files; a running
    `sj mcp` switches itself to the new one between two requests (crates/sj/src/handoff.rs)."""
    if target.exists():
        try:
            libc = ctypes.CDLL(None, use_errno=True)
            rename_swap = 0x2  # renamex_np's RENAME_SWAP: the two names trade places atomically
            if libc.renamex_np(os.fsencode(staging), os.fsencode(target), rename_swap) == 0:
                return  # `staging` now holds the old app, which the caller removes
        except (OSError, AttributeError):
            pass
        os.replace(target, staging.parent / "old.app")
    os.replace(staging, target)


def write_launchers(app, prefix, force):
    bin_dir = prefix / "bin"
    bin_dir.mkdir(parents=True, exist_ok=True)
    made = []
    for name in ("superjam", "sj"):
        path = bin_dir / name
        if os.path.lexists(path):
            ours = path.is_file() and not path.is_symlink() and MARK in path.read_text(errors="ignore")
            if not ours and not force:
                print(f"left {path} alone: it was not made by this installer (use --force to replace it)")
                continue
        text = (f'#!/bin/sh\n{MARK}: runs the program inside the app (name and icon in the Dock).\n'
                f'exec "{app}/Contents/MacOS/{name}" "$@"\n')
        if path.is_file() and not path.is_symlink() and path.read_text(errors="ignore") == text:
            continue
        # Written beside it and renamed over it, so a command started meanwhile never finds it missing.
        tmp = path.with_name(f".{name}.new")
        tmp.write_text(text)
        tmp.chmod(0o755)
        os.replace(tmp, path)
        made.append(path)
    return made


def install_plugin():
    plugin = ROOT / "opencode-superjam"
    if not (plugin / "node_modules").exists():
        run(["npm", "install"], cwd=plugin)
    run(["npm", "run", "build"], cwd=plugin)
    config = Path.home() / ".config" / "opencode" / "opencode.jsonc"
    if not config.exists():
        config = Path.home() / ".config" / "opencode" / "opencode.json"
    if not config.exists():
        print(f"no opencode config found; add {plugin} to the \"plugins\" list yourself (see opencode-superjam/docs/SETUP.md)")
        return
    text = config.read_text()
    entry = str(plugin)
    if f'"{entry}"' in text:
        print(f"opencode already loads {entry}")
        return
    lines = text.splitlines(keepends=True)
    at = next((i for i, l in enumerate(lines) if '"plugins"' in l and "[" in l), None)
    if at is None or lines[at].rstrip().endswith("]"):
        print(f"could not find a multi-line \"plugins\" list in {config}; add {entry} to it yourself")
        return
    # After SuperBrick's entry when there is one, else first in the list.
    after = next((i for i in range(at + 1, len(lines)) if "opencode-superbrick" in lines[i]), at)
    if after == at:
        nxt = lines[at + 1]
        indent = nxt[: len(nxt) - len(nxt.lstrip())]
    else:
        indent = lines[after][: len(lines[after]) - len(lines[after].lstrip())]
    backup = config.with_name(config.name + f".bak-superjam-{time.strftime('%Y%m%d-%H%M%S')}")
    shutil.copy2(config, backup)
    lines.insert(after + 1, f'{indent}"{entry}",\n')
    config.write_text("".join(lines))
    print(f"added {entry} to {config} (backup: {backup.name}); restart opencode to load it")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--dev", action="store_true", help="debug build (quicker to make, slower to run)")
    ap.add_argument("--no-build", action="store_true", help="use what is already built")
    ap.add_argument("--dir", type=Path, default=Path("/Applications"), help="where SuperJam.app goes")
    ap.add_argument("--prefix", type=Path, default=Path.home() / ".local", help="launchers go in PREFIX/bin")
    ap.add_argument("--no-launchers", action="store_true")
    ap.add_argument("--force", action="store_true", help="replace superjam/sj commands this installer did not make")
    ap.add_argument("--plugin", action="store_true", help="also install the opencode plugin")
    ap.add_argument("--keep-build", action="store_true", help="keep target/release after installing (1+ GB; the next install builds faster)")
    a = ap.parse_args()
    if sys.platform != "darwin":
        sys.exit("the installer makes a macOS app")

    profile = "debug" if a.dev else "release"
    if not a.no_build:
        run(["cargo", "build", "-p", "app", "-p", "sj"] + ([] if a.dev else ["--release"]))
    bins = ROOT / "target" / profile
    for name in ("superjam", "sj"):
        if not (bins / name).exists():
            sys.exit(f"{bins / name} is missing: run without --no-build")

    folder = a.dir.expanduser().resolve()
    system = folder == Path("/Applications")
    app = build_app(bins, folder, register=system)
    print(f"installed {app}  (version {version()}, {profile} build)")
    if not a.no_launchers:
        for path in write_launchers(app, a.prefix.expanduser().resolve(), a.force):
            print(f"installed {path}")
    if system:
        link_skills(app)
    if a.plugin:
        install_plugin()
    checker = app / "Contents" / "MacOS" / "sj"
    subprocess.run([str(checker), "check"], check=False)
    tidy_target(remove_release=not a.dev and not a.keep_build and not a.no_build)
    print("open SuperJam from Applications, Spotlight or Launchpad, or run: superjam")


if __name__ == "__main__":
    main()
