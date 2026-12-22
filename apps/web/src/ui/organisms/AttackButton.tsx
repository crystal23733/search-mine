import { useUi } from "../context";
import { Button } from "../atoms/Button";
import { ArtIcon } from "../atoms/ArtIcon";
import { AttackEffect } from "../atoms/AttackEffect";

export function AttackButton({
  disabled,
  confirmed,
  onAttack,
}: {
  disabled: boolean;
  confirmed?: string | number;
  onAttack(): void;
}) {
  const { t } = useUi();
  return (
    <Button
      variant="primary"
      class="attack-button"
      disabled={disabled}
      onClick={onAttack}
    >
      <ArtIcon name="icon-attack" />
      {t("home.attack")}
      <AttackEffect confirmed={confirmed} />
    </Button>
  );
}
