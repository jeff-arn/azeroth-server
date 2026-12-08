#!/usr/bin/env python3
"""Drive the stock 1.12.1 client in the nautilus Colima rig.

Successor to orb_client_drive.py (whose OrbStack wow-rig-arm VM is
gone): the client now runs in the azeroth/wow-rig Docker image on
the dedicated Colima `wowvm` profile (Box64 + Wine WoW64 + Xvfb,
see Dockerfile). The default 2 GiB Colima VM OOM-kills WoW.exe, so
the rig deliberately does not use it.
Verbs mirror the old driver so old muscle memory and notes apply:

  up [--fresh] [--pilot] start container, stage client, write WTF;
                         --pilot also installs the RigPilot test addon
  down                   stop and remove the container
  launch                 start WoW.exe (OpenGL, windowed 1024x768)
  kill-client            kill WoW.exe / wineserver
  shot <name>            screenshot to the run dir as <name>.png
  click <x> <y>          left click
  rclick <x> <y>         right click
  type <text>            type text
  key <keysym...>        e.g. key Return
  hold <key> <secs>      hold a movement key
  login [acct] [pw]      log in from the login screen
  status                 container + client process + windows
  exec <cmd...>          run a command in the container

Paths (env overridable):
  RIG_CLIENT_DIR   golden client copy (default
                   ~/azeroth-dev-fixtures/client-1.12.1)
  RIG_RUN_ROOT     where run dirs live (default <repo>/.rig-runs;
                   must be under $HOME so Colima can mount it)
  RIG_SERVER_HOST  host the client uses to reach realmd/mangosd
                   (default host.docker.internal)
  RIG_REALMD_PORT  default 3724
  RIG_COLIMA_PROFILE  Colima profile to auto-start (default wowvm)
  RIG_DOCKER_CONTEXT  Docker context (default colima-<profile>)
  RIG_KEEP_ADDONS=1   keep non-Blizzard addons in the staged client

Run from the repository root.
"""

from __future__ import annotations

import os
import pathlib
import shutil
import subprocess
import sys
import time

IMAGE = "azeroth/wow-rig"
CONTAINER = "wow-rig"
CLIENT_STAGE = "/rig/client"

REPO_ROOT = pathlib.Path(__file__).resolve().parents[3]


def colima_profile() -> str:
    return os.environ.get("RIG_COLIMA_PROFILE", "wowvm")


def docker_context() -> str:
    explicit = os.environ.get("RIG_DOCKER_CONTEXT") or os.environ.get("DOCKER_CONTEXT")
    if explicit:
        return explicit
    profile = colima_profile()
    return "colima" if profile == "default" else f"colima-{profile}"


def docker_env() -> dict[str, str]:
    env = os.environ.copy()
    env["DOCKER_CONTEXT"] = docker_context()
    return env


def ensure_colima_profile() -> None:
    """Start the rig's Colima profile unless an override says not to."""
    if os.environ.get("RIG_SKIP_COLIMA_START") == "1":
        return
    profile = colima_profile()
    derived = "colima" if profile == "default" else f"colima-{profile}"
    if docker_context() != derived:
        return
    out = subprocess.run(["colima", "status", "-p", profile], capture_output=True, text=True)
    if out.returncode == 0 and "running" in (out.stdout + out.stderr).lower():
        return
    print(f"starting Colima profile {profile}...")
    subprocess.run(
        [
            "colima",
            "start",
            "-p",
            profile,
            "--activate=false",
            "--save-config=false",
        ],
        check=True,
    )


def client_dir() -> pathlib.Path:
    return pathlib.Path(
        os.environ.get(
            "RIG_CLIENT_DIR",
            pathlib.Path.home() / "azeroth-dev-fixtures" / "client-1.12.1",
        )
    ).expanduser()


def run_root() -> pathlib.Path:
    return pathlib.Path(os.environ.get("RIG_RUN_ROOT", REPO_ROOT / ".rig-runs")).expanduser()


def current_run_file() -> pathlib.Path:
    return run_root() / "current"


def artifacts_dir() -> pathlib.Path:
    """Run dir for this shell: $RIG_RUN_DIR, else the `current` pointer."""
    env = os.environ.get("RIG_RUN_DIR")
    if env:
        return pathlib.Path(env).expanduser()
    pointer = current_run_file()
    if pointer.exists():
        return pathlib.Path(pointer.read_text().strip()).expanduser()
    stamp = time.strftime("%Y%m%d-%H%M%S")
    return run_root() / f"run-{stamp}"


def sh(cmd: list[str], check: bool = True, capture: bool = False) -> subprocess.CompletedProcess:
    env = docker_env() if cmd and cmd[0] == "docker" else None
    out = subprocess.run(cmd, capture_output=capture, text=True, env=env)
    if check and out.returncode != 0:
        raise RuntimeError(f"command failed ({out.returncode}): {' '.join(cmd)}")
    return out


def dexec(*args: str, check: bool = True) -> str:
    out = sh(["docker", "exec", CONTAINER, *args], check=check, capture=True)
    return (out.stdout + out.stderr).strip()


def container_running() -> bool:
    out = sh(
        ["docker", "ps", "--filter", f"name=^{CONTAINER}$", "--format", "{{.Names}}"],
        check=False,
        capture=True,
    )
    return out.stdout.strip() == CONTAINER


def effective_client_source() -> pathlib.Path:
    """Golden client dir, tolerating one nested install folder."""
    candidates = [client_dir()]
    if not os.environ.get("RIG_CLIENT_DIR"):
        # Known-good nautilus copy owned by the sibling client project.
        candidates.append(pathlib.Path("~/Programming/wow-custom-client/.local-client/WoW-1.12.1").expanduser())
    for root in candidates:
        if (root / "WoW.exe").exists():
            return root
        matches = sorted(root.glob("*/WoW.exe")) if root.exists() else []
        if len(matches) == 1:
            return matches[0].parent
    raise RuntimeError(
        f"WoW.exe not found under {candidates[0]}; provision the 1.12.1 client there or set RIG_CLIENT_DIR"
    )


def server_host() -> str:
    return os.environ.get("RIG_SERVER_HOST", "host.docker.internal")


_CLIENT_VISIBLE_HOST: str | None = None


def client_visible_host() -> str:
    """Host address usable both in realmlist and by the stock client.

    Rust realmd parses realm addresses as IP literals, so resolve the
    Docker host alias inside a container instead of putting the name
    in the database (observed: "Could not parse externalAddress").
    """
    global _CLIENT_VISIBLE_HOST
    if _CLIENT_VISIBLE_HOST:
        return _CLIENT_VISIBLE_HOST
    configured = server_host()
    if configured != "host.docker.internal":
        _CLIENT_VISIBLE_HOST = configured
        return configured

    ensure_colima_profile()
    commands: list[list[str]] = []
    if container_running():
        commands.append(["docker", "exec", CONTAINER, "getent", "hosts", configured])
    commands.append(
        [
            "docker",
            "run",
            "--rm",
            "--add-host",
            "host.docker.internal:host-gateway",
            IMAGE,
            "getent",
            "hosts",
            configured,
        ]
    )
    for cmd in commands:
        out = sh(cmd, check=False, capture=True)
        for line in (out.stdout + out.stderr).splitlines():
            parts = line.split()
            if len(parts) >= 2 and parts[-1] == configured:
                if parts[0].count(".") == 3:
                    _CLIENT_VISIBLE_HOST = parts[0]
                    return _CLIENT_VISIBLE_HOST
    _CLIENT_VISIBLE_HOST = configured
    return configured


def realmd_port() -> int:
    return int(os.environ.get("RIG_REALMD_PORT", "3724"))


def write_client_configs(ad: pathlib.Path) -> None:
    """Host-write WTF files into the artifact mount, then copy them in."""
    staging = ad / "_wtf"
    staging.mkdir(parents=True, exist_ok=True)
    host = client_visible_host()
    endpoint = host if realmd_port() == 3724 else f"{host}:{realmd_port()}"
    (staging / "realmlist.wtf").write_text(f"set realmlist {endpoint}\n")
    (staging / "Config.wtf").write_text(
        'SET gxApi "opengl"\n'
        'SET gxWindow "1"\n'
        'SET gxResolution "1024x768"\n'
        'SET gxRefresh "60"\n'
        'SET gxVSync "0"\n'
        'SET gxTripleBuffer "0"\n'
        'SET Sound_EnableAllSound "0"\n'
        'SET ffxDeath "0"\n'
        'SET ffxGlow "0"\n'
        'SET readTOS "1"\n'
        'SET readEULA "1"\n'
        'SET checkAddonVersion "0"\n'
        'SET movie "0"\n'
        'SET hwDetect "0"\n'
        'SET scriptErrors "0"\n'
        f'SET realmList "{host}"\n'
        'SET realmName "Azeroth"\n'
    )
    dexec(
        "sh",
        "-c",
        "mkdir -p /rig/client/WTF && "
        "cp /artifacts/_wtf/realmlist.wtf /rig/client/realmlist.wtf && "
        "cp /artifacts/_wtf/Config.wtf /rig/client/WTF/Config.wtf",
    )


def install_pilot_addon(ad: pathlib.Path, enabled: bool) -> None:
    """Install or remove RigPilot in the staged client copy."""
    target = "/rig/client/Interface/AddOns/RigPilot"
    if not enabled:
        dexec("rm", "-rf", target, check=False)
        return
    source = pathlib.Path(__file__).resolve().parent / "addons" / "RigPilot"
    if not (source / "RigPilot.lua").exists():
        raise RuntimeError(f"RigPilot addon source missing under {source}")
    staged = ad / "_addons" / "RigPilot"
    if staged.exists():
        shutil.rmtree(staged)
    shutil.copytree(source, staged)
    dexec(
        "sh",
        "-c",
        "rm -rf /rig/client/Interface/AddOns/RigPilot && "
        "cp -a /artifacts/_addons/RigPilot /rig/client/Interface/AddOns/RigPilot",
    )
    print("RigPilot addon installed (instrumented, non-stock profile)")


def container_mount_source(destination: str) -> str | None:
    out = sh(
        [
            "docker",
            "inspect",
            "-f",
            "{{range .Mounts}}{{println .Destination .Source}}{{end}}",
            CONTAINER,
        ],
        check=False,
        capture=True,
    )
    for line in out.stdout.splitlines():
        parts = line.split(maxsplit=1)
        if len(parts) == 2 and parts[0] == destination:
            return parts[1]
    return None


def up(fresh: bool = False, pilot: bool = False) -> pathlib.Path:
    ensure_colima_profile()
    if sh(["docker", "image", "inspect", IMAGE], check=False, capture=True).returncode:
        raise RuntimeError(
            f"image {IMAGE} not found in Docker context {docker_context()}; "
            f"build it with: DOCKER_CONTEXT={docker_context()} "
            "docker build -t azeroth/wow-rig vmangos-rs/scripts/client_rig"
        )
    source = effective_client_source()
    ad = artifacts_dir()
    ad.mkdir(parents=True, exist_ok=True)
    run_root().mkdir(parents=True, exist_ok=True)
    current_run_file().write_text(str(ad) + "\n")

    if container_running():
        mounts_ok = container_mount_source("/client-ro") == str(source) and container_mount_source("/artifacts") == str(
            ad
        )
        if fresh or not mounts_ok:
            # A reused container with yesterday's /artifacts mount would
            # silently write evidence into the wrong run directory.
            sh(["docker", "rm", "-f", CONTAINER])
    if not container_running():
        sh(["docker", "rm", "-f", CONTAINER], check=False)
        sh(
            [
                "docker",
                "run",
                "-d",
                "--init",
                "--name",
                CONTAINER,
                "--add-host",
                "host.docker.internal:host-gateway",
                "-v",
                f"{source}:/client-ro:ro",
                "-v",
                f"{ad}:/artifacts",
                IMAGE,
                "sleep",
                "infinity",
            ]
        )

    staged = dexec("sh", "-c", "test -f /rig/client/.rig-copied && echo yes || echo no")
    if fresh or staged != "yes":
        print("staging client into container (one-time per container)...")
        dexec(
            "sh",
            "-c",
            "rm -rf /rig/client && mkdir -p /rig/client && "
            "cp -a /client-ro/. /rig/client/ && "
            "test -f /rig/client/WoW.exe && touch /rig/client/.rig-copied",
        )
        if os.environ.get("RIG_KEEP_ADDONS") != "1":
            # The discovered local client belongs to an addon project;
            # the smoke baseline is the stock client. The golden source
            # is mounted read-only and is not modified.
            dexec(
                "sh",
                "-c",
                "mkdir -p /rig/disabled-addons; "
                "for d in /rig/client/Interface/AddOns/*; do "
                '[ -e "$d" ] || continue; '
                'b=$(basename "$d"); '
                'case "$b" in Blizzard_*) ;; *) '
                'mv "$d" /rig/disabled-addons/ ;; esac; done',
            )
    prefix = dexec(
        "sh",
        "-c",
        "test -f /rig/wineprefix/system.reg && echo yes || echo no",
    )
    if prefix != "yes":
        print("initialising wine prefix (one-time per container)...")
        dexec("wineboot", "--init")
        # Build 5875 predates Wine's Windows 10 personality; the
        # prior Colima smoke rig used the XP personality.
        dexec(
            "wine",
            "reg",
            "add",
            r"HKCU\Software\Wine",
            "/v",
            "Version",
            "/d",
            "winxp",
            "/f",
            check=False,
        )
        dexec("wineserver", "--wait", check=False)
    install_pilot_addon(ad, pilot)
    write_client_configs(ad)
    print(f"rig up; artifacts in {ad}")
    return ad


def down() -> None:
    sh(["docker", "rm", "-f", CONTAINER], check=False)
    print("rig down")


def kill_client() -> None:
    dexec("sh", "-c", "pkill -f '[W]oW.exe' || true; wineserver -k || true", check=False)


def launch() -> None:
    if not container_running():
        raise RuntimeError("container not running; run `rig.py up` first")
    kill_client()
    sh(
        [
            "docker",
            "exec",
            "-d",
            CONTAINER,
            "sh",
            "-c",
            "cd /rig/client && exec wine WoW.exe -opengl >/rig/wine.log 2>&1",
        ]
    )
    print("WoW.exe launched; see `rig.py shot ...` after a wait")


def shot(name: str) -> pathlib.Path:
    ad = artifacts_dir()
    ad.mkdir(parents=True, exist_ok=True)
    clean = pathlib.Path(name).stem
    dexec("import", "-window", "root", f"/artifacts/{clean}.png")
    out = ad / f"{clean}.png"
    print(out)
    return out


def click(x: int, y: int, button: int = 1) -> None:
    dexec("xdotool", "mousemove", str(x), str(y), "click", str(button))
    time.sleep(0.6)


def typetext(text: str) -> None:
    dexec("xdotool", "type", "--delay", "60", "--", text)
    time.sleep(0.3)


def key(*keys: str) -> None:
    for item in keys:
        dexec("xdotool", "key", item)
        time.sleep(0.25)


def hold(k: str, secs: float) -> None:
    dexec("xdotool", "keydown", k)
    time.sleep(secs)
    dexec("xdotool", "keyup", k)


def login(account: str = "TESTUSER", password: str = "password123") -> None:
    """Log in from the 1024x768 login screen (old-rig coordinates)."""
    click(512, 413)  # account field
    dexec("xdotool", "key", "ctrl+a")
    typetext(account)
    key("Tab")
    typetext(password)
    key("Return")
    time.sleep(6)
    shot("02-charselect")


def status() -> None:
    print(f"container_running={container_running()}")
    if container_running():
        print(
            dexec(
                "sh",
                "-c",
                "ps aux | grep -i '[W]oW.exe' | head -3; "
                "xdotool search --onlyvisible --name . getwindowname %@ "
                "2>/dev/null | head",
                check=False,
            )
        )


def client_alive() -> bool:
    if not container_running():
        return False
    out = dexec("sh", "-c", "pgrep -f '[W]oW.exe' || true", check=False)
    return bool(out.strip())


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    step, args = sys.argv[1], sys.argv[2:]
    try:
        if step == "up":
            up(fresh="--fresh" in args, pilot="--pilot" in args)
        elif step == "down":
            down()
        elif step == "launch":
            launch()
        elif step == "kill-client":
            kill_client()
        elif step == "shot":
            shot(args[0])
        elif step == "click":
            click(int(args[0]), int(args[1]))
        elif step == "rclick":
            click(int(args[0]), int(args[1]), button=3)
        elif step == "type":
            typetext(args[0])
        elif step == "key":
            key(*args)
        elif step == "hold":
            hold(args[0], float(args[1]))
        elif step == "login":
            login(*(args[:2]))
        elif step == "status":
            status()
        elif step == "exec":
            sh(["docker", "exec", CONTAINER, *args])
        else:
            print(f"unknown step {step}")
            print(__doc__)
            return 2
    except RuntimeError as exc:
        print(f"rig: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
