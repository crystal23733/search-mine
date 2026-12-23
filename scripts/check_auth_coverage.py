"""Check measured server domain and whole server line coverage, including entry points."""
import json
from pathlib import Path
import sys

data = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
server = [f for f in data["data"][0]["files"] if "/crates/server/src/" in f["filename"].replace("\\", "/")]
domain = [f for f in server if f["filename"].replace("\\", "/").endswith(("/auth/model.rs", "/auth/service.rs"))]
match_domain = [f for f in server if f["filename"].replace("\\", "/").endswith("/online/state.rs")]
lobby_domain = [f for f in server if f["filename"].replace("\\", "/").endswith("/lobby/policy.rs")]
rooms_domain = [f for f in server if f["filename"].replace("\\", "/").endswith(("/rooms/mod.rs", "/rooms/projection.rs"))]
result_domain = [f for f in server if f["filename"].replace("\\", "/").endswith("/results/model.rs")]
daily_domain = [f for f in server if f["filename"].replace("\\", "/").endswith(("/daily/model.rs", "/daily/records.rs", "/daily/boundary.rs", "/daily/service.rs", "/daily/timing.rs", "/daily/tickets.rs", "/daily/rankings.rs"))]
event_domain = [f for f in server if f["filename"].replace("\\", "/").endswith(("/events/model.rs", "/events/policy.rs", "/events/metrics.rs", "/events/metric_reader.rs", "/events/aggregates.rs", "/events/optional_model.rs"))]
consent_domain = [f for f in server if f["filename"].replace("\\", "/").endswith(("/consent/model.rs", "/consent/view.rs", "/consent/tcf.rs"))]
me_domain = [f for f in server if f["filename"].replace("\\", "/").endswith("/me/model.rs")]
recovery_domain = [f for f in server if f["filename"].replace("\\", "/").endswith("/recovery/model.rs")]
operations_domain = [f for f in server if f["filename"].replace("\\", "/").endswith(("/operations/job_runs.rs", "/operations/commands.rs"))]
reports_domain = [f for f in server if f["filename"].replace("\\", "/").endswith(("/reports/mod.rs", "/reports/rate.rs"))]
if len(rooms_domain) != 2 or len(recovery_domain) != 1 or len(operations_domain) != 2 or len(reports_domain) != 2 or len(me_domain) != 1 or len(domain) != 2 or len(match_domain) != 1 or len(lobby_domain) != 1 or len(result_domain) != 1 or len(daily_domain) != 7 or len(event_domain) != 6 or len(consent_domain) != 3 or not any(f["filename"].endswith("main.rs") for f in server) or not any(f["filename"].endswith("migrate.rs") for f in server) or not any(f["filename"].replace("\\", "/").endswith("/bin/recovery.rs") for f in server) or not any(f["filename"].replace("\\", "/").endswith("/bin/metrics.rs") for f in server):
    raise SystemExit("Coverage is missing domain or executable entry points")
failed = False
for name, files, minimum in [("Auth domain", domain, 95), ("Match domain", match_domain, 95), ("Lobby domain", lobby_domain, 95), ("Rooms domain", rooms_domain, 95), ("Result domain", result_domain, 95), ("Daily domain", daily_domain, 95), ("Event domain", event_domain, 95), ("Consent domain", consent_domain, 95), ("Me domain", me_domain, 95), ("Recovery domain", recovery_domain, 95), ("Operations domain", operations_domain, 95), ("Reports domain", reports_domain, 95), ("Whole server", server, 80)]:
    count = sum(f["summary"]["lines"]["count"] for f in files)
    covered = sum(f["summary"]["lines"]["covered"] for f in files)
    percent = covered * 100 / count if count else 0
    print(f"{name}: {covered}/{count} lines = {percent:.2f}% (required {minimum}%)")
    failed |= percent < minimum
raise SystemExit(1 if failed else 0)
