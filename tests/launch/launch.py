"""Manual playtest and operator console. No production configuration is read."""
import argparse
import ipaddress
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import time
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / ".tmp/playtest"
WEB = ROOT / "apps/web"
VITE = ROOT / "node_modules/vite/bin/vite.js"
CONFIG = ROOT / "tests/launch/vite.config.ts"
PORTS = {"game": (3001, 8443), "admin": (3003, 8444)}


def database(service):
    name = "54330/liar_playtest" if service == "game" else "54329/liar_test"
    return "postgres://liar_test:development-only@127.0.0.1:" + name


def bind_address(value):
    address = ipaddress.IPv4Address(value)
    networks = ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")
    if value != "127.0.0.1" and not any(address in ipaddress.IPv4Network(n) for n in networks):
        raise ValueError("Use 127.0.0.1 or the host's private IPv4 address.")
    return str(address)


def game_settings(args):
    host = bind_address(args.host)
    if not 1024 <= args.port <= 65535 or args.port in (3001, 3003, 8444, 54329, 54330):
        raise ValueError("Choose an available game HTTPS port.")
    if host == "127.0.0.1":
        if args.name or args.cert or args.key:
            raise ValueError("Use --host with a private address for LAN certificates.")
        name = "localhost"
        cert = ROOT / "tests/fixtures/https/localhost-test-only.pem"
        key = cert.with_suffix(".key")
    else:
        name, cert, key = args.name, args.cert, args.key
        if not name or not re.fullmatch(r"[a-zA-Z0-9-]+(?:\.[a-zA-Z0-9-]+)+", name):
            raise ValueError("Set --name to the certificate's DNS name.")
        if not cert or not key or not cert.is_file() or not key.is_file():
            raise ValueError("LAN requires --cert and --key for the specified name.")
        if not cert.is_absolute() or not key.is_absolute():
            raise ValueError("Use absolute paths for the LAN certificate and private key.")
    return {
        "LIAR_PLAYTEST_BIND": host,
        "LIAR_PLAYTEST_ORIGIN": f"https://{name.lower()}:{args.port}",
        "LIAR_PLAYTEST_CERT": str(cert),
        "LIAR_PLAYTEST_KEY": str(key),
    }


def compose(service):
    file = "tests/launch/game.compose.yml" if service == "game" else "tests/compose.postgres.yml"
    return ["docker", "compose", "-f", file]


def environment(service):
    env = {k: v for k, v in os.environ.items()
           if not k.upper().startswith(("LIAR_", "VITE_", "COMPOSE_", "DATABASE_URL",
                                        "MIGRATION_DATABASE_URL", "CARGO_TARGET_DIR"))}
    env["DATABASE_URL"] = database(service)
    return env


def run(command, env, cwd=ROOT):
    if sys.platform == "win32" and command[0] == "yarn":
        # Windows installations usually expose Yarn through a .cmd shim.
        yarn = shutil.which("yarn", path=env["PATH"])
        if not yarn:
            raise ValueError("Yarn 4 is required.")
        command = [yarn, *command[1:]]
    subprocess.run(command, env=env, cwd=cwd, check=True)


def check_ports(service, host, web_port):
    api, web = PORTS[service]
    for address, port in (("127.0.0.1", api), (host, web_port or web)):
        with socket.socket() as probe:
            try:
                probe.bind((address, port))
            except OSError as error:
                hint = " Try game --port 8445." if service == "game" and port == web_port else ""
                raise ValueError(f"Cannot listen on {address}:{port}: {error}.{hint}") from error


def wait_for_game(process):
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise ValueError("Game API exited before it was ready.")
        try:
            with urlopen("http://127.0.0.1:3001/api/v1/auth/bootstrap", timeout=1) as reply:
                if reply.status == 200:
                    return
        except OSError:
            time.sleep(0.25)
    raise ValueError("Game API failed to start on port 3001.")


def stop_child(child):
    if child.poll() is not None:
        return
    child.terminate()
    try:
        child.wait(timeout=8)
    except subprocess.TimeoutExpired:
        child.kill()
        child.wait()


def start_game(env):
    WORK.mkdir(parents=True, exist_ok=True, mode=0o700)
    keys = WORK / "auth-keys.bin"
    if not keys.exists():
        with os.fdopen(os.open(keys, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as file:
            file.write(os.urandom(96))
    env["LIAR_PLAYTEST_KEYS"] = str(keys)
    run(["cargo", "run", "--locked", "-p", "liar-server", "--bin", "migrate"],
        {**env, "MIGRATION_DATABASE_URL": env["DATABASE_URL"]})
    run(["cargo", "build", "--locked", "-p", "liar-server", "--example", "auth_fixture"], env)
    run(["yarn", "wasm:build"], env)
    run(["node", str(VITE), "build", "--config", str(CONFIG)], env, WEB)
    binary = "auth_fixture.exe" if sys.platform == "win32" else "auth_fixture"
    game = subprocess.Popen([str(ROOT / "target/debug/examples" / binary), "--playtest"],
                            cwd=ROOT, env=env)
    try:
        wait_for_game(game)
        print(f"Game: {env['LIAR_PLAYTEST_ORIGIN']}/ko/  |  Ctrl+C to stop", flush=True)
        run(["node", str(VITE), "preview", "--config", str(CONFIG)], env, WEB)
    finally:
        stop_child(game)


def start_admin(env):
    run(["yarn", "build:admin"], env)
    print("Admin: https://localhost:8444/  |  Ctrl+C to stop", flush=True)
    print("First owner: curl -k -X POST https://localhost:8444/__fixture/bootstrap", flush=True)
    run(["node", "scripts/start-admin-fixture.mjs"], env)


def main():
    parser = argparse.ArgumentParser(description="Liar Minesweeper test network")
    parser.add_argument("service", nargs="?", choices=PORTS)
    parser.add_argument("action", nargs="?", choices=("start", "status", "logs", "stop-db"),
                        default="start")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8443, help="Game HTTPS port (default 8443)")
    parser.add_argument("--name")
    parser.add_argument("--cert", type=Path)
    parser.add_argument("--key", type=Path)
    args = parser.parse_args()
    if args.service is None:
        args.service = input("Test (game / admin): ").strip()
        if args.service not in PORTS:
            raise ValueError("Select game or admin.")
        if args.service == "game" and args.action == "start":
            args.port = int(input(f"Game HTTPS port [{args.port}]: ").strip() or args.port)
    service = args.service
    env = environment(service)
    command = compose(service)
    if args.action == "status":
        api_port, web_port = PORTS[service]
        for address, port in (("127.0.0.1", api_port),
                              (args.host, args.port) if service == "game" else ("127.0.0.1", web_port)):
            with socket.socket() as probe:
                probe.settimeout(1)
                active = probe.connect_ex((bind_address(address), port)) == 0
                print(f"{address}:{port} {'in use' if active else 'free'}")
        run([*command, "ps", "-a"], env)
    elif args.action == "logs":
        run([*command, "logs", "--tail", "100", "--follow"], env)
    elif args.action == "stop-db":
        run([*command, "stop", "postgres"], env)
    else:
        if service == "game":
            env.update(game_settings(args))
        elif args.host != "127.0.0.1" or args.name or args.cert or args.key or args.port != 8443:
            raise ValueError("The operator test console is local only.")
        check_ports(service, args.host, args.port if service == "game" else None)
        run([*command, "up", "-d", "--wait"], env)
        if service == "game":
            start_game(env)
        else:
            start_admin(env)


if __name__ == "__main__":
    try:
        main()
    except (EOFError, OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"Test launch failed: {error}", file=sys.stderr)
        sys.exit(1)
    except KeyboardInterrupt:
        sys.exit(130)
