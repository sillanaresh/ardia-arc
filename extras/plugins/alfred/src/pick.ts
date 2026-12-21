export type Saved = { id: string; url: string; title: string; favicon: string | null; lastActiveAt: number };
export type Folder = { id: string; title: string };

export const DAY_MS = 24 * 60 * 60 * 1000;
export const FORGOTTEN_AFTER_DAYS = 3;
const FOLDER_NAMES = /^(random|later|read later|to read|reading list|reading|saved|save for later|links)$/i;

export function keepsLinks(title: string): boolean {
  return FOLDER_NAMES.test(title.trim());
}

export function unopened(saved: readonly Saved[], now: Date): Saved[] {
  return saved
    .filter((tab) => /^https?:/.test(tab.url) && now.getTime() - tab.lastActiveAt >= FORGOTTEN_AFTER_DAYS * DAY_MS)
    .sort((a, b) => a.lastActiveAt - b.lastActiveAt);
}

export function since(lastActiveAt: number, now: Date): string {
  const days = Math.floor((now.getTime() - lastActiveAt) / DAY_MS);
  if (days < 14) return `${days} days ago`;
  if (days < 60) return `${Math.floor(days / 7)} weeks ago`;
  return `${Math.floor(days / 30)} months ago`;
}
