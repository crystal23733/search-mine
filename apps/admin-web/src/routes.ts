import type { Permission } from "@liar/admin-protocol";
import type { MessageKey } from "./services/i18n";

export interface Route {
  path: string;
  label: MessageKey;
  permission: Permission;
  /** A count read in the background and shown next to the menu entry. */
  badge?: "open_reports";
}
/** Only screens that exist are listed; later stages add theirs here. */
export const MENU: { label: MessageKey; routes: Route[] }[] = [
  {
    label: "nav.operations",
    routes: [
      {
        path: "/dashboard",
        label: "nav.dashboard",
        permission: "read_operations",
      },
      { path: "/live", label: "nav.live", permission: "read_operations" },
      { path: "/notices", label: "nav.notices", permission: "read_operations" },
      {
        path: "/maintenance",
        label: "nav.maintenance",
        permission: "read_operations",
      },
      {
        path: "/switches",
        label: "nav.switches",
        permission: "read_operations",
      },
    ],
  },
  {
    label: "nav.players_group",
    routes: [
      { path: "/players", label: "nav.players", permission: "read_players" },
      {
        path: "/reports",
        label: "nav.reports",
        permission: "read_players",
        badge: "open_reports",
      },
      { path: "/dailies", label: "nav.dailies", permission: "read_players" },
    ],
  },
  {
    label: "nav.records",
    routes: [
      { path: "/jobs", label: "nav.jobs", permission: "read_operations" },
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
export const HOME = "/dashboard";
export const ME = "/me";

/** Detail screens open from a list and belong to its menu entry. */
const DETAILS: { prefix: string; screen: Screen; under: string }[] = [
  { prefix: "/players/", screen: "player", under: "/players" },
  { prefix: "/matches/", screen: "match", under: "/players" },
];
export type Screen =
  | "dashboard"
  | "live"
  | "notices"
  | "maintenance"
  | "switches"
  | "players"
  | "reports"
  | "dailies"
  | "jobs"
  | "audit"
  | "operators"
  | "me"
  | "player"
  | "match";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const ROUTES = MENU.flatMap((group) => group.routes);

export interface Resolved {
  /** The menu entry that is marked as the current page. */
  route: Route;
  screen: Screen;
  id?: string;
}

/** Only addresses this console makes are opened; anything else is "not found". */
export function resolve(path: string): Resolved | undefined {
  const route = ROUTES.find((item) => item.path === path);
  if (route) return { route, screen: path.slice(1) as Screen };
  for (const detail of DETAILS) {
    if (!path.startsWith(detail.prefix)) continue;
    const id = path.slice(detail.prefix.length);
    const under = ROUTES.find((item) => item.path === detail.under);
    if (UUID.test(id) && under)
      return { route: under, screen: detail.screen, id };
  }
  return undefined;
}
export const playerPath = (id: string) => `/players/${id}`;
export const matchPath = (id: string) => `/matches/${id}`;
