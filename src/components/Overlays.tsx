import { useEffect, useRef, useState } from "react";
import { api } from "../api/tauri";
import { useI18n } from "../i18n";
import type { AppCandidate, ContextMenuState, DialogState, FileEntry } from "../types/files";

export interface MenuAction {
  label: string;
  hint?: string;
  disabled?: boolean;
  danger?: boolean;
  run: () => void;
}

export interface MenuSwatchGroup {
  type: "swatches";
  title: string;
  items: {
    id: string;
    label: string;
    color: string | null;
    active: boolean;
    onClick: () => void;
  }[];
}

export type ContextMenuItem = MenuAction | MenuSwatchGroup | "sep";

export function ContextMenu({
  state,
  actions,
  onClose,
}: {
  state: ContextMenuState;
  actions: ContextMenuItem[];
  onClose: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ x: state.x, y: state.y });

  useEffect(() => {
    const r = ref.current?.getBoundingClientRect();
    if (r) {
      setPos({
        x: Math.min(state.x, window.innerWidth - r.width - 8),
        y: Math.min(state.y, window.innerHeight - r.height - 8),
      });
    }
  }, [state]);

  return (
    <div
      className="ctx-backdrop"
      onMouseDown={onClose}
      onContextMenu={(e) => {
        e.preventDefault();
        onClose();
      }}
    >
      <div
        ref={ref}
        className="ctx-menu"
        style={{ left: pos.x, top: pos.y }}
        onMouseDown={(e) => e.stopPropagation()}
      >
        {actions.map((a, i) =>
          a === "sep" ? (
            <div key={i} className="ctx-sep" />
          ) : "items" in a ? (
            <div key={a.title + i} className="ctx-swatch-block">
              <div className="ctx-swatch-title">{a.title}</div>
              <div className="ctx-swatches">
                {a.items.map((sw) => (
                  <button
                    key={sw.id}
                    type="button"
                    className={
                      "ctx-swatch" +
                      (sw.active ? " active" : "") +
                      (sw.color === null ? " reset" : "")
                    }
                    style={sw.color ? { background: sw.color } : undefined}
                    title={sw.label}
                    aria-label={sw.label}
                    onClick={() => {
                      onClose();
                      sw.onClick();
                    }}
                  />
                ))}
              </div>
            </div>
          ) : (
            <button
              key={a.label}
              className={"ctx-item" + (a.danger ? " danger" : "")}
              disabled={a.disabled}
              onClick={() => {
                onClose();
                a.run();
              }}
            >
              <span>{a.label}</span>
              {a.hint && <span className="ctx-hint">{a.hint}</span>}
            </button>
          ),
        )}
      </div>
    </div>
  );
}

interface DialogsProps {
  dialog: DialogState;
  onClose: () => void;
  onCreateFolder: (parent: string, name: string) => void;
  onCreateFile: (parent: string, name: string) => void;
  onRename: (entry: FileEntry, name: string) => void;
  onEmptyTrash: () => void;
  onDeletePermanently: (entries: FileEntry[]) => void;
  onConvertFilee: (entries: FileEntry[], format: string) => Promise<void>;
  onCreateTag: (name: string, color: string) => void;
}

const TAG_SWATCHES = [
  "#ff3b30",
  "#ff9500",
  "#ffcc00",
  "#34c759",
  "#007aff",
  "#af52de",
  "#ff2d55",
  "#8e8e93",
];

const FILEE_PRESETS: Record<string, string[]> = {
  image: ["png", "jpg", "webp", "gif", "pdf", "svg", "ico"],
  pdf: ["png", "jpg", "docx", "txt"],
  docx: ["pdf", "txt", "md", "html"],
  video: ["mp4", "webm", "gif", "mp3"],
  audio: ["mp3", "wav", "ogg", "flac"],
  text: ["pdf", "html", "docx"],
};

export function Dialogs({
  dialog,
  onClose,
  onCreateFolder,
  onCreateFile,
  onRename,
  onEmptyTrash,
  onDeletePermanently,
  onConvertFilee,
  onCreateTag,
}: DialogsProps) {
  const { t } = useI18n();
  const [value, setValue] = useState("");
  const [tagColor, setTagColor] = useState(TAG_SWATCHES[4]);
  const [apps, setApps] = useState<AppCandidate[] | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setApps(null);
    setBusy(false);
    setTagColor(TAG_SWATCHES[4]);
    if (!dialog) return;
    if (dialog.type === "fileeConvert") {
      const cat = dialog.entries[0]?.category ?? "other";
      const presets = FILEE_PRESETS[cat] ?? ["pdf", "png", "jpg", "zip"];
      const ext = dialog.entries[0]?.extension?.toLowerCase();
      setValue(presets.find((f) => f !== ext) ?? presets[0]);
      return;
    }
    setValue(
      dialog.type === "rename"
        ? dialog.entry.name
        : dialog.type === "newFolder"
          ? t("newFolderDefaultName")
          : dialog.type === "newFile"
            ? t("newFileDefaultName")
            : "",
    );
    if (dialog.type === "openWith") {
      api
        .listOpenWithApps(dialog.entry.path)
        .then(setApps)
        .catch(() => setApps([]));
    }
  }, [dialog]);

  // O diálogo de ícone de pasta tem componente próprio.
  if (!dialog || dialog.type === "folderIcon") return null;

  const submit = () => {
    const v = value.trim();
    if (!v || busy) return;
    if (dialog.type === "newFolder") onCreateFolder(dialog.parent, v);
    if (dialog.type === "newFile") onCreateFile(dialog.parent, v);
    if (dialog.type === "rename") onRename(dialog.entry, v);
    if (dialog.type === "newTag") onCreateTag(v, tagColor);
    if (dialog.type === "fileeConvert") {
      setBusy(true);
      void onConvertFilee(dialog.entries, v).finally(() => setBusy(false));
    }
  };

  return (
    <div className="dlg-backdrop" onMouseDown={onClose}>
      <div
        className="dlg"
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => e.key === "Escape" && onClose()}
      >
        {dialog.type === "fileeConvert" ? (
          <>
            <h3>{t("convertWithFileeTitle")}</h3>
            <p className="dlg-desc">
              {dialog.entries.length === 1
                ? dialog.entries[0].name
                : t("filesSelectedCount", { count: dialog.entries.length })}
            </p>
            <div className="chip-grid">
              {(FILEE_PRESETS[dialog.entries[0]?.category ?? "other"] ?? ["pdf", "png", "jpg", "zip"]).map(
                (fmt) => (
                  <button
                    key={fmt}
                    type="button"
                    className={"chip" + (value.trim().toLowerCase() === fmt ? " active" : "")}
                    onClick={() => setValue(fmt)}
                  >
                    {fmt.toUpperCase()}
                  </button>
                ),
              )}
            </div>
            <input
              autoFocus
              className="dlg-input"
              value={value}
              placeholder={t("formatPlaceholder")}
              onChange={(e) => setValue(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && submit()}
            />
            <div className="dlg-actions">
              <button className="btn" disabled={busy} onClick={onClose}>
                {t("cancel")}
              </button>
              <button className="btn primary" disabled={busy || !value.trim()} onClick={submit}>
                {busy ? t("converting") : t("convert")}
              </button>
            </div>
          </>
        ) : dialog.type === "confirmEmptyTrash" ? (
          <>
            <h3>{t("emptyTrashQuestion")}</h3>
            <p className="dlg-desc">{t("emptyTrashDesc")}</p>
            <div className="dlg-actions">
              <button className="btn" onClick={onClose}>
                {t("cancel")}
              </button>
              <button
                className="btn danger"
                onClick={() => {
                  onClose();
                  onEmptyTrash();
                }}
              >
                {t("emptyTrashAction")}
              </button>
            </div>
          </>
        ) : dialog.type === "confirmPermanentDelete" ? (
          <>
            <h3>{t("permanentDeleteQuestion")}</h3>
            <p className="dlg-desc">
              {dialog.entries.length === 1
                ? t("permanentDeleteOne", { name: dialog.entries[0].name })
                : t("permanentDeleteMany", { count: dialog.entries.length })}{" "}
              {t("actionCannotBeUndone")}
            </p>
            <div className="dlg-actions">
              <button className="btn" onClick={onClose}>
                {t("cancel")}
              </button>
              <button
                className="btn danger"
                onClick={() => {
                  onClose();
                  onDeletePermanently(dialog.entries);
                }}
              >
                {t("deleteAction")}
              </button>
            </div>
          </>
        ) : dialog.type === "openWith" ? (
          <>
            <h3>{t("openWithTitle", { name: dialog.entry.name })}</h3>
            <div className="app-list">
              {apps === null && <div className="side-empty">{t("loading")}</div>}
              {apps?.length === 0 && <div className="side-empty">{t("noAppsFound")}</div>}
              {apps?.map((a) => (
                <button
                  key={a.desktopId}
                  className="ctx-item"
                  onClick={() => {
                    api.openPathWith(dialog.entry.path, a.desktopId);
                    onClose();
                  }}
                >
                  {a.name}
                </button>
              ))}
            </div>
            <div className="dlg-actions">
              <button className="btn" onClick={onClose}>
                {t("cancel")}
              </button>
            </div>
          </>
        ) : dialog.type === "newTag" ? (
          <>
            <h3>{t("newTag")}</h3>
            <input
              autoFocus
              className="dlg-input"
              value={value}
              placeholder={t("newTagPlaceholder")}
              onChange={(e) => setValue(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && submit()}
            />
            <div className="ctx-swatches dlg-swatches">
              {TAG_SWATCHES.map((c) => (
                <button
                  key={c}
                  type="button"
                  className={"ctx-swatch" + (tagColor === c ? " active" : "")}
                  style={{ background: c }}
                  onClick={() => setTagColor(c)}
                  aria-label={c}
                />
              ))}
            </div>
            <div className="dlg-actions">
              <button className="btn" onClick={onClose}>
                {t("cancel")}
              </button>
              <button className="btn primary" disabled={!value.trim()} onClick={submit}>
                {t("createTag")}
              </button>
            </div>
          </>
        ) : (
          <>
            <h3>
              {dialog.type === "newFolder"
                ? t("newFolderTitleDlg")
                : dialog.type === "newFile"
                  ? t("newFileTitleDlg")
                  : t("renameTitleDlg")}
            </h3>
            <input
              autoFocus
              className="dlg-input"
              value={value}
              onFocus={(e) => e.currentTarget.select()}
              onChange={(e) => setValue(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && submit()}
            />
            <div className="dlg-actions">
              <button className="btn" onClick={onClose}>
                {t("cancel")}
              </button>
              <button className="btn primary" onClick={submit}>
                {dialog.type === "newFolder" || dialog.type === "newFile"
                  ? t("create")
                  : t("renameTitleDlg")}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
