import { useCallback, useEffect, useState } from "react";
import { isDestinationId, type DestinationId } from "./navigation";

/** Hash routes: `#/storage`. Unknown or empty hashes land on Home. */
export function parseHash(hash: string): DestinationId {
  const id = hash.replace(/^#\/?/, "").split(/[/?]/)[0] ?? "";
  return isDestinationId(id) ? id : "home";
}

/** `part` opens one part of a page (Settings groups): `#/settings/models`. */
export function hrefFor(id: DestinationId, part?: string): string {
  return part ? `#/${id}/${part}` : `#/${id}`;
}

/** The part of the page named in the hash, or an empty string. */
export function parsePart(hash: string): string {
  return hash.replace(/^#\/?/, "").split(/[/?]/)[1] ?? "";
}

export function usePart(): string {
  const [part, setPart] = useState(() => parsePart(window.location.hash));
  useEffect(() => {
    const onChange = () => setPart(parsePart(window.location.hash));
    window.addEventListener("hashchange", onChange);
    return () => window.removeEventListener("hashchange", onChange);
  }, []);
  return part;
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
