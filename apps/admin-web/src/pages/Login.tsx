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

type Stage = "start" | "invite" | "enroll";
const TITLES: Record<Stage, [title: MessageKey, intro: MessageKey]> = {
  start: ["login.title", "login.intro"],
  invite: ["invite.title", "invite.intro"],
  enroll: ["enroll.title", "enroll.intro"],
};

function steps(
  stage: Stage,
  entry: EntryView | undefined,
  t: (key: MessageKey) => string,
): Step[] {
  const local = entry?.environment === "development";
  const network: Step = {
    title: t(local ? "login.network_local" : "login.network"),
    hint: t(local ? "login.network_local_hint" : "login.network_hint"),
    state: "done",
  };
  const passkey = (state: Step["state"]): Step => ({
    title: t("login.passkey"),
    hint: t("login.passkey_hint"),
    state,
  });
  if (stage === "start") return [network, passkey("current")];
  return [
    network,
    {
      title: t("invite.step"),
      hint: t("invite.step_hint"),
      state: stage === "enroll" ? "done" : "current",
    },
    passkey(stage === "enroll" ? "current" : "waiting"),
  ];
}

/** Rejected means a passkey this console does not know, or one of a disabled operator. */
function refusal(error: unknown): MessageKey | undefined {
  return error instanceof AdminFailure && error.code === "passkey_rejected"
    ? "login.denied"
    : undefined;
}

export function Login({ ended }: { ended: boolean }) {
  const { services, t } = useAdmin();
  const { api, navigation, passkeys, session } = services;
  const [entry] = useResource(api.entry);
  const [stage, setStage] = useState<Stage>("start");
  const { busy, problem, setProblem, run } = useTask();
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [device, setDevice] = useState("");
  const heading = useRef<HTMLHeadingElement>(null);
  const [title, intro] = TITLES[stage];

  useEffect(() => {
    document.title = `${t(title)} · Liar Minesweeper`;
    heading.current?.focus();
  }, [stage]);

  function open(next: Stage) {
    setProblem("");
    setStage(next);
  }
  async function finish() {
    await session.refresh();
    navigation.go(HOME);
  }
  async function signIn() {
    const question = await api.assertionOptions();
    try {
      await api.signIn(await passkeys.get(question));
    } catch (error) {
      const message = refusal(error);
      if (!message) throw error;
      setProblem(t(message));
      return;
    }
    await finish();
  }
  async function redeem() {
    await api.redeemInvitation(code);
    open("enroll");
  }
  async function enroll() {
    let question: unknown;
    try {
      question = await api.enrollmentOptions(name);
    } catch (error) {
      // The enrollment outlived its five minutes; the invitation itself may still be good.
      if (!refusal(error)) throw error;
      setStage("invite");
      setProblem(t("enroll.expired"));
      return;
    }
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
        ended &&
        stage === "start" && <Notice tone="warning">{t("login.ended")}</Notice>
      )}
      <StepList steps={steps(stage, entry.value, t)} />
      {stage === "start" && (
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
          <div class="sign-in__alternatives">
            <Button variant="text" onClick={() => open("invite")}>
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
            void run(redeem);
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
            {t("invite.continue")}
          </Button>
          <Button variant="text" onClick={() => open("start")}>
            {t("login.back")}
          </Button>
        </form>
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
          <Button variant="text" onClick={() => open("start")}>
            {t("login.restart")}
          </Button>
        </form>
      )}
    </SignInLayout>
  );
}
