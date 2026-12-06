import { useCallback, useEffect, useState } from "react";
import { isDestinationId, type DestinationId } from "./navigation";

/** Hash routes: `#/storage`. Unknown or empty hashes land on Home. */
export function parseHash(hash: string): DestinationId {
  const id = hash.replace(/^#\/?/, "").split(/[/?]/)[0] ?? "";
  return isDestinationId(id) ? id : "home";
}

export function hrefFor(id: DestinationId): string {
  return `#/${id}`;
}

export function useRoute(): [DestinationId, (id: DestinationId) => void] {
  const [route, setRoute] = useState<DestinationId>(() => parseHash(window.location.hash));

  useEffect(() => {
    const onChange = () => setRoute(parseHash(window.location.hash));
    window.addEventListener("hashchange", onChange);
    return () => window.removeEventListener("hashchange", onChange);
  }, []);

  const navigate = useCallback((id: DestinationId) => {
    window.location.hash = hrefFor(id);
  }, []);

  return [route, navigate];
}
