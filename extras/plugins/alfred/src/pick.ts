export type Saved = { id: string; url: string; title: string; favicon: string | null; lastActiveAt: number };
export type Folder = { id: string; title: string };
export type Shown = { [tab: string]: number };

export const DAY_MS = 24 * 60 * 60 * 1000;
export const DAY_STARTS_AT_HOUR = 4;
export const MOST_LINKS = 3;
export const FORGOTTEN_AFTER_DAYS = 3;
export const REST_DAYS = 7;
const FOLDER_NAMES = /^(random|later|read later|to read|reading list|reading|saved|save for later|links)$/i;

export function keepsLinks(title: string): boolean {
  return FOLDER_NAMES.test(title.trim());
}

export function dayOf(now: Date): number {
  const local = now.getTime() - now.getTimezoneOffset() * 60_000 - DAY_STARTS_AT_HOUR * 60 * 60 * 1000;
  return Math.floor(local / DAY_MS);
}

export function unopened(saved: readonly Saved[], now: Date): Saved[] {
  return saved
    .filter((tab) => /^https?:/.test(tab.url) && now.getTime() - tab.lastActiveAt >= FORGOTTEN_AFTER_DAYS * DAY_MS)
    .sort((a, b) => a.lastActiveAt - b.lastActiveAt);
}

export function forgotten(saved: readonly Saved[], shown: Shown, now: Date): Saved[] {
  const today = dayOf(now);
  const picked = saved.some((tab) => shown[tab.id] === today);
  return unopened(saved, now)
    .filter((tab) => (picked ? shown[tab.id] === today : shown[tab.id] === undefined || today - shown[tab.id] >= REST_DAYS))
    .slice(0, MOST_LINKS);
}

export function remembered(shown: Shown, picked: readonly Saved[], saved: readonly Saved[], now: Date): Shown {
  const today = dayOf(now);
  const kept = Object.entries(shown).filter(([id]) => saved.some((tab) => tab.id === id));
  return { ...Object.fromEntries(kept), ...Object.fromEntries(picked.map((tab) => [tab.id, today])) };
}

export function since(lastActiveAt: number, now: Date): string {
  const days = Math.floor((now.getTime() - lastActiveAt) / DAY_MS);
  if (days < 14) return `${days} days ago`;
  if (days < 60) return `${Math.floor(days / 7)} weeks ago`;
  return `${Math.floor(days / 30)} months ago`;
}
