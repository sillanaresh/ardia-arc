export type Saved = { id: string; url: string; title: string; favicon: string | null; lastActiveAt: number };
export type Forgotten = Saved & { folder: string };
export type Folder = { id: string; title: string };

export const DAY_MS = 24 * 60 * 60 * 1000;
export const FORGOTTEN_AFTER_DAYS = 3;

export function inFolders(tabs: readonly Saved[], places: readonly { id: string; groupId: string | null }[], folders: readonly Folder[]): Forgotten[] {
  const names = new Map(folders.map((folder) => [folder.id, folder.title]));
  const folderOf = new Map(places.map((place) => [place.id, place.groupId === null ? undefined : names.get(place.groupId)]));
  return tabs.flatMap((tab) => {
    const folder = folderOf.get(tab.id);
    return folder === undefined ? [] : [{ ...tab, folder: folder.trim() || "Unnamed folder" }];
  });
}

export function unopened<T extends Saved>(saved: readonly T[], now: Date): T[] {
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
