import type { Permission } from "@liar/admin-protocol";
import type { MessageKey } from "./services/i18n";

export interface Route {
  path: string;
  label: MessageKey;
  permission: Permission;
}
/** Only screens that exist are listed; later stages add theirs here. */
export const MENU: { label: MessageKey; routes: Route[] }[] = [
  {
    label: "nav.records",
    routes: [
      { path: "/audit", label: "nav.audit", permission: "read_own_audit" },
    ],
  },
  {
    label: "nav.manage",
    routes: [
      {
        path: "/operators",
        label: "nav.operators",
        permission: "read_operators",
      },
      { path: "/me", label: "nav.me", permission: "read_own_access" },
    ],
  },
];
export const HOME = "/me";
