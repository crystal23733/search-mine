import type { AuditOutcome, Environment, Role } from "@liar/admin-protocol";
import { useAdmin } from "../context";

export function EnvironmentBadge({
  environment,
}: {
  environment: Environment;
}) {
  const { t } = useAdmin();
  return (
    <span class={`badge badge--${environment}`}>{t(`env.${environment}`)}</span>
  );
}
export function NetworkBadge({ environment }: { environment: Environment }) {
  const { t } = useAdmin();
  return (
    <span class="badge badge--plain">
      {t(environment === "development" ? "network.local" : "network.private")}
    </span>
  );
}
export function RoleBadge({ role }: { role: Role }) {
  return <span class={`badge badge--${role}`}>{role}</span>;
}
export function OutcomeText({ outcome }: { outcome: AuditOutcome }) {
  const { t } = useAdmin();
  return (
    <span class={`outcome outcome--${outcome}`}>{t(`outcome.${outcome}`)}</span>
  );
}
