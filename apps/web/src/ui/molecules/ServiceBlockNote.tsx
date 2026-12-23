import type { ServiceBlock } from "../../services/service-status";
import { endText } from "../../services/restriction";
import { useUi } from "../context";

/** Why a start button is off; the button names this paragraph in `aria-describedby`. */
export function ServiceBlockNote({
  block,
  id,
}: {
  block: ServiceBlock | null;
  id: string | undefined;
}) {
  const { t, locale } = useUi();
  if (!block || !id) return null;
  return (
    <p id={id} class="service-block">
      {block.reason === "maintenance"
        ? t("service.blocked.maintenance", {
            end: endText(locale, block.ends_at)!,
          })
        : t(`service.blocked.${block.key}`)}
    </p>
  );
}
