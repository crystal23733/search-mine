"""Operator entry point for the existing Compose projects."""
import argparse
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
STACKS = ("game", "public", "admin")
ACTIONS = ("status", "logs", "build", "start", "stop", "finish", "setup", "bootstrap")


def run(command, *, capture=False):
    # Operator files, not inherited Compose profiles or shell variables, define the stack.
    environment = {key: value for key, value in os.environ.items()
                   if not key.upper().startswith(("COMPOSE_", "LIAR_", "VITE_"))}
    result = subprocess.run(command, cwd=ROOT, env=environment, check=True,
                            stdout=subprocess.PIPE if capture else None,
                            stderr=subprocess.PIPE if capture else None)
    return result.stdout


def compose(config, stack):
    if not config.is_absolute() or config.resolve().is_relative_to(ROOT):
        raise ValueError("Use an absolute configuration directory outside the repository.")
    admin = stack == "admin"
    env = config / ("admin.env" if admin else "runtime.env")
    files = [ROOT / ("deploy/admin/admin.compose.yml" if admin else "deploy/compose.yml")]
    if stack == "public":
        files.append(config / "providers.yml")
    for path in [env, *files]:
        if not path.is_file():
            raise ValueError(f"Missing configuration file: {path}")
    command = ["docker", "compose", "--env-file", str(env)]
    for path in files:
        command.extend(["-f", str(path)])
    if stack != "game":
        command.extend(["--profile", "tailnet" if admin else "tunnel"])
    return command


def execute(config, stack, action):
    if stack not in STACKS or action not in ACTIONS:
        raise ValueError("Unknown stack or action.")
    if action in ("setup", "bootstrap") and stack != "admin":
        raise ValueError("Only admin supports setup and bootstrap.")
    if action == "finish" and stack == "admin":
        raise ValueError("Use admin stop for the operator console.")
    command = compose(config, stack)
    if action == "start":
        run([*command, "config", "--quiet"], capture=True)
        run([*command, "up", "-d", "--wait", "--no-build"])
    elif action == "status":
        run([*command, "ps", "-a"])
    elif action == "logs":
        run([*command, "logs", "--tail", "100", "--follow"])
    elif action == "build":
        run([*command, "build", "--pull"])
    elif action in ("setup", "bootstrap"):
        job = "db-setup" if action == "setup" else "bootstrap-owner"
        run([*command, "run", "--rm", job])
    elif action == "stop" and stack != "admin":
        run([*command, "stop", "server"])
        print("Check the server shutdown and saved results before running finish.")
    else:
        if action == "finish" and run([*command, "ps", "-q", "--status", "running", "server"],
                                      capture=True).strip():
            raise ValueError("Game server is still running. Run stop first.")
        run([*command, "stop"])


def main():
    parser = argparse.ArgumentParser(description="Liar Minesweeper deployment")
    parser.add_argument("stack", nargs="?", choices=STACKS)
    parser.add_argument("action", nargs="?", choices=ACTIONS, default="status")
    parser.add_argument("--env-dir", type=Path, default=os.environ.get("LIAR_CONFIG_DIR"))
    args = parser.parse_args()
    if args.stack is None:
        print("game = internal game, public = game + Cloudflare, admin = Tailscale")
        args.stack = input("Stack (game / public / admin): ").strip()
        args.action = input("Action (status / logs / build / start / stop / finish / setup / bootstrap): ").strip()
    if not args.env_dir:
        if sys.platform == "win32":
            args.env_dir = Path(input("Absolute path to the operator configuration directory: ").strip())
        else:
            args.env_dir = Path("/secure/liar")
    execute(args.env_dir, args.stack, args.action)


if __name__ == "__main__":
    try:
        main()
    except (EOFError, OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"Deployment failed: {error}", file=sys.stderr)
        sys.exit(1)
    except KeyboardInterrupt:
        sys.exit(130)
