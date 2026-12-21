import type { EntryView } from "@liar/admin-protocol";
import { useEffect, useRef, useState } from "preact/hooks";
import { AdminFailure } from "../services/api";
import type { MessageKey } from "../services/i18n";
import { HOME } from "../routes";
import { Button } from "../ui/atoms/Button";
import { Field } from "../ui/atoms/Field";
import { Icon } from "../ui/atoms/Icon";
import { Notice } from "../ui/atoms/Notice";
import { useAdmin } from "../ui/context";
import { StepList, type Step } from "../ui/molecules/StepList";
import { SignInLayout } from "../ui/templates/SignInLayout";
import { useResource } from "../ui/useResource";
import { useTask } from "../ui/useTask";

type Stage = "start" | "invite" | "passkey" | "enroll";
const TITLES: Record<Stage, [title: MessageKey, intro: MessageKey]> = {
  start: ["login.title", "login.intro"],
  passkey: ["login.title", "login.intro"],
  invite: ["invite.title", "invite.intro"],
  enroll: ["enroll.title", "enroll.intro"],
};
const REFUSALS: Record<string, MessageKey> = {
  denied: "login.denied",
  cancelled: "login.cancelled",
  expired: "login.expired",
  unavailable: "login.unavailable",
};

/** The provider sends the browser back here with the next step in the address. */
function arrival(url: URL): { stage: Stage; problem?: MessageKey } {
  const result =
    url.pathname === "/login" ? url.searchParams.get("result") : null;
  if (result === "passkey" || result === "enroll") return { stage: result };
  const problem =
    result && Object.hasOwn(REFUSALS, result) ? REFUSALS[result] : undefined;
  return { stage: "start", problem };
}

function steps(
  stage: Stage,
  entry: EntryView | undefined,
  t: (key: MessageKey) => string,
): Step[] {
  const local = entry?.environment === "development";
  const identified = stage === "passkey" || stage === "enroll";
  return [
    {
      title: t(local ? "login.network_local" : "login.network"),
      hint: t(local ? "login.network_local_hint" : "login.network_hint"),
      state: "done",
    },
    {
      title: t("login.google"),
      hint: t("login.google_hint"),
      state: identified ? "done" : "current",
    },
    {
      title: t("login.passkey"),
      hint: t("login.passkey_hint"),
      state: identified ? "current" : "waiting",
    },
  ];
}

export function Login({ ended }: { ended: boolean }) {
  const { services, t } = useAdmin();
  const { api, navigation, passkeys, session } = services;
  const [entry] = useResource(api.entry);
  const [arrived] = useState(() => arrival(navigation.current()));
  const [stage, setStage] = useState(arrived.stage);
  const { busy, problem, setProblem, run } = useTask();
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [device, setDevice] = useState("");
  const heading = useRef<HTMLHeadingElement>(null);
  const [title, intro] = TITLES[stage];
  const opening = arrived.problem ?? (ended ? "login.ended" : undefined);

  useEffect(() => {
    document.title = `${t(title)} · Liar Minesweeper`;
    heading.current?.focus();
  }, [stage]);

  function restart() {
    navigation.go("/login");
    setStage("start");
  }
  async function identify(start: () => Promise<{ authorization_url: string }>) {
    navigation.leave((await start()).authorization_url);
  }
  /** Without its sign-in in progress the server refuses even the question. */
  async function options(ask: () => Promise<unknown>) {
    try {
      return await ask();
    } catch (error) {
      if (error instanceof AdminFailure && error.code === "passkey_rejected") {
        restart();
        setProblem(t("login.expired"));
        return undefined;
      }
      throw error;
    }
  }
  async function finish() {
    await session.refresh();
    navigation.go(HOME);
  }
  async function signIn() {
    const question = await options(api.assertionOptions);
    if (!question) return;
    await api.signIn(await passkeys.get(question));
    await finish();
  }
  async function enroll() {
    const question = await options(() => api.enrollmentOptions(name));
    if (!question) return;
    await api.enroll({
      display_name: name,
      passkey_label: device,
      credential: await passkeys.create(question),
    });
    await finish();
  }

  return (
    <SignInLayout environment={entry.value?.environment}>
      <div class="sign-in__intro">
        <h1 ref={heading} tabIndex={-1}>
          {t(title)}
        </h1>
        <p>{t(intro)}</p>
      </div>
      {problem ? (
        <Notice tone="danger">{problem}</Notice>
      ) : (
        opening &&
        stage === "start" && (
          <Notice tone={arrived.problem ? "danger" : "warning"}>
            {t(opening)}
          </Notice>
        )
      )}
      <StepList steps={steps(stage, entry.value, t)} />
      {stage === "start" && (
        <>
          <Button
            variant="primary"
            class="button--large"
            disabled={busy}
            onClick={() => void run(() => identify(api.startSignIn))}
          >
            {t("login.continue_google")}
          </Button>
          <div class="sign-in__alternatives">
            <Button variant="text" onClick={() => setStage("invite")}>
              {t("login.invited")}
            </Button>
            <span class="caption">{t("login.no_account")}</span>
          </div>
        </>
      )}
      {stage === "invite" && (
        <form
          class="sign-in__form"
          onSubmit={(event) => {
            event.preventDefault();
            void run(() => identify(() => api.redeemInvitation(code)));
          }}
        >
          <Field label={t("invite.code")} hint={t("invite.code_hint")}>
            {(control) => (
              <input
                {...control}
                class="mono"
                value={code}
                required
                maxLength={64}
                autocomplete="off"
                autocapitalize="characters"
                spellcheck={false}
                onInput={(event) => setCode(event.currentTarget.value)}
              />
            )}
          </Field>
          <Button
            type="submit"
            variant="primary"
            class="button--large"
            disabled={busy}
          >
            {t("login.continue_google")}
          </Button>
          <Button variant="text" onClick={() => setStage("start")}>
            {t("login.back")}
          </Button>
        </form>
      )}
      {stage === "passkey" && (
        <>
          <Button
            variant="primary"
            class="button--large"
            disabled={busy}
            onClick={() => void run(signIn)}
          >
            <Icon name="key" />
            {t("login.continue_passkey")}
          </Button>
          <Button variant="text" onClick={restart}>
            {t("login.restart")}
          </Button>
        </>
      )}
      {stage === "enroll" && (
        <form
          class="sign-in__form"
          onSubmit={(event) => {
            event.preventDefault();
            void run(enroll);
          }}
        >
          <Field label={t("enroll.name")} hint={t("enroll.name_hint")}>
            {(control) => (
              <input
                {...control}
                value={name}
                required
                minLength={2}
                maxLength={64}
                autocomplete="off"
                onInput={(event) => setName(event.currentTarget.value)}
              />
            )}
          </Field>
          <Field label={t("enroll.device")} hint={t("enroll.device_hint")}>
            {(control) => (
              <input
                {...control}
                value={device}
                required
                maxLength={64}
                autocomplete="off"
                onInput={(event) => setDevice(event.currentTarget.value)}
              />
            )}
          </Field>
          <Button
            type="submit"
            variant="primary"
            class="button--large"
            disabled={busy}
          >
            <Icon name="key" />
            {t("enroll.submit")}
          </Button>
          <Button variant="text" onClick={restart}>
            {t("login.restart")}
          </Button>
        </form>
      )}
    </SignInLayout>
  );
}
