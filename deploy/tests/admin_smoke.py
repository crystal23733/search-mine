"""Operator stack beside the game stack: real containers, networks and database roles.

Uses two newly owned Compose projects and synthetic secrets. No operator account, Google
client or Tailscale login is involved, and nothing is sent outside this computer.
"""
from concurrent.futures import ThreadPoolExecutor
import json
import re
import secrets
import shutil
import time
from urllib.parse import urlsplit

from smoke import ROOT, Smoke, require

ORIGIN = "https://liar-admin.example.ts.net"
CONSOLE = "http://admin-web:8080"
PROBE_IMAGE = "postgres:18-alpine"


class AdminSmoke(Smoke):
    def __init__(self):
        super().__init__(False)
        self.admin_project = self.project + "-admin"
        password, read_password = secrets.token_urlsafe(32), secrets.token_urlsafe(32)
        self.admin_secrets = self.folder / "admin-secrets"
        self.admin_secrets.mkdir(mode=0o700)
        operator_values = {
            "admin_db_password": password,
            "admin_database_url": f"postgres://liar_admin_auth:{password}@postgres:5432/liar",
            "admin_read_db_password": read_password,
            "admin_read_database_url": f"postgres://liar_admin_read:{read_password}@postgres:5432/liar",
            "tailscale_authkey": "synthetic-" + secrets.token_urlsafe(12),
        }
        for name, value in operator_values.items():
            path = self.admin_secrets / name
            path.write_text(value)
            path.chmod(0o444)
        self.values.update(operator_values)
        self.images = {target: f"liar-{target}:{self.project}" for target in ["admin-server", "admin-web"]}
        env = self.folder / "admin.env"
        env.write_text("\n".join([
            f"LIAR_ADMIN_ORIGIN={ORIGIN}", "LIAR_ADMIN_ENVIRONMENT=staging",
            f"LIAR_ADMIN_SECRETS_DIR={self.admin_secrets}",
            f"LIAR_SECRETS_DIR={self.secret_dir}", f"LIAR_GAME_PROJECT={self.project}", f"LIAR_TAILSCALE_STATE_DIR={self.folder}/unused",
            f"LIAR_ADMIN_SERVER_IMAGE={self.images['admin-server']}", f"LIAR_ADMIN_WEB_IMAGE={self.images['admin-web']}",
        ]) + "\n")
        self.admin = ["docker", "compose", "--env-file", str(env), "-p", self.admin_project, "-f", "deploy/admin/admin.compose.yml"]

    def admin_run(self, *args, **kwargs):
        return self.run(self.admin + list(args), **kwargs)

    def details(self, compose, service):
        cid = self.run(compose + ["ps", "--all", "--quiet", service]).stdout.decode().strip()
        return json.loads(self.run(["docker", "inspect", cid]).stdout)[0]

    def console(self, path, method="GET", headers=None, body=None):
        return self.http(self.admin, "admin-server", CONSOLE + path, method, headers, body)

    def api(self, path, body=None, device=None, **headers):
        fields = {"x-liar-admin": "1", "Origin": ORIGIN, "Content-Type": "application/json"}
        if device:
            fields["X-Forwarded-For"] = device
        fields.update({name.replace("_", "-"): value for name, value in headers.items()})
        method = "GET" if body is None else "POST"
        return self.console("/api" + path, method, fields, body)

    def build_images(self):
        self.stage("Building the operator images and the game server image")
        self.results["context_files"] = self.check_context("deploy/admin/Dockerfile.dockerignore", manifest_only="apps/web")
        operator = lambda target: ["docker", "build", "--target", target, "-f", "deploy/admin/Dockerfile", "-t", self.images[target], "."]
        game = ["docker", "build", "--target", "server", "-f", "deploy/Dockerfile", "-t", self.server_image, "."]
        with ThreadPoolExecutor(3) as pool:
            jobs = [pool.submit(self.run, args, timeout=1500) for args in [operator("admin-web"), operator("admin-server"), game]]
            for job in jobs:
                job.result()
        for target, image in self.images.items():
            info = self.run(["docker", "image", "inspect", image]).stdout.decode()
            require(not any(value in info for value in self.values.values()), "A secret appeared in an image")
            self.results[target + "_image"] = json.loads(info)[0]["Id"]
        listing = self.run(["docker", "run", "--rm", "--network", "none", "--entrypoint", "find", self.images["admin-web"], "/usr/share/nginx/html", "-type", "f"]).stdout.decode()
        require("/assets/" in listing and ".map" not in listing, "Unexpected console files")

    def configuration(self):
        self.stage("Checking that both Compose files describe separate, unpublished stacks")
        default = json.loads(self.admin_run("config", "--format", "json").stdout)
        require(set(default["services"]) == {"admin-server", "admin-web"}, "Tailscale and setup steps must be explicit")
        config = json.loads(self.admin_run("--profile", "tailnet", "--profile", "setup", "config", "--format", "json").stdout)
        services = config["services"]
        for service in services.values():
            require(not service.get("ports") and not service.get("privileged") and "network_mode" not in service, "The console must not be published")
            require(service.get("read_only") and service.get("cap_drop") == ["ALL"] and service.get("security_opt") == ["no-new-privileges:true"], "Container hardening is missing")
            require(service.get("user", "").split(":")[0] not in ["", "0", "root"], "A service runs as root")
            require(not any("docker.sock" in volume.get("source", "") for volume in service.get("volumes", [])), "Docker control must stay on the host")
        networks = {name: set(service["networks"]) for name, service in services.items()}
        require(networks == {
            # The API has no way out: passkeys are checked here, with nobody else to ask.
            "admin-server": {"mgmt", "admin_db", "ops"}, "admin-web": {"mgmt"}, "tailscale": {"mgmt", "ts_outbound"},
            "db-setup": {"admin_db"}, "bootstrap-owner": {"admin_db"},
        }, "Operator networks differ from the reviewed boundary")
        require(config["networks"]["mgmt"].get("internal"), "The management network must be internal")
        given = {name: {item["source"] for item in service.get("secrets", [])} for name, service in services.items()}
        require(given["tailscale"] == {"tailscale_authkey"} and given["admin-web"] == set(), "The entrance must not hold service secrets")
        require(not given["admin-server"] & {"db_admin_password", "db_owner_password"}, "The API must not hold owner credentials")
        require("ops_keys" in given["admin-server"] and all("ops_keys" not in given[name] for name in given if name != "admin-server"), "Only the API signs listener requests")
        require(services["admin-server"]["environment"]["LIAR_ADMIN_BIND"] == "admin-api:3100", "The API must answer on the management network only")
        require(config["networks"]["ops"].get("external"), "The ops network belongs to the game stack")
        serve = json.loads((ROOT / "deploy/admin/tailscale-serve.json").read_text())
        require(set(serve) == {"TCP", "Web"} and serve["TCP"] == {"443": {"HTTPS": True}}, "Serve must stay private HTTPS, without Funnel")
        require([site["Handlers"] for site in serve["Web"].values()] == [{"/": {"Proxy": CONSOLE}}], "Serve must reach the console only")
        game = json.loads(self.compose_run("--profile", "tunnel", "config", "--format", "json").stdout)
        members = {name for name, service in game["services"].items() if "admin_db" in service["networks"]}
        require(members == {"postgres"} and game["networks"]["admin_db"].get("internal"), "Only PostgreSQL may join the operators' database network")
        members = {name for name, service in game["services"].items() if "ops" in service["networks"]}
        require(members == {"server"} and game["networks"]["ops"].get("internal"), "Only the game server may join the ops network")
        self.results["configuration"] = True

    def start(self):
        self.stage("Starting the game, preparing the operator role and starting the console")
        self.compose_run("up", "-d", "--wait", "--wait-timeout", "180", "server", timeout=200)
        self.admin_run("run", "--rm", "db-setup")
        # A host administrator may repeat the step after a password change.
        self.admin_run("run", "--rm", "db-setup")
        self.admin_run("up", "-d", "--wait", "--wait-timeout", "120", timeout=150)
        for service in ["admin-server", "admin-web"]:
            info = self.details(self.admin, service)
            require(not info["HostConfig"]["PortBindings"] and info["HostConfig"]["ReadonlyRootfs"], "Runtime isolation differs from the file")
        self.results["started"] = True

    def addresses(self, compose, service, network=None):
        found = self.details(compose, service)["NetworkSettings"]["Networks"]
        return [value["IPAddress"] for name, value in found.items() if network in (None, name)]

    def reaches(self, network, addresses, port):
        checks = "; ".join(f"nc -z -w 2 {address} {port} && echo open" for address in addresses)
        result = self.run(["docker", "run", "--rm", "--network", network, "--read-only", "--cap-drop", "ALL", "--tmpfs", "/var/lib/postgresql",
                           "--entrypoint", "sh", PROBE_IMAGE, "-c", checks + "; echo done"])
        words = result.stdout.decode().split()
        require(words[-1:] == ["done"], "The network probe did not finish")
        return "open" in words

    def networks(self):
        self.stage("Checking allowed and refused connections by container address")
        game, admin = self.project + "_", self.admin_project + "_"
        api, page = self.addresses(self.admin, "admin-server"), self.addresses(self.admin, "admin-web")
        server, database = self.addresses(self.compose, "server"), self.addresses(self.compose, "postgres")
        listener = self.addresses(self.compose, "server", game + "ops")
        require(len(listener) == 1, "The game server has no ops address")
        checks = [
            # The probe itself works, so a refusal below means something.
            (True, admin + "mgmt", api, 3100), (True, admin + "mgmt", page, 8080),
            (True, game + "admin_db", database, 5432), (True, game + "app", server, 3000),
            # Public zones never reach the console.
            (False, game + "app", api + page, 3100), (False, game + "app", api + page, 8080),
            (False, game + "outbound", api + page, 3100), (False, game + "db", api + page, 3100),
            # The entrance reaches neither the database nor the game, and the API not the game.
            (False, admin + "mgmt", database, 5432), (False, admin + "mgmt", server, 3000),
            (False, game + "admin_db", server, 3000),
            # The private listener is open on the ops network and on no other address.
            (True, game + "ops", listener, 3100), (False, game + "app", server, 3100),
            (False, game + "db", server, 3100), (False, game + "outbound", server, 3100),
            # Sharing the ops network does not let the game side reach the console.
            (False, game + "ops", api + page, 3100), (False, game + "ops", api + page, 8080),
        ]
        with ThreadPoolExecutor(6) as pool:
            answers = list(pool.map(lambda check: self.reaches(*check[1:]), checks))
        for (expected, network, _, port), actual in zip(checks, answers):
            require(actual == expected, f"Port {port} from {network.removeprefix(self.project)}: expected {'open' if expected else 'closed'}")
        self.results["network_boundary"] = len(checks)
        # Across the two stacks: the API's own container, the shared key file, a signed read.
        self.results["ops_listener"] = self.ops_listener(self.admin, "admin-server")

    def operator_sql(self, query, okay=True, role="liar_admin_auth", secret="admin_db_password"):
        script = (f"PGPASSWORD=$(cat /run/secrets/{secret}); export PGPASSWORD; "
                  f"exec psql --no-psqlrc -h postgres -U {role} -d liar -At -v ON_ERROR_STOP=1")
        return self.admin_run("run", "--rm", "-T", "--entrypoint", "sh", "db-setup", "-c", script, data=query.encode(), okay=okay)

    def read_sql(self, query, okay=True):
        return self.operator_sql(query, okay, "liar_admin_read", "admin_read_db_password")

    def roles(self):
        self.stage("Checking that neither database role can cross into the other's data")
        require(self.operator_sql("SELECT count(*) FROM ops_admin.operators;").stdout.strip() == b"0", "The operator role cannot read its own data")
        # Audit rows leave only through the owner's function, a year after they were written.
        require(self.operator_sql("SELECT ops_admin.purge_expired_audit(1000);").stdout.strip() == b"0", "The operator role cannot run the audit purge")
        for query in ["SELECT count(*) FROM public.auth_accounts;", "SELECT count(*) FROM public._sqlx_migrations;", "CREATE TABLE ops_admin.x(id int);",
                      "CREATE TABLE public.x(id int);", "DELETE FROM ops_admin.operator_audit_events;", "UPDATE ops_admin.operator_audit_events SET outcome='failed';"]:
            result = self.operator_sql(query, okay=False)
            require(result.returncode != 0 and b"permission denied" in result.stderr, "The operator role exceeded its grants")
        result = self.sql("SELECT count(*) FROM ops_admin.operators;", app=True, okay=False)
        require(result.returncode != 0 and b"permission denied" in result.stderr, "The game role reached operator data")
        flags = self.sql("SELECT rolsuper,rolcreatedb,rolcreaterole,rolreplication,rolbypassrls,rolconnlimit FROM pg_roles WHERE rolname='liar_admin_auth';").stdout.strip()
        require(flags == b"f|f|f|f|f|8", "The operator role has unexpected attributes")
        # The second role sees the reviewed views and nothing else, and cannot write even there.
        require(self.read_sql("SELECT count(*) >= 0 FROM ops_read.metrics;").stdout.strip() == b"t", "The read role cannot read its views")
        for query in ["SELECT count(*) FROM public.auth_accounts;", "SELECT count(*) FROM public.auth_identities;",
                      "SELECT count(*) FROM ops_admin.operators;", "SELECT ops_admin.purge_expired_audit(1);", "CREATE TABLE ops_read.x(id int);",
                      "CREATE TEMP TABLE x(id int);"]:
            result = self.read_sql(query, okay=False)
            require(result.returncode != 0 and (b"permission denied" in result.stderr or b"read-only transaction" in result.stderr),
                    "The read role exceeded its grants")
        flags = self.sql("SELECT rolsuper,rolcreatedb,rolcreaterole,rolreplication,rolbypassrls,rolconnlimit,"
                         "'default_transaction_read_only=on'=ANY(rolconfig) FROM pg_roles WHERE rolname='liar_admin_read';").stdout.strip()
        require(flags == b"f|f|f|f|f|6|t", "The read role has unexpected attributes")
        self.results["database_roles"] = True

    def pages(self):
        self.stage("Checking the console's pages, headers and API through its nginx")
        for path in ["/", "/operators", "/login?result=denied"]:
            status, headers, body = self.console(path)
            require(status == 200 and b'<div id="app">' in body, "The console page is missing")
            require(headers["cache-control"] == ["no-store"] and headers["x-frame-options"] == ["DENY"], "Page headers differ")
            require("default-src 'none'" in headers["content-security-policy"][0] and headers["referrer-policy"] == ["no-referrer"], "Page policy differs")
            require(headers.get("strict-transport-security") == ["max-age=31536000"] and headers.get("cross-origin-opener-policy") == ["same-origin"], "The console is not HTTPS-only and isolated")
            features = headers.get("permissions-policy", [""])
            require(len(features) == 1 and "camera=()" in features[0] and "publickey-credentials-get=(self)" in features[0] and "clipboard-write=(self)" in features[0], "The console's feature policy differs")
        asset = re.search(rb'src="(/assets/[^"]+\.js)"', body).group(1).decode()
        status, headers, _ = self.console(asset)
        require(status == 200 and "immutable" in headers["cache-control"][0] and "javascript" in headers["content-type"][0], "The console script is not served")
        for path in ["/assets/missing.js", "/.env", "/index.html", "/service-worker.js", "/nginx.conf"]:
            status, headers, _ = self.console(path)
            require(status == 404 and headers["cache-control"] == ["no-store"], "An unknown file was served")
        require(self.console("/", "POST", body="x")[0] in [403, 405], "The page accepted a write")
        status, headers, body = self.api("/entry")
        require(status == 200 and json.loads(body) == {"environment": "staging"}, "The console cannot reach its API")
        for name in ["cache-control", "referrer-policy", "x-content-type-options", "strict-transport-security", "cross-origin-opener-policy", "permissions-policy"]:
            require(len(headers.get(name, [])) == 1, "A header was sent twice")
        require(self.console("/api/entry")[0] == 403, "A request without the operator header was accepted")
        require(self.api("/auth/passkey/assert/options", "", Origin="https://sweeper.example.test")[0] == 403, "Another origin was accepted")
        require(self.api("/session")[0] == 401, "The API answered without a session")
        self.results["pages_and_headers"] = True

    def sign_in(self):
        self.stage("Checking the first owner's code, the passkey challenge and the sign-in limit")
        codes = [self.admin_run("run", "--rm", "-T", "bootstrap-owner").stdout.decode().strip() for _ in range(2)]
        self.values["bootstrap"] = codes[1]
        redeem = lambda code: self.api("/auth/invitations/redeem", json.dumps({"code": code}), device="100.64.0.9")
        require(redeem(codes[0])[0] == 400, "A replaced bootstrap code still works")
        status, headers, _ = redeem(codes[1])
        require(status == 204, "The bootstrap code was refused")
        cookie = headers["set-cookie"][0]
        require(cookie.startswith("__Host-") and "Secure" in cookie and "HttpOnly" in cookie and "SameSite=Strict" in cookie, "The flow cookie is not protected")
        status, _, body = self.api("/auth/passkey/assert/options", "", device="100.64.0.8")
        challenge = json.loads(body)["options"]["publicKey"]
        require(status == 200 and challenge["rpId"] == urlsplit(ORIGIN).hostname, "The passkey challenge names another site")
        require(not challenge.get("allowCredentials"), "The sign-in challenge names who may answer")
        attempt = lambda **headers: self.api("/auth/passkey/assert/options", "", **headers)[0]
        first = [attempt(device="100.64.0.1") for _ in range(11)]
        require(first == [200] * 10 + [429], "The sign-in limit does not count one device")
        require(attempt(device="100.64.0.2") == 200, "One device's limit stopped another device")
        require(attempt(device="100.64.0.1", X_Real_IP="100.64.0.3") == 429, "A client chose its own address")
        logs = self.admin_run("logs", "--no-color").stdout.decode(errors="replace")
        leaked = [value for value in [*self.values.values(), *codes, "100.64.0.1"] if value in logs]
        require(not leaked, "A log contains a secret, a one-time code or an address")
        # The retention pass at start, among others, ran with the grants the console was given.
        require("operator storage failed: 42501" not in logs, "The console was refused something its grants allow")
        self.results["sign_in_boundary"] = True

    def game_ready(self):
        return self.http(self.compose, "server", "http://127.0.0.1:3000/health/ready")[0]

    def independence(self):
        self.stage("Stopping each stack while the other keeps running")
        before = self.details(self.compose, "server")["State"]["StartedAt"]
        self.admin_run("stop", timeout=60)
        require(self.details(self.admin, "admin-server")["State"]["ExitCode"] == 0, "The operator API did not stop cleanly")
        require(self.game_ready() == 200 and self.details(self.compose, "server")["State"]["StartedAt"] == before, "Stopping the console disturbed the game")
        self.admin_run("up", "-d", "--wait", "--wait-timeout", "120", timeout=150)
        require(self.details(self.compose, "server")["State"]["StartedAt"] == before, "Starting the console restarted the game")
        self.compose_run("stop", "server", timeout=60)
        require(self.api("/entry")[0] == 200 and self.http(self.admin, "admin-server", "http://admin-api:3100/health/ready")[0] == 204, "The console depends on the game server")
        self.results["independent_stacks"] = True

    def entrance(self):
        self.stage("Starting the Tailscale container without internet or a login")
        overlay = self.folder / "tailscale.yml"
        # An internal network only: this test must not contact Tailscale's service.
        overlay.write_text("services:\n  tailscale:\n    networks: !override [mgmt]\n    volumes: !override\n"
                           f"      - {ROOT / 'deploy/admin/tailscale-serve.json'}:/config/tailscale-serve.json:ro\n"
                           "    tmpfs: ['/var/lib/tailscale:size=16m,uid=10001,gid=10001,mode=0700']\n")
        entrance = self.admin + ["-f", str(overlay), "--profile", "tailnet"]
        self.run(entrance + ["up", "-d", "--no-deps", "tailscale"])
        deadline = time.monotonic() + 30
        while True:
            status = self.run(entrance + ["exec", "-T", "tailscale", "tailscale", "--socket=/tmp/tailscaled.sock", "status"], okay=False)
            if b"Logged out" in status.stdout + status.stderr:
                break
            require(time.monotonic() < deadline, "The Tailscale daemon did not start with these restrictions")
            time.sleep(1)
        info = self.details(entrance, "tailscale")
        require(set(info["NetworkSettings"]["Networks"]) == {self.admin_project + "_mgmt"}, "The test container must stay offline")
        logs = self.run(entrance + ["logs", "--no-color", "tailscale"]).stdout.decode(errors="replace")
        require(self.values["tailscale_authkey"] not in logs, "The Tailscale key reached a log")
        self.results["restricted_tailscale_start"] = True

    def cleanup(self):
        try:
            down = self.admin + ["--profile", "tailnet", "--profile", "setup", "down", "--timeout", "5", "--volumes", "--remove-orphans"]
            self.run(down, okay=False, timeout=60)
            for kind in ["container", "network", "volume"]:
                everything = ["--all"] if kind == "container" else []
                listing = self.run(["docker", kind, "ls", "--quiet", *everything, "--filter", "label=com.docker.compose.project=" + self.admin_project], okay=False)
                require(listing.returncode == 0 and not listing.stdout.strip(), "Owned operator fixture cleanup is incomplete")
            shutil.rmtree(self.admin_secrets)
        finally:
            super().cleanup()


def main():
    (ROOT / ".tmp").mkdir(exist_ok=True)
    smoke = AdminSmoke()
    try:
        smoke.configuration()
        smoke.build_images()
        smoke.start()
        smoke.networks()
        smoke.roles()
        smoke.pages()
        smoke.sign_in()
        smoke.independence()
        smoke.entrance()
        smoke.results["status"] = "passed"
        print("Operator deployment smoke PASS", flush=True)
    finally:
        smoke.cleanup()


if __name__ == "__main__":
    main()
