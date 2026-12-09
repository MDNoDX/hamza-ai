import { Button } from "@hamza/ui";
import { useState } from "react";
import { useI18n } from "../i18n";
import { ipc } from "../ipc";

/** Notices about a failed key: offer the provider's official key page. */
export const KEY_NOTICES = new Set(["provider_key_failed", "provider_no_credit"]);

/** Opens the provider's official API-key page (built-in registry URL only); the owner makes the key. */
export function NewKeyButton({ provider }: { provider: string }) {
  const { t } = useI18n();
  const [failed, setFailed] = useState(false);
  return (
    <>
      {" "}
      <Button
        variant="ghost"
        size="sm"
        onClick={() => {
          setFailed(false);
          ipc.providerOpenKeyPage(provider).catch(() => setFailed(true));
        }}
      >
        {t("ask.newKey")}
      </Button>
      {failed && <> {t("ask.newKeyFailed")}</>}
    </>
  );
}
