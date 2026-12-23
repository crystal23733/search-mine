import type { AccountRestriction } from "@liar/protocol";
import { endText } from "../../services/restriction";
import { useUi } from "../context";
import { NavLink } from "../molecules/NavLink";

/**
 * What a suspended player sees when an online entry is refused: the kind, the end and the
 * reason the game server sent, and the places that still work. It never names an operator
 * and has no operator note, because the server sends neither.
 */
export function RestrictionNotice({
  restriction,
}: {
  restriction: AccountRestriction;
}) {
  const { locale, t } = useUi();
  const end = endText(locale, restriction.ends_at);
  return (
    <section
      class="restriction-notice card"
      aria-labelledby="restriction-title"
    >
      <h2 id="restriction-title">{t("restriction.title")}</h2>
      <p role="alert">
        {end ? t("restriction.until", { end }) : t("restriction.permanent")}
      </p>
      <dl>
        <div>
          <dt>{t("restriction.kind")}</dt>
          <dd>{t(`restriction.kind.${restriction.kind}`)}</dd>
        </div>
        <div>
          <dt>{t("restriction.ends")}</dt>
          <dd>{end ?? t("restriction.noEnd")}</dd>
        </div>
        <div>
          <dt>{t("restriction.reason")}</dt>
          <dd>{t(`restriction.reason.${restriction.reason}`)}</dd>
        </div>
      </dl>
      <p>{t("restriction.still")}</p>
      <p>{t("restriction.appeal")}</p>
      <nav class="restriction-links" aria-label={t("restriction.title")}>
        <NavLink path="/practice">{t("restriction.practice")}</NavLink>
        <NavLink path="/me">{t("me.title")}</NavLink>
        <NavLink path="/terms">{t("terms")}</NavLink>
      </nav>
    </section>
  );
}
