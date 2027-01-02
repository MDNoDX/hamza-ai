import { Button } from "@hamza/ui";
import { useEffect, useState } from "react";
import { useI18n } from "../i18n";

/** Copies and says so for two seconds. */
export function useCopy(text: string): { copied: boolean; copy: () => void } {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(timer);
  }, [copied]);
  return {
    copied,
    copy: () => void navigator.clipboard.writeText(text).then(() => setCopied(true), () => undefined),
  };
}

/** A command or address to use somewhere else, with a copy button. */
export function CopyText({ text }: { text: string }) {
  const { t } = useI18n();
  const { copied, copy } = useCopy(text);
  return (
    <span className="copy-text">
      <code>{text}</code>
      <Button variant="secondary" size="sm" onClick={copy} aria-label={t("home.setup.copy", { text })}>
        {copied ? t("messages.copied") : t("messages.copy")}
      </Button>
      <span className="sr-only" role="status">
        {copied ? t("messages.copied") : ""}
      </span>
    </span>
  );
}
