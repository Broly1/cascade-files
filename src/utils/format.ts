import type { FileEntry, ResolvedLanguage, SortState } from "../types/files";

export const INTL_LOCALE: Record<ResolvedLanguage, string> = {
  en: "en-US",
  "pt-BR": "pt-BR",
  es: "es-ES",
  "zh-CN": "zh-CN",
  ru: "ru-RU",
};

export function formatBytes(bytes: number, lang: ResolvedLanguage = "en"): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KiB", "MiB", "GiB", "TiB"];
  let v = bytes / 1024;
  let i = 0;
  // A partir de 1023,95 o arredondamento já mostraria "1024,0".
  while (v >= 1023.95 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  const dec = lang === "pt-BR" || lang === "es" || lang === "ru" ? "," : ".";
  return `${v.toFixed(1).replace(".", dec)} ${units[i]}`;
}

export function formatDate(
  ts: number | null,
  lang: ResolvedLanguage = "en",
  todayLabel = "Today",
  yesterdayLabel = "Yesterday",
): string {
  if (ts == null) return "—";
  const d = new Date(ts * 1000);
  const now = new Date();
  const locale = INTL_LOCALE[lang] ?? "en-US";
  const hm = d.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
  const same = (a: Date, b: Date) => a.toDateString() === b.toDateString();
  if (same(d, now)) return `${todayLabel}, ${hm}`;
  const y = new Date(now);
  y.setDate(now.getDate() - 1);
  if (same(d, y)) return `${yesterdayLabel}, ${hm}`;
  return `${d.toLocaleDateString(locale)} ${hm}`;
}

export interface Crumb {
  label: string;
  path: string;
}

export function buildBreadcrumbs(
  home: string,
  active: string,
  labels: { home: string; recent: string; trash: string } = {
    home: "Home",
    recent: "Recent",
    trash: "Trash",
  },
): Crumb[] {
  if (active === "cascade://recent") return [{ label: labels.recent, path: active }];
  if (active === "cascade://trash") return [{ label: labels.trash, path: active }];
  const crumbs: Crumb[] = [];
  let base = "/";
  let rest = active;
  if (active === home || active.startsWith(home + "/")) {
    crumbs.push({ label: labels.home, path: home });
    base = home;
    rest = active.slice(home.length);
  } else {
    crumbs.push({ label: "/", path: "/" });
  }
  let acc = base === "/" ? "" : base;
  for (const part of rest.split("/").filter(Boolean)) {
    acc += "/" + part;
    crumbs.push({ label: part, path: acc });
  }
  return crumbs;
}

export function parentOf(path: string): string {
  const i = path.lastIndexOf("/");
  return i <= 0 ? "/" : path.slice(0, i);
}

export function sortEntries(entries: FileEntry[], sort: SortState): FileEntry[] {
  const byName = (a: FileEntry, b: FileEntry) =>
    a.name.localeCompare(b.name, "pt-BR", { sensitivity: "base", numeric: true });
  const sign = sort.asc ? 1 : -1;
  return [...entries].sort((a, b) => {
    if (a.isDir !== b.isDir) return a.isDir ? -1 : 1;
    let r = 0;
    if (sort.key === "size") r = a.size - b.size;
    else if (sort.key === "kind") r = a.kind.localeCompare(b.kind, "pt-BR");
    else if (sort.key === "modified") r = (a.modified ?? 0) - (b.modified ?? 0);
    else r = byName(a, b);
    return r !== 0 ? r * sign : byName(a, b);
  });
}
