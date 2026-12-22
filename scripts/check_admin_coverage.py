"""Check measured operator service coverage: rules at 95%, the whole service at 80%."""
import json
from pathlib import Path
import sys

data = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
files = [(f["filename"].replace("\\", "/"), f["summary"]["lines"]) for f in data["data"][0]["files"]]
service = [f for f in files if any(part in f[0] for part in ("/crates/admin-server/src/", "/crates/admin-protocol/src/", "/crates/ops-protocol/src/"))]
rules = [f for f in service if "/admin-server/src/domain/" in f[0] or "/ops-protocol/src/" in f[0]]
for name in ("/domain/access.rs", "/domain/limits.rs", "/domain/secrets.rs", "/domain/text.rs", "/domain/lookup.rs", "/ops-protocol/src/lib.rs", "/admin-server/src/main.rs", "/bin/bootstrap_owner.rs"):
    if not any(path.endswith(name) for path, _ in service):
        raise SystemExit(f"Coverage is missing {name}")
failed = False
for name, group, minimum in [("Operator rules", rules, 95), ("Operator service", service, 80)]:
    count = sum(lines["count"] for _, lines in group)
    covered = sum(lines["covered"] for _, lines in group)
    percent = covered * 100 / count if count else 0
    print(f"{name}: {covered}/{count} lines = {percent:.2f}% (required {minimum}%)")
    failed |= percent < minimum
raise SystemExit(1 if failed else 0)
