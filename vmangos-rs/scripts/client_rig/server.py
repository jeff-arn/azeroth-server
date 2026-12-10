#!/usr/bin/env python3
"""Ephemeral local realmd+mangosd for the nautilus client rig.

Starts this worktree's `realmd` and `mangosd` binaries against the
local bench fixture databases, on throwaway ports, with configs and
logs under the rig run dir. Designed to be paired with rig.py:

  server.py start    # reset fixture state, start both daemons
  server.py stop     # terminate the daemons started by `start`
  server.py status   # ports, pids, TESTUSER fixture summary
  server.py check    # fixture DB/account checks only, no daemons

Config sources, in order, for mangosd (first hit wins; values are
copied programmatically and never printed):
  $RIG_MANGOSD_CONF
  ~/azeroth-dev-fixtures/boot-test/release-test.conf
  <main checkout>/vmangos-rs/target-ubuntu2204-amd64/bench-18099.conf
If none exists, a minimal config is synthesised from the example
template plus credentials from vmangos-rs/.env.test (this worktree,
then the main checkout). realmd.conf is always generated from
vmangos/run/etc/realmd.conf.example with the same login DB info.

Env:
  RIG_FLAVOR       rust (default) or cpp (C++ oracle in
                   vmangos/build/src/mangosd + .../realmd)
  RIG_SERVER_BIN   dir holding mangosd/realmd (rust flavor only)
                   (default <repo>/vmangos-rs/target/debug)
  RIG_WORLD_PORT   default 18099 (bench convention)
  RIG_REALMD_PORT  default 3724 (stock client default)
  RIG_ACCOUNT      default TESTUSER
  RIG_SERVER_HOST  realm endpoint the client dials
                   (default host.docker.internal)
  RIG_MAIN_CHECKOUT  default ~/Programming/azeroth-server

Run from the repository root.
"""

from __future__ import annotations

import json
import os
import pathlib
import re
import signal
import socket
import subprocess
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import rig  # noqa: E402

REPO_ROOT = rig.REPO_ROOT
WORLD_PORT = int(os.environ.get("RIG_WORLD_PORT", "18099"))


def bin_dir() -> pathlib.Path:
    return pathlib.Path(os.environ.get("RIG_SERVER_BIN", REPO_ROOT / "vmangos-rs/target/debug")).expanduser()


CPP_MANGOSD = REPO_ROOT / "vmangos/build/src/mangosd/mangosd"
CPP_REALMD = REPO_ROOT / "vmangos/build/src/realmd/realmd"


def flavor() -> str:
    value = os.environ.get("RIG_FLAVOR", "rust").lower()
    if value not in ("rust", "cpp"):
        raise RuntimeError(f'unknown RIG_FLAVOR "{value}" (want rust|cpp)')
    return value


def server_bins() -> tuple[pathlib.Path, pathlib.Path]:
    """Return (mangosd, realmd) binaries for the active flavor."""
    if flavor() == "cpp":
        return CPP_MANGOSD, CPP_REALMD
    bins = bin_dir()
    return bins / "mangosd", bins / "realmd"


def main_checkout() -> pathlib.Path:
    return pathlib.Path(os.environ.get("RIG_MAIN_CHECKOUT", "~/Programming/azeroth-server")).expanduser()


def run_dir() -> pathlib.Path:
    ad = rig.artifacts_dir()
    ad.mkdir(parents=True, exist_ok=True)
    if not os.environ.get("RIG_RUN_DIR"):
        rig.run_root().mkdir(parents=True, exist_ok=True)
        rig.current_run_file().write_text(str(ad) + "\n")
    return ad


def parse_conf(text: str) -> dict[str, str]:
    out: dict[str, str] = {}
    for line in text.splitlines():
        m = re.match(r"^([A-Za-z][A-Za-z0-9_.]*)\s*=\s*(.*)$", line.strip())
        if m:
            out[m.group(1)] = m.group(2).strip().strip('"')
    return out


def set_conf(text: str, key: str, raw_value: str) -> str:
    pat = re.compile(rf"^{re.escape(key)}\s*=.*$", re.M)
    line = f"{key} = {raw_value}"
    if pat.search(text):
        return pat.sub(line, text)
    return text.rstrip() + f"\n{line}\n"


def env_test_values() -> dict[str, str]:
    candidates = [
        REPO_ROOT / "vmangos-rs/.env.test",
        main_checkout() / "vmangos-rs/.env.test",
    ]
    for path in candidates:
        if path.exists():
            out: dict[str, str] = {}
            for line in path.read_text().splitlines():
                m = re.match(r"^([A-Za-z_]+)=(.*)$", line.strip())
                if m:
                    out[m.group(1)] = m.group(2).strip().strip("'\"")
            return out
    return {}


def mangosd_template() -> tuple[pathlib.Path | None, dict[str, str]]:
    candidates: list[pathlib.Path] = []
    if os.environ.get("RIG_MANGOSD_CONF"):
        candidates.append(pathlib.Path(os.environ["RIG_MANGOSD_CONF"]).expanduser())
    candidates += [
        pathlib.Path("~/azeroth-dev-fixtures/boot-test/release-test.conf").expanduser(),
        main_checkout() / "vmangos-rs/target-ubuntu2204-amd64/bench-18099.conf",
    ]
    for path in candidates:
        if path.exists():
            return path, parse_conf(path.read_text())
    return None, {}


def db_info(db: str, values: dict[str, str]) -> str:
    password = values.get("DEV_MYSQL_PASSWORD", "")
    if not password:
        raise RuntimeError(
            "no bench mangosd.conf found and no DEV_MYSQL_PASSWORD in vmangos-rs/.env.test; see README prerequisites"
        )
    return f"127.0.0.1;3306;mangos;{password};{db}"


def generate_confs(ad: pathlib.Path, active_flavor: str = "rust") -> dict[str, str]:
    """Write mangosd.conf/realmd.conf into the run dir; return DB infos.

    The rust path is byte-identical to before; the cpp leg additionally
    injects ConfVersion + WaitAtStartupError=0 and forces
    vmap.enableHeight OFF to mirror the Rust leg (A/B validity).
    """
    logs = ad / "server-logs"
    logs.mkdir(parents=True, exist_ok=True)
    template, bench = mangosd_template()
    values = env_test_values()
    conf_source = str(template) if template is not None else "synthesised-from-example"

    if template is not None:
        text = template.read_text()
    else:
        text = (REPO_ROOT / "vmangos/run/etc/mangosd.conf.example").read_text()
        for key, db in [
            ("LoginDatabase.Info", "realmd"),
            ("WorldDatabase.Info", "mangos"),
            ("CharacterDatabase.Info", "characters"),
            ("LogsDatabase.Info", "logs"),
        ]:
            text = set_conf(text, key, f'"{db_info(db, values)}"')
        datadir = pathlib.Path("~/azeroth-dev-fixtures/datadir").expanduser()
        text = set_conf(text, "DataDir", f'"{datadir}"')
        text = set_conf(text, "RealmID", "1")
        text = set_conf(text, "WowPatch", "10")
    text = set_conf(text, "WorldServerPort", str(WORLD_PORT))
    text = set_conf(text, "BindIP", '"0.0.0.0"')
    # JEF-291 D13: the rig server needs the LOS calc on — the
    # bench template leaves vmap.enableLOS at its false default,
    # and both LOS entry points fail open (clear) when disabled,
    # so a dynamic-GO wall could never block. The wall-less
    # default batch (same open-apron ray) is the control proving
    # the static arena geometry stays clear with LOS on. Height
    # stays off: the wall proof only needs the LOS raycast.
    text = set_conf(text, "vmap.enableLOS", "1")
    if active_flavor == "cpp":
        # C++ oracle leg only: ConfVersion gates boot (refuses to start
        # on mismatch), WaitAtStartupError=5 stalls 5s, and the C++
        # dist default vmap.enableHeight=1 differs from the Rust
        # default (false) — force OFF for A/B validity.
        text = set_conf(text, "ConfVersion", "2025040601")
        text = set_conf(text, "WaitAtStartupError", "0")
        text = set_conf(text, "vmap.enableHeight", "0")
    text = set_conf(text, "LogsDir", f'"{logs}"')
    for key, value in parse_conf(text).items():
        if key.endswith("Database.Info"):
            text = set_conf(text, key, f'"{normalize_info(value)}"')
    (ad / "mangosd.conf").write_text(text)
    infos = parse_conf(text)
    login_info = infos.get("LoginDatabase.Info") or bench.get("LoginDatabase.Info", "")
    if not login_info:
        raise RuntimeError("generated mangosd.conf has no LoginDatabase.Info")

    realmd = (REPO_ROOT / "vmangos/run/etc/realmd.conf.example").read_text()
    realmd = set_conf(realmd, "LoginDatabaseInfo", f'"{login_info}"')
    realmd = set_conf(realmd, "LogsDir", f'"{logs}"')
    realmd = set_conf(realmd, "RealmServerPort", str(rig.realmd_port()))
    realmd = set_conf(realmd, "BindIP", '"0.0.0.0"')
    realmd = set_conf(realmd, "WaitAtStartupError", "0")
    if active_flavor == "cpp":
        realmd = set_conf(realmd, "ConfVersion", "2024091701")
    (ad / "realmd.conf").write_text(realmd)
    return {"login": login_info, "mangosd_conf_source": conf_source}


def split_info(info: str) -> tuple[str, str, str, str, str]:
    parts = info.split(";")
    if len(parts) != 5:
        raise RuntimeError("unexpected Database.Info shape (host;port;user;pass;db)")
    return tuple(parts)  # type: ignore[return-value]


DOCKER_HOST_ALIASES = {
    "host.docker.internal",
    "host.containers.internal",
    "gateway.docker.internal",
}


def normalize_info(info: str) -> str:
    """Bench templates may name the DB via a Docker host alias (they
    were written for a containerised server). These daemons and the
    mysql client run natively on the Mac, where only loopback works."""
    host, port, user, password, db = split_info(info)
    if host in DOCKER_HOST_ALIASES:
        host = "127.0.0.1"
    return f"{host};{port};{user};{password};{db}"


def sql(info: str, db: str, stmt: str, check: bool = True) -> str:
    host, port, user, password, _ = split_info(normalize_info(info))
    out = subprocess.run(
        [
            "mysql",
            "-h",
            host,
            "-P",
            port,
            "-u",
            user,
            f"-p{password}",
            "-N",
            "-B",
            db,
            "-e",
            stmt,
        ],
        capture_output=True,
        text=True,
    )
    if check and out.returncode != 0:
        raise RuntimeError(f"mysql query failed on {db}: {out.stderr.strip()}")
    return out.stdout.strip()


def account_name() -> str:
    return os.environ.get("RIG_ACCOUNT", "TESTUSER")


MIGRATION_DBS = [
    ("mangos", "world"),
    ("characters", "characters"),
    ("realmd", "logon"),
    ("logs", "logs"),
]


def mysql_file(info: str, db: str, path: pathlib.Path) -> None:
    host, port, user, password, _ = split_info(normalize_info(info))
    with path.open("rb") as source:
        out = subprocess.run(
            [
                "mysql",
                "-h",
                host,
                "-P",
                port,
                "-u",
                user,
                f"-p{password}",
                db,
            ],
            stdin=source,
            capture_output=True,
            text=True,
        )
    if out.returncode != 0:
        raise RuntimeError(f"applying migration {path.name} to {db} failed: {out.stderr.strip()}")


def sync_migrations(info: str) -> dict[str, list[str]]:
    """Apply repo migration files missing from each fixture DB.

    The Rust boot gate refuses to start when a known migration is not
    recorded. Applying the missing files here keeps the disposable
    bench databases aligned with the worktree being smoke-tested.
    """
    migration_dir = REPO_ROOT / "vmangos/sql/migrations"
    applied_now: dict[str, list[str]] = {}
    for db, suffix in MIGRATION_DBS:
        expected: dict[str, pathlib.Path] = {}
        for path in sorted(migration_dir.glob(f"*_{suffix}.sql")):
            expected[path.name[: -len(f"_{suffix}.sql")]] = path
        applied = set(sql(info, db, "SELECT * FROM migrations").split())
        missing = sorted(set(expected) - applied)
        for migration_id in missing:
            path = expected[migration_id]
            print(f"applying missing {db} migration {path.name}")
            mysql_file(info, db, path)
        if missing:
            applied_after = set(sql(info, db, "SELECT * FROM migrations").split())
            still_missing = sorted(set(expected) - applied_after)
            if still_missing:
                raise RuntimeError(f"{db} migrations still missing after sync: {still_missing}")
            applied_now[db] = missing
    return applied_now


def fixture_check(info: str, reset: bool) -> dict:
    """Verify the fixture account/world DB; optionally reset state."""
    applied_migrations = sync_migrations(info) if reset else {}
    acct = account_name().replace("'", "")
    row = sql(
        info,
        "realmd",
        f"SELECT id, username FROM account WHERE username='{acct}' LIMIT 1",
    )
    if not row:
        raise RuntimeError(
            f"fixture account {acct} not found in local realmd DB; "
            "restore fixture DBs (see README) before running the rig"
        )
    acct_id = int(row.split()[0])
    chars = sql(
        info,
        "characters",
        f"SELECT guid, name, online, map, level FROM characters WHERE account={acct_id} ORDER BY guid",
    )
    world_rows = sql(info, "mangos", "SELECT COUNT(*) FROM creature_template", check=False)
    if not world_rows or int(world_rows or 0) == 0:
        raise RuntimeError(
            "local world DB (mangos.creature_template) is empty/missing; "
            "restore ~/azeroth-dev-fixtures/backups/mangos_*.sql.gz"
        )
    host = rig.client_visible_host().replace("'", "")
    if reset:
        sql(
            info,
            "characters",
            f"UPDATE characters SET online=0 WHERE account={acct_id}",
        )
        # Both address fields: the client's gateway IP can classify as
        # "local" to realmd, which then serves localAddress instead.
        sql(
            info,
            "realmd",
            "UPDATE realmlist SET address='{h}', localAddress='{h}', port={p} WHERE id=1".format(h=host, p=WORLD_PORT),
        )
    return {
        "account": acct,
        "account_id": acct_id,
        "characters": [line.split("\t") for line in chars.splitlines() if line],
        "creature_template_rows": int(world_rows),
        "world_endpoint": f"{host}:{WORLD_PORT}",
        "reset": reset,
        "migrations_applied": applied_migrations,
    }


def login_info(ad: pathlib.Path) -> str:
    conf = ad / "mangosd.conf"
    if conf.exists():
        info = parse_conf(conf.read_text()).get("LoginDatabase.Info", "")
        if info:
            return info
    return generate_confs(ad, flavor())["login"]


def char_online(info: str, account_id: int) -> list[int]:
    out = sql(
        info,
        "characters",
        f"SELECT guid FROM characters WHERE account={account_id} AND online=1 ORDER BY guid",
    )
    return [int(x) for x in out.split() if x.strip().isdigit()]


def port_listening(port: int) -> bool:
    with socket.socket() as sock:
        sock.settimeout(0.5)
        return sock.connect_ex(("127.0.0.1", port)) == 0


def wait_port(port: int, proc: subprocess.Popen, label: str, timeout: int) -> None:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f"{label} exited early (code {proc.returncode}); see server logs in the run dir")
        if port_listening(port):
            return
        time.sleep(2)
    raise RuntimeError(f"timed out waiting for {label} on port {port}")


def file_hash(path: pathlib.Path) -> str:
    import hashlib

    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def pids_file(ad: pathlib.Path) -> pathlib.Path:
    return ad / "server-pids.json"


def start() -> dict:
    ad = run_dir()
    active_flavor = flavor()
    if active_flavor == "cpp":
        bins = CPP_MANGOSD.parent.parent
    else:
        bins = bin_dir()
    mangosd, realmd_bin = server_bins()
    for binary in (mangosd, realmd_bin):
        if not binary.exists():
            if active_flavor == "cpp":
                raise RuntimeError(f"missing C++ oracle binary {binary}")
            raise RuntimeError(
                f"missing {binary}; build first: "
                "cargo build --manifest-path vmangos-rs/Cargo.toml "
                "-p mangosd -p mangos-auth (or set RIG_SERVER_BIN)"
            )
    infos = generate_confs(ad, active_flavor)
    summary = fixture_check(infos["login"], reset=True)
    for port, label in [(rig.realmd_port(), "realmd"), (WORLD_PORT, "mangosd")]:
        if port_listening(port):
            raise RuntimeError(f"port {port} ({label}) is already in use")

    timeout = int(os.environ.get("RIG_SERVER_TIMEOUT", "600"))
    procs: dict[str, subprocess.Popen] = {}
    handles = []
    try:
        for label, binary, conf, port in [
            ("realmd", realmd_bin, ad / "realmd.conf", rig.realmd_port()),
            ("mangosd", mangosd, ad / "mangosd.conf", WORLD_PORT),
        ]:
            log = (ad / f"{label}.stdout.log").open("ab")
            handles.append(log)
            # C++ mangosd quits on stdin EOF (CliRunnable: feof ->
            # StopNow), and a headless harness gives it EOF
            # immediately — feed it a pipe that never EOFs while the
            # server lives. realmd has no CLI thread; both Rust
            # daemons ignore stdin, so their argv stays as before.
            if active_flavor == "cpp" and label == "mangosd":
                argv: list[str] = [
                    "/bin/sh",
                    "-c",
                    'exec tail -f /dev/null 2>/dev/null | exec "$0" "$@"',
                    str(binary),
                    "-c",
                    str(conf),
                ]
            else:
                argv = [str(binary), "-c", str(conf)]
            proc = subprocess.Popen(
                argv,
                cwd=ad,
                stdout=log,
                stderr=subprocess.STDOUT,
                start_new_session=True,
            )
            procs[label] = proc
            wait_port(port, proc, label, 60 if label == "realmd" else timeout)
            print(f"{label} listening on {port} (pid {proc.pid})")
    except Exception:
        for proc in procs.values():
            if proc.poll() is None:
                proc.terminate()
        raise
    finally:
        for log in handles:
            log.close()

    record = {
        "pids": {k: v.pid for k, v in procs.items()},
        "flavor": active_flavor,
        "bin_dir": str(bins),
        "binaries": {"mangosd": str(mangosd), "realmd": str(realmd_bin)},
        "mangosd_conf_source": infos.get("mangosd_conf_source", ""),
        "mangosd_sha256": file_hash(mangosd),
        "realmd_sha256": file_hash(realmd_bin),
        "world_port": WORLD_PORT,
        "realmd_port": rig.realmd_port(),
        "fixture": summary,
        "started_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
    }
    pids_file(ad).write_text(json.dumps(record, indent=2) + "\n")
    print(f"server stack up; record in {pids_file(ad)}")
    return record


def _pid_gone(pid: int) -> bool:
    # When this same process started the daemons (scenario_golden),
    # an exited daemon stays a zombie child until reaped, and a plain
    # kill(pid, 0) probe keeps reporting it as alive.
    try:
        waited, _ = os.waitpid(pid, os.WNOHANG)
        if waited == pid:
            return True
    except ChildProcessError:
        pass
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return True
    except PermissionError:
        return False
    return False


def stop() -> None:
    ad = run_dir()
    path = pids_file(ad)
    if not path.exists():
        print("no server-pids.json in run dir; nothing to stop")
        return
    record = json.loads(path.read_text())
    for label, pid in record.get("pids", {}).items():
        try:
            os.killpg(pid, signal.SIGTERM)
            print(f"sent SIGTERM to {label} pgid {pid}")
        except (ProcessLookupError, PermissionError):
            print(f"{label} pid {pid} not running")
    deadline = time.time() + 15
    for label, pid in record.get("pids", {}).items():
        while time.time() < deadline and not _pid_gone(pid):
            time.sleep(0.5)
        if not _pid_gone(pid):
            try:
                os.killpg(pid, signal.SIGKILL)
                print(f"sent SIGKILL to {label} pgid {pid}")
            except (ProcessLookupError, PermissionError):
                pass
    path.unlink(missing_ok=True)
    print("server stack down")


def status() -> dict:
    ad = run_dir()
    info = login_info(ad)
    out = fixture_check(info, reset=False)
    out["ports"] = {
        "realmd": port_listening(rig.realmd_port()),
        "mangosd": port_listening(WORLD_PORT),
    }
    path = pids_file(ad)
    out["server_record"] = str(path) if path.exists() else None
    return out


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    step = sys.argv[1]
    try:
        if step == "start":
            record = start()
            print(json.dumps(record["fixture"], indent=2))
        elif step == "stop":
            stop()
        elif step in ("status", "check"):
            print(json.dumps(status(), indent=2))
        else:
            print(f"unknown step {step}")
            print(__doc__)
            return 2
    except RuntimeError as exc:
        print(f"server: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
