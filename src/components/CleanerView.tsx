import {
  Check,
  Database,
  FileClock,
  Folder,
  FolderArchive,
  Image as ImageIcon,
  Lock,
  Package,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useI18n } from "../i18n";
import type { CleanerCategory, CleanerResult } from "../types/files";
import { formatBytes } from "../utils/format";

interface Props {
  items: CleanerCategory[] | null;
  scanning: boolean;
  cleaning: boolean;
  lastResult: CleanerResult | null;
  onScan: () => void;
  onClean: (ids: string[]) => void;
}

function CategoryIcon({ id }: { id: string }) {
  switch (id) {
    case "trash":
      return <Trash2 size={17} />;
    case "thumbnails":
      return <ImageIcon size={17} />;
    case "user_cache":
      return <Database size={17} />;
    case "flatpak_cache":
      return <Package size={17} />;
    case "user_tmp":
      return <FileClock size={17} />;
    case "folder_icons":
      return <Folder size={17} />;
    case "apt_cache":
    case "pacman_cache":
    case "dnf_cache":
      return <FolderArchive size={17} />;
    default:
      return <ShieldCheck size={17} />;
  }
}

export function CleanerView({
  items,
  scanning,
  cleaning,
  lastResult,
  onScan,
  onClean,
}: Props) {
  const { lang, t, cleanerCategoryCopy } = useI18n();
  const [selected, setSelected] = useState<Set<string>>(new Set());

  useEffect(() => {
    if (!items) return;
    setSelected(
      new Set(items.filter((i) => i.defaultSelected && i.bytes > 0).map((i) => i.id)),
    );
  }, [items]);

  const userItems = useMemo(() => (items ?? []).filter((i) => !i.requiresRoot), [items]);
  const rootItems = useMemo(() => (items ?? []).filter((i) => i.requiresRoot), [items]);

  const selectedBytes = useMemo(
    () =>
      (items ?? [])
        .filter((i) => selected.has(i.id))
        .reduce((acc, i) => acc + i.bytes, 0),
    [items, selected],
  );

  const toggle = (id: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const busy = scanning || cleaning;

  const renderRow = (cat: CleanerCategory) => {
    const checked = selected.has(cat.id);
    const cleanedNow = lastResult?.cleanedIds.includes(cat.id) ?? false;
    const copy = cleanerCategoryCopy(cat.id, cat.name, cat.description);
    const numLocale =
      lang === "pt-BR"
        ? "pt-BR"
        : lang === "es"
          ? "es-ES"
          : lang === "zh-CN"
            ? "zh-CN"
            : lang === "ru"
              ? "ru-RU"
              : "en-US";
    return (
      <label key={cat.id} className={"cleaner-row" + (checked ? " checked" : "")}>
        <input
          type="checkbox"
          className="cleaner-check"
          checked={checked}
          disabled={busy || cat.bytes === 0}
          onChange={() => toggle(cat.id)}
        />
        <span className="cleaner-cat-ic">
          <CategoryIcon id={cat.id} />
        </span>
        <div className="cleaner-row-info">
          <div className="cleaner-row-title">
            <span>{copy.name}</span>
            {cat.requiresRoot && (
              <span className="cleaner-badge-root">
                <Lock size={10} /> {t("requiresPassword")}
              </span>
            )}
            {cleanedNow && (
              <span className="cleaner-badge-done">
                <Check size={10} /> {t("cleanedBadge")}
              </span>
            )}
          </div>
          <div className="cleaner-row-desc">
            {copy.description}
            {cat.itemCount > 0
              ? ` • ${t("cleanItemsCount", { count: cat.itemCount.toLocaleString(numLocale) })}`
              : ""}
          </div>
        </div>
        <span className="cleaner-row-size">{formatBytes(cat.bytes, lang)}</span>
      </label>
    );
  };

  return (
    <div className="cleaner-view">
      <div className="cleaner-layout">
        <div className="cleaner-hero">
          <div className={"cleaner-emblem" + (busy ? " spinning" : "")}>
            <Sparkles size={34} strokeWidth={1.6} />
          </div>
          <h2>{t("cleanerTitle")}</h2>
          <p className="cleaner-hero-desc">{t("cleanerDesc")}</p>

          <div className="cleaner-total-box">
            <span className="cleaner-total-label">{t("selectedSpaceToFree")}</span>
            <strong className="cleaner-total-val">
              {scanning ? t("analyzing") : formatBytes(selectedBytes, lang)}
            </strong>
          </div>

          <div className="cleaner-hero-actions">
            <button
              type="button"
              className="btn primary"
              disabled={busy || selected.size === 0}
              onClick={() => onClean([...selected])}
            >
              {cleaning ? t("cleaning") : t("cleanSelected", { count: selected.size })}
            </button>
            <button type="button" className="btn" disabled={busy} onClick={onScan}>
              <RefreshCw size={14} /> {scanning ? t("analyzing") : t("rescan")}
            </button>
          </div>

          {lastResult && (
            <div className="cleaner-result">
              <strong>{t("freedBytes", { size: formatBytes(lastResult.freedBytes, lang) })}</strong>
              {lastResult.errors.length > 0 && (
                <div className="cleaner-err">{lastResult.errors[0]}</div>
              )}
            </div>
          )}
        </div>

        <div className="cleaner-list">
          <div className="cleaner-group">
            <div className="cleaner-group-title">{t("userCleanGroup")}</div>
            {scanning && !items ? (
              <div className="cleaner-empty">{t("calculatingCaches")}</div>
            ) : (
              userItems.map(renderRow)
            )}
          </div>

          <div className="cleaner-group">
            <div className="cleaner-group-title">{t("rootCleanGroup")}</div>
            {rootItems.map(renderRow)}
          </div>
        </div>
      </div>
    </div>
  );
}
