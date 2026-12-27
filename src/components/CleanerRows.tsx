import {
  Check,
  ChevronDown,
  ChevronRight,
  Database,
  FileClock,
  Folder,
  FolderArchive,
  Image as ImageIcon,
  Lock,
  Package,
  ShieldCheck,
  Trash2,
  type LucideIcon,
} from "lucide-react";
import { useState } from "react";
import { useI18n } from "../i18n";
import type { CleanerCategory, CleanerCategoryId, CleanerPart, FsIssue } from "../types/files";
import { reasonKey } from "../utils/issueReasons";
import {
  hasNothingToClean,
  keysOf,
  partKey,
  readErrorsOf,
  type PickedKeys,
} from "../utils/cleanerSelection";
import { boundOf, describeSize } from "../utils/cleanerSize";
import { formatBytes, INTL_LOCALE } from "../utils/format";
import { itemsCount } from "../utils/itemsCount";

const diskNames = (issues: FsIssue[]) =>
  issues.map(({ path }) => path.split("/").pop() || path).join(", ");

const CATEGORY_ICONS: Record<CleanerCategoryId, LucideIcon> = {
  trash: Trash2,
  thumbnails: ImageIcon,
  user_cache: Database,
  flatpak_cache: Package,
  user_tmp: FileClock,
  folder_icons: Folder,
  apt_cache: FolderArchive,
  pacman_cache: FolderArchive,
  dnf_cache: FolderArchive,
  system_logs: ShieldCheck,
};

interface PartRowProps {
  part: CleanerPart;
  checked: boolean;
  disabled: boolean;
  onChange: (value: boolean) => void;
}

function PartRow({ part, checked, disabled, onChange }: PartRowProps) {
  const { lang, t } = useI18n();
  const items = itemsCount(part.itemCount, lang);
  const problem = part.errors[0];
  return (
    <label className="cleaner-part">
      <input
        type="checkbox"
        className="cleaner-check"
        checked={checked}
        disabled={disabled || part.locked}
        onChange={() => onChange(!checked)}
      />
      <div className="cleaner-row-info">
        <div className="cleaner-part-name">{part.name}</div>
        <div className="cleaner-part-path" title={part.path}>
          {part.path} • {t(items.key, { count: items.count })}
        </div>
        {problem && <div className="cleaner-problem">{t(reasonKey(problem.kind, true))}</div>}
      </div>
      <span className="cleaner-row-size">{formatBytes(part.bytes, lang)}</span>
    </label>
  );
}

interface CategoryRowProps {
  cat: CleanerCategory;
  selected: Set<string>;
  busy: boolean;
  badge: "cleaned" | "partial" | null;
  onChange: (cat: CleanerCategory, keys: PickedKeys, value: boolean) => void;
  onShowReadErrors: (cat: CleanerCategory) => void;
}

type DetailsProps = Pick<CategoryRowProps, "cat" | "selected" | "busy" | "onChange">;

function CategoryDetails({ cat, selected, busy, onChange }: DetailsProps) {
  const { lang, t } = useI18n();
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        className="cleaner-details-btn"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        {open ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
        {open
          ? t("cleanerHideDetails")
          : t("cleanerShowDetails", { count: cat.parts.length.toLocaleString(INTL_LOCALE[lang]) })}
      </button>
      {open && (
        <div className="cleaner-parts">
          {cat.parts.map((part) => {
            const key = partKey(cat.id, part.id);
            return (
              <PartRow
                key={key}
                part={part}
                checked={selected.has(key)}
                disabled={busy}
                onChange={(value) => onChange(cat, [key], value)}
              />
            );
          })}
        </div>
      )}
    </>
  );
}

export function CategoryRow({
  cat,
  selected,
  busy,
  badge,
  onChange,
  onShowReadErrors,
}: CategoryRowProps) {
  const i18n = useI18n();
  const { lang, t, cleanerCategoryCopy } = i18n;
  const copy = cleanerCategoryCopy(cat.id);
  const items = itemsCount(cat.itemCount, lang);
  const Icon = CATEGORY_ICONS[cat.id];
  const keys = keysOf(cat);
  const selectedCount = keys.filter((k) => selected.has(k)).length;
  const checked = keys.length > 0 && selectedCount === keys.length;
  const nothingToClean = hasNothingToClean(cat);
  const readErrors = readErrorsOf(cat);

  return (
    <div>
      <label className={"cleaner-row" + (selectedCount > 0 ? " checked" : "")}>
        <input
          type="checkbox"
          className="cleaner-check"
          ref={(el) => {
            if (el) el.indeterminate = selectedCount > 0 && !checked;
          }}
          checked={checked}
          disabled={busy || nothingToClean}
          onChange={() => onChange(cat, "all", !checked)}
        />
        <span className="cleaner-cat-ic">
          <Icon size={17} />
        </span>
        <div className="cleaner-row-info">
          <div className="cleaner-row-title">
            <span>{copy.name}</span>
            {cat.requiresRoot && (
              <span className="cleaner-badge-root">
                <Lock size={10} /> {t("requiresPassword")}
              </span>
            )}
            {badge && (
              <span className="cleaner-badge-done">
                <Check size={10} /> {t(badge === "partial" ? "cleanedPartBadge" : "cleanedBadge")}
              </span>
            )}
          </div>
          <div className="cleaner-row-desc">
            {copy.description}
            {cat.itemCount > 0
              ? ` • ${t(items.key, { count: items.count })}`
              : ""}
          </div>
        </div>
        <span className="cleaner-row-size">
          {describeSize(cat.bytes, boundOf(cat, readErrors), i18n)}
        </span>
      </label>
      {readErrors.length > 0 && (
        <button type="button" className="cleaner-read-err" onClick={() => onShowReadErrors(cat)}>
          {readErrors.every((e) => e.kind === "silent")
            ? t("trashDisksSilent", { names: diskNames(readErrors) })
            : t(readErrors.every((e) => e.protective && e.kind !== "silent") ? "cleanerProtectedCount" : "cleanerReadCount", {
                count: readErrors.length,
              })}
        </button>
      )}
      {cat.byParts && cat.parts.length > 0 && (
        <CategoryDetails cat={cat} selected={selected} busy={busy} onChange={onChange} />
      )}
    </div>
  );
}
