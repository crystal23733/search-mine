import { useEffect, useState } from "preact/hooks";
import type { ComponentType } from "preact";
import type { MessageKey } from "../services/i18n";
import { useUi } from "../ui/context";

/** Screens read when their route is entered, each with the title shown while it loads. */
const SCREENS = {
  practice: {
    title: "match.title",
    load: () => import("./MatchPage").then((module) => module.MatchPage),
  },
  tutorial: {
    title: "tutorial.title",
    load: () => import("./TutorialPage").then((module) => module.TutorialPage),
  },
  daily: {
    title: "daily.title",
    load: () => import("./DailyPage").then((module) => module.DailyPage),
  },
  queue: {
    title: "queue.title",
    load: () => import("./QueuePage").then((module) => module.QueuePage),
  },
  friends: {
    title: "home.friend",
    load: () => import("./FriendsPage").then((module) => module.FriendsPage),
  },
  rankings: {
    title: "ranking.title",
    load: () =>
      import("./DailyRankingsPage").then((module) => module.DailyRankingsPage),
  },
  official: {
    title: "official.title",
    load: () =>
      import("./OfficialDailyPage").then((module) => module.OfficialDailyPage),
  },
  rooms: {
    title: "rooms.title",
    load: () => import("./RoomsPage").then((module) => module.RoomsPage),
  },
} satisfies Record<
  string,
  { title: MessageKey; load: () => Promise<ComponentType> }
>;

export type GameScreen = keyof typeof SCREENS;

/** The address of each screen above, without the language prefix. */
export const GAME_PATHS: Record<string, GameScreen> = {
  "/practice": "practice",
  "/tutorial": "tutorial",
  "/daily": "daily",
  "/queue": "queue",
  "/friends": "friends",
  "/daily/rankings": "rankings",
  "/daily/official": "official",
  "/rooms": "rooms",
};

export function GameRoute({ route }: { route: GameScreen }) {
  const { t } = useUi();
  const [loaded, setLoaded] = useState<{
    route: string;
    Page?: ComponentType;
    error?: boolean;
  }>();
  useEffect(() => {
    let current = true;
    void SCREENS[route]
      .load()
      .then((Page) => {
        if (current) setLoaded({ route, Page });
      })
      .catch(() => {
        if (current) setLoaded({ route, error: true });
      });
    return () => {
      current = false;
    };
  }, [route]);
  if (loaded?.route === route && loaded.Page) return <loaded.Page />;
  return (
    <>
      <h1>{t(SCREENS[route].title)}</h1>
      <p role={loaded?.error ? "alert" : "status"}>
        {t(loaded?.error ? "match.unavailable" : "match.loading")}
      </p>
    </>
  );
}
