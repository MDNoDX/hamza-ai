import { lazy, memo, Suspense, useMemo } from "react";
import { useI18n } from "../i18n";
import { useMotion } from "../motion";
import type { OrbQuality } from "./OrbScene";
import type { OrbState } from "./orbState";

const OrbScene = lazy(() => import("./OrbScene"));

/** WebGL2 is the baseline (VOICE_AND_ORB_DESIGN §B1); without it the static orb is shown. */
export function hasWebGL2(): boolean {
  try {
    const canvas = document.createElement("canvas");
    return typeof canvas.getContext === "function" && canvas.getContext("webgl2") !== null;
  } catch {
    return false;
  }
}

function StaticOrb({ state }: { state: OrbState }) {
  return <div className="orb__static" data-state={state} aria-hidden="true" />;
}

/**
 * HAMZA's orb. The state comes from real run events (`deriveOrbState`); the label next to it
 * says the same thing in words. Reduced motion or no WebGL2 → a static orb in the state colour.
 */
export const Orb = memo(function Orb({
  state,
  quality = "medium",
  className,
  label,
}: {
  state: OrbState;
  quality?: OrbQuality;
  className?: string;
  /** Words for a state the run does not know about, e.g. no model. */
  label?: string;
}) {
  const { t } = useI18n();
  const { reduced } = useMotion();
  const webgl = useMemo(hasWebGL2, []);
  const animated = webgl && !reduced;
  return (
    <div className={`orb ${className ?? ""}`} data-state={state} data-animated={animated}>
      <div className="orb__stage">
        {animated ? (
          <Suspense fallback={<StaticOrb state={state} />}>
            <OrbScene state={state} quality={quality} />
          </Suspense>
        ) : (
          <StaticOrb state={state} />
        )}
      </div>
      <p className="orb__label" role="status" aria-live="polite">
        {label ?? t(`orb.state.${state}`)}
      </p>
    </div>
  );
});
