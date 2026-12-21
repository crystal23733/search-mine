import { Icon } from "../atoms/Icon";
import { useAdmin } from "../context";

export interface Step {
  title: string;
  hint: string;
  state: "done" | "current" | "waiting";
}

export function StepList({ steps }: { steps: Step[] }) {
  const { t } = useAdmin();
  return (
    <ol class="steps">
      {steps.map((step, index) => (
        <li
          key={step.title}
          class={`step step--${step.state}`}
          aria-current={step.state === "current" ? "step" : undefined}
        >
          <span class="step__mark" aria-hidden="true">
            {step.state === "done" ? (
              <Icon name="check" size={14} />
            ) : (
              index + 1
            )}
          </span>
          <div>
            <span class="step__title">
              {step.title}
              {step.state === "done" && (
                <span class="visually-hidden"> · {t("login.step_done")}</span>
              )}
            </span>
            <span class="caption">{step.hint}</span>
          </div>
        </li>
      ))}
    </ol>
  );
}
