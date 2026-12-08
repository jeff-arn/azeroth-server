#!/usr/bin/env python3
"""Golden-path real-client smoke on the nautilus rig.

End to end, against an ephemeral local server stack running this
worktree's binaries:

  server up -> rig up -> launch -> login screen shot -> login
  -> enter world (DB online assertion) -> /say token shot
  -> /camp logout (DB offline assertion) -> evidence bundle

Prints CLIENT-SMOKE-PASS on success. Exit codes: 0 pass,
1 smoke failure, 2 setup error (mirrors two_client_smoke.py).

Evidence in the run dir: numbered screenshots, client Logs/,
wine.log tail, server logs (server-logs/), server record, and
result.json with per-step outcomes. Screenshots are evidence for
eyes; pass/fail rests on process liveness and the characters
table's online flag, not on pixels.

Flags: --keep-server / --keep-rig leave the stack/container up for
interactive follow-up with rig.py / server.py.
Env: RIG_PASSWORD (default password123), plus all rig.py/server.py
variables. Run from the repository root.
"""

from __future__ import annotations

import json
import os
import pathlib
import secrets
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import rig  # noqa: E402
import server  # noqa: E402


class Steps:
    def __init__(self) -> None:
        self.rows: list[dict] = []

    def record(self, name: str, ok: bool, detail: str = "", started: float = 0.0):
        row = {
            "step": name,
            "ok": ok,
            "detail": detail,
            "seconds": round(time.time() - started, 1) if started else None,
        }
        self.rows.append(row)
        mark = "ok " if ok else "FAIL"
        print(f"[{mark}] {name} {detail}".rstrip())
        return ok


def wait_until(predicate, timeout: float, interval: float = 2.0):
    deadline = time.time() + timeout
    value = predicate()
    while not value and time.time() < deadline:
        time.sleep(interval)
        value = predicate()
    return value


def shot_checked(steps: Steps, name: str) -> pathlib.Path:
    path = rig.shot(name)
    size = path.stat().st_size if path.exists() else 0
    steps.record(f"screenshot-{name}", size > 5000, f"{size} bytes")
    return path


def chat(text: str) -> None:
    rig.key("Return")
    rig.typetext(text)
    rig.key("Return")


def maybe_realm_picker(steps: Steps) -> None:
    """Complete the first-login realm picker if it is showing.

    On a direct character-select screen these clicks land on empty
    panel/background and are harmless; on the picker they are the
    exact English -> Suggest Realm -> Accept sequence verified by
    hand at 1024x768.
    """
    time.sleep(5)
    rig.click(758, 291)  # English
    time.sleep(2)
    shot_checked(steps, "02b-realm-picker")
    rig.click(866, 495)  # Suggest Realm
    time.sleep(8)
    rig.click(407, 422)  # Accept
    time.sleep(10)
    shot_checked(steps, "02c-charselect")


def enter_world(info: str, account_id: int) -> list[int]:
    """Try Enter, the Enter World button, then char double-click."""
    attempts = [
        ("Return key", lambda: rig.key("Return")),
        ("Enter World click", lambda: rig.click(514, 714)),
        (
            "character double-click",
            lambda: rig.dexec("xdotool", "mousemove", "895", "137", "click", "--repeat", "2", "1"),
        ),
    ]
    for label, act in attempts:
        act()
        online = wait_until(lambda: server.char_online(info, account_id), 45)
        if online:
            print(f"entered world via {label}: online guids {online}")
            return online
        print(f"not in world after {label}; trying next")
    return []


def collect_client_logs() -> None:
    rig.dexec(
        "sh",
        "-c",
        "mkdir -p /artifacts/client-logs && "
        "cp -a /rig/client/Logs/. /artifacts/client-logs/ 2>/dev/null || true; "
        "cp -a /rig/client/Errors /artifacts/client-logs/Errors 2>/dev/null || true; "
        "tail -n 300 /rig/wine.log > /artifacts/client-logs/wine-tail.log 2>/dev/null || true",
        check=False,
    )


def token_in_logs(ad: pathlib.Path, token: str) -> str | None:
    for base in (ad / "server-logs", ad / "client-logs"):
        if not base.exists():
            continue
        for path in base.rglob("*"):
            if path.is_file() and path.stat().st_size < 50_000_000:
                try:
                    if token.encode() in path.read_bytes():
                        return str(path.relative_to(ad))
                except OSError:
                    continue
    return None


def main() -> int:
    keep_server = "--keep-server" in sys.argv
    keep_rig = "--keep-rig" in sys.argv
    if not os.environ.get("RIG_RUN_DIR"):
        # A golden run is evidence: never silently reuse the `current`
        # pointer's manual session directory.
        stamp = time.strftime("%Y%m%d-%H%M%S")
        os.environ["RIG_RUN_DIR"] = str(rig.run_root() / f"run-{stamp}")
    steps = Steps()
    ad = server.run_dir()
    result: dict = {"run_dir": str(ad), "steps": steps.rows}
    server_started = False
    exit_code = 0
    try:
        t = time.time()
        try:
            record = server.start()
        except RuntimeError as exc:
            steps.record("server-start", False, str(exc), t)
            return finish(ad, result, 2)
        server_started = True
        result["server"] = {k: record[k] for k in ("bin_dir", "mangosd_sha256", "world_port", "realmd_port")}
        steps.record("server-start", True, started=t)
        info = server.login_info(ad)
        account_id = int(record["fixture"]["account_id"])

        t = time.time()
        try:
            rig.up()
        except RuntimeError as exc:
            steps.record("rig-up", False, str(exc), t)
            return finish(ad, result, 2, server_started, keep_server, keep_rig)
        steps.record("rig-up", True, started=t)

        rig.launch()
        alive = wait_until(rig.client_alive, 120)
        if not steps.record("client-launch", bool(alive)):
            return finish(ad, result, 1, server_started, keep_server, keep_rig)
        time.sleep(40)
        shot_checked(steps, "01-login")
        if not rig.client_alive():
            steps.record("login-screen", False, "client died before login")
            return finish(ad, result, 1, server_started, keep_server, keep_rig)

        rig.login(server.account_name(), os.environ.get("RIG_PASSWORD", "password123"))
        steps.record("login-submit", rig.client_alive())
        maybe_realm_picker(steps)
        steps.record("realm-select", rig.client_alive())

        t = time.time()
        online = enter_world(info, account_id)
        shot_checked(steps, "03-world")
        if not steps.record("enter-world", bool(online), f"online={online}", t):
            return finish(ad, result, 1, server_started, keep_server, keep_rig)

        # A first-login Lua/options dialog can sit over the world;
        # its Okay button is at this point. If it is absent this is a
        # harmless terrain click.
        time.sleep(5)
        rig.click(517, 437)
        time.sleep(2)

        token = f"RIGSMOKE-{secrets.token_hex(4)}"
        result["say_token"] = token
        chat("/chatlog")
        time.sleep(1)
        chat(f"/say {token}")
        time.sleep(3)
        shot_checked(steps, "04-say")

        chat("/camp")
        offline = wait_until(lambda: not server.char_online(info, account_id), 90, interval=3)
        shot_checked(steps, "05-after-logout")
        if not steps.record("logout-offline", bool(offline)):
            exit_code = 1
        collect_client_logs()
        found = token_in_logs(ad, token)
        if not steps.record(
            "say-token-logged",
            bool(found),
            f"in {found}" if found else "token absent from collected logs",
        ):
            exit_code = 1
    finally:
        if rig.container_running():
            collect_client_logs()
        if not keep_rig and rig.container_running():
            rig.kill_client()
            rig.down()
        if server_started and not keep_server:
            server.stop()
    return finish(ad, result, exit_code)


def finish(
    ad: pathlib.Path,
    result: dict,
    code: int,
    server_started: bool = False,
    keep_server: bool = True,
    keep_rig: bool = True,
) -> int:
    # Early returns keep whatever the caller asked to keep; teardown
    # for the success path already happened in main's finally block.
    if server_started and not keep_server:
        server.stop()
    if not keep_rig and rig.container_running():
        rig.kill_client()
        rig.down()
    result["exit_code"] = code
    result["finished_at"] = time.strftime("%Y-%m-%dT%H:%M:%S%z")
    (ad / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print("CLIENT-SMOKE-PASS" if code == 0 else f"CLIENT-SMOKE-FAIL ({code})")
    print(f"evidence: {ad}")
    return code


if __name__ == "__main__":
    raise SystemExit(main())
