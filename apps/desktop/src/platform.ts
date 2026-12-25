/** The system HAMZA runs on, and its names for things. */

export const IS_WINDOWS = typeof navigator !== "undefined" && /Windows/.test(navigator.userAgent);

/** The key of the section shortcuts (⌘1 / Ctrl+1). */
export function hasShortcutKey(event: { metaKey: boolean; ctrlKey: boolean }, windows = IS_WINDOWS): boolean {
  return windows ? event.ctrlKey && !event.metaKey : event.metaKey && !event.ctrlKey;
}

/**
 * The catalogs are written for macOS. Uzbek adds its suffixes to any noun the same way
 * ("Macʼda" → "kompyuterda"), so on Windows only the names are replaced. Order matters.
 */
const SHARED: readonly [RegExp, string][] = [
  [/⌘Q/g, "Alt+F4"],
  [/⌥ ?/g, "Alt+"],
  [/⇧ ?⌘ ?/g, "Ctrl+Shift+"],
  [/⌘ ?/g, "Ctrl+"],
];

const WORDS: Readonly<Record<"uz" | "en", readonly [RegExp, string][]>> = {
  uz: [
    [/brew install poppler/g, "winget install oschwartz10612.Poppler"],
    [/Uni Homebrew orqali oʻrnating: brew install ffmpeg/g, "Uni Terminalda oʻrnating: winget install Gyan.FFmpeg"],
    [/Word \(DOCX\/DOC\), RTF, ODT va HTML matni — macOSʼning oʻz textutil vositasi bilan \([^)]*\)/g, "Word (DOCX) va ODT matni"],
    [/, Xcode maʼlumotlari|, DerivedData/g, ""],
    [/ \(~\/Library\/LaunchAgents\)/g, ""],
    [/Tizim sozlamalari → Maxfiylik va xavfsizlik → Mikrofon/g, "Windows sozlamalari → Maxfiylik → Mikrofon"],
    [/Tizim sozlamalari → Bildirishnomalar/g, "Windows sozlamalari → Tizim → Bildirishnomalar"],
    [/Tizim sozlamalari/g, "Windows sozlamalari"],
    [/macOS Keychain/g, "Windows kalitlar ombori"],
    [/Keychain/g, "Kalitlar ombori"],
    [/ombori(ʼda|da)/g, "omborida"],
    [/Finder, Dock/g, "Windows oynasi"],
    [/Finder orqali/g, "Savatning oʻzidan"],
    [/Finder/g, "Provodnik"],
    [/menyu satri/g, "soat yonidagi belgilar paneli"],
    [/macOS/g, "Windows"],
    [/Macʼ/g, "kompyuter"],
    [/^Mac(?= |$)/g, "Kompyuter"],
    [/\bMac\b/g, "kompyuter"],
  ],
  en: [
    [/brew install poppler/g, "winget install oschwartz10612.Poppler"],
    [/Word \(DOCX\/DOC\), RTF, ODT and HTML files with macOS's own textutil \([^)]*\)/g, "Word (DOCX) and ODT files"],
    [/, Xcode data|, DerivedData/g, ""],
    [/Install it with Homebrew: brew install ffmpeg/g, "Install it in Terminal: winget install Gyan.FFmpeg"],
    [/ \(~\/Library\/LaunchAgents\)/g, ""],
    [/System Settings → Privacy & Security/g, "Settings → Privacy & security"],
    [/System Settings → Notifications/g, "Settings → System → Notifications"],
    [/System Settings/g, "Windows Settings"],
    [/macOS Keychain/g, "Windows Credential Manager"],
    [/Keychain/g, "Credential Manager"],
    [/Finder, Dock/g, "the Windows shell"],
    [/[Tt]he Finder|Finder/g, "File Explorer"],
    [/Trash/g, "Recycle Bin"],
    [/menu bar/g, "notification area"],
    [/macOS/g, "Windows"],
    [/\bMac\b/g, "PC"],
  ],
};

/** A catalog text in the words of the current system. */
export function forPlatform(text: string, locale: "uz" | "en", windows = IS_WINDOWS): string {
  if (!windows) return text;
  return [...SHARED, ...WORDS[locale]].reduce((s, [from, to]) => s.replace(from, to), text);
}

/** The same catalog with every text put in the words of the current system. */
export function catalogForPlatform<T>(catalog: T, locale: "uz" | "en", windows = IS_WINDOWS): T {
  if (!windows) return catalog;
  const walk = (node: unknown): unknown =>
    typeof node === "string"
      ? forPlatform(node, locale, true)
      : typeof node === "object" && node !== null
        ? Object.fromEntries(Object.entries(node).map(([k, v]) => [k, walk(v)]))
        : node;
  return walk(catalog) as T;
}
