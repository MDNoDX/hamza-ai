import { Button } from "@hamza/ui";
import { useState } from "react";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc } from "../ipc";
import { useMic } from "./mic";

/** Why the microphone gives nothing, and the way to the system permission when that is the cause. */
export function MicProblem() {
  const { t, errorMessage } = useI18n();
  const { status } = useMic();
  const [failed, setFailed] = useState<string | null>(null);
  const silent = status.kind === "on" && status.silentInput;
  if (status.kind !== "error" && !silent) return null;
  const permission = silent || (status.kind === "error" && status.code === "mic_denied");
  return (
    <div className="notice">
      <p role="alert">{status.kind === "error" ? errorMessage(status.code) : t("mic.silent")}</p>
      {permission && (
        <Button
          size="sm"
          onClick={() => {
            setFailed(null);
            ipc.permissionsOpen("microphone").catch((e: unknown) => setFailed(errorCode(e)));
          }}
        >
          {t("mic.openSettings")}
        </Button>
      )}
      {failed && <p role="status">{t("common.unknownError")}</p>}
    </div>
  );
}
