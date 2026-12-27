import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { api } from "../api/tauri";
import { useI18n } from "../i18n";
import type { AppCandidate, DialogState, FileEntry } from "../types/files";
import { describeUserError } from "../utils/userError";
import { ConfirmDialog } from "./ConfirmDialog";
import { ModalDialog } from "./ModalDialog";

interface FormDialogProps {
  title: string;
  action: string;
  /** Falta preencher algo: o botão de confirmar fica desabilitado. */
  incomplete: boolean;
  initialFocus: RefObject<HTMLElement | null>;
  /** O que fazer ao confirmar; a janela só fecha se der certo. */
  onSubmit: () => Promise<void> | void;
  onClose: () => void;
  /** Permite desistir do pedido em andamento. */
  onAbort?: () => void;
  children: (state: { busy: boolean; error: string; clearError: () => void }) => ReactNode;
}

/** Um formulário em janela: um pedido por vez, e o erro aparece ali mesmo. */
function FormDialog({
  title,
  action,
  incomplete,
  initialFocus,
  onSubmit,
  onClose,
  onAbort,
  children,
}: FormDialogProps) {
  const { t } = useI18n();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const running = useRef(false);

  const submit = async () => {
    // Um segundo Enter criaria a mesma pasta de novo e falharia.
    if (incomplete || running.current) return;
    running.current = true;
    setBusy(true);
    setError("");
    try {
      await onSubmit();
      onClose();
    } catch (e) {
      setError(describeUserError(e, t));
    } finally {
      running.current = false;
      setBusy(false);
    }
  };

  return (
    <ModalDialog
      titleId="form-title"
      role="dialog"
      initialFocus={initialFocus}
      busy={busy}
      onAbort={onAbort}
      onClose={onClose}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <h3 id="form-title">{title}</h3>
        {children({ busy, error, clearError: () => setError("") })}
        <div className="dlg-actions">
          <button
            type="button"
            className="btn"
            disabled={busy && !onAbort}
            onClick={busy ? onAbort : onClose}
          >
            {t("cancel")}
          </button>
          <button type="submit" className="btn primary" disabled={busy || incomplete}>
            {action}
          </button>
        </div>
      </form>
    </ModalDialog>
  );
}

interface NameDialogProps {
  title: string;
  action: string;
  initial: string;
  onSubmit: (name: string) => Promise<void> | void;
  onClose: () => void;
}

/** Pede o nome de uma pasta nova ou de um item renomeado. */
function NameDialog({ title, action, initial, onSubmit, onClose }: NameDialogProps) {
  const { t } = useI18n();
  const inputRef = useRef<HTMLInputElement>(null);
  const [value, setValue] = useState(initial);
  // Sem mexer no texto, o nome fica como está, mesmo com espaços nas pontas.
  const name = value === initial ? initial : value.trim();
  return (
    <FormDialog
      title={title}
      action={action}
      incomplete={!value.trim()}
      initialFocus={inputRef}
      onSubmit={() => onSubmit(name)}
      onClose={onClose}
    >
      {({ busy, error, clearError }) => (
        <>
          <input
            ref={inputRef}
            className="dlg-input"
            value={value}
            readOnly={busy}
            onFocus={(e) => e.currentTarget.select()}
            onChange={(e) => {
              setValue(e.target.value);
              clearError();
            }}
            aria-labelledby="form-title"
            aria-invalid={!value.trim() || !!error}
            aria-describedby="name-hint"
          />
          <p id="name-hint" className="dlg-hint" role="status">
            {value.trim() ? error : t("nameRequired")}
          </p>
        </>
      )}
    </FormDialog>
  );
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

interface NewTagDialogProps {
  /** Nomes já usados, como aparecem na tela. */
  taken: string[];
  onCreate: (name: string, color: string) => void;
  onClose: () => void;
}

function NewTagDialog({ taken, onCreate, onClose }: NewTagDialogProps) {
  const { t } = useI18n();
  const inputRef = useRef<HTMLInputElement>(null);
  const [value, setValue] = useState("");
  const [color, setColor] = useState(TAG_SWATCHES[4]);
  const name = value.trim().toLocaleLowerCase();
  const duplicate = taken.some((other) => other.toLocaleLowerCase() === name);
  return (
    <FormDialog
      title={t("newTag")}
      action={t("createTag")}
      incomplete={!name || duplicate}
      initialFocus={inputRef}
      onSubmit={() => onCreate(value.trim(), color)}
      onClose={onClose}
    >
      {() => (
        <>
          <input
            ref={inputRef}
            className="dlg-input"
            value={value}
            placeholder={t("newTagPlaceholder")}
            maxLength={40}
            onChange={(e) => setValue(e.target.value)}
          />
          <p className="dlg-hint" role="status">
            {duplicate ? t("tagNameTaken") : ""}
          </p>
          <div className="ctx-swatches dlg-swatches">
            {TAG_SWATCHES.map((c) => (
              <button
                key={c}
                type="button"
                className={"ctx-swatch" + (color === c ? " active" : "")}
                style={{ background: c }}
                onClick={() => setColor(c)}
                aria-label={c}
                aria-pressed={color === c}
              />
            ))}
          </div>
        </>
      )}
    </FormDialog>
  );
}

const FILEE_PRESETS: Record<string, string[]> = {
  image: ["png", "jpg", "webp", "gif", "pdf", "svg", "ico"],
  pdf: ["png", "jpg", "docx", "txt"],
  docx: ["pdf", "txt", "md", "html"],
  video: ["mp4", "webm", "gif", "mp3"],
  audio: ["mp3", "wav", "ogg", "flac"],
  text: ["pdf", "html", "docx"],
};

interface ConvertDialogProps {
  entries: FileEntry[];
  onConvert: (entries: FileEntry[], format: string) => Promise<void>;
  onClose: () => void;
}

function ConvertDialog({ entries, onConvert, onClose }: ConvertDialogProps) {
  const { t } = useI18n();
  const inputRef = useRef<HTMLInputElement>(null);
  const first = entries[0];
  const presets = FILEE_PRESETS[first?.category ?? "other"] ?? ["pdf", "png", "jpg", "zip"];
  const [value, setValue] = useState(
    () => presets.find((format) => format !== first?.extension?.toLowerCase()) ?? presets[0],
  );
  const [converting, setConverting] = useState(false);
  const format = value.trim();

  const convert = async () => {
    setConverting(true);
    try {
      await onConvert(entries, format);
    } finally {
      setConverting(false);
    }
  };

  return (
    <FormDialog
      title={t("convertWithFileeTitle")}
      action={t(converting ? "converting" : "convert")}
      incomplete={!format}
      initialFocus={inputRef}
      onSubmit={convert}
      onClose={onClose}
      onAbort={() => void api.cancelConversion()}
    >
      {({ busy, error }) => (
        <>
          <p className="dlg-desc">
            {entries.length === 1
              ? first.name
              : t("filesSelectedCount", { count: entries.length })}
          </p>
          <div className="chip-grid">
            {presets.map((preset) => (
              <button
                key={preset}
                type="button"
                className={"chip" + (format.toLowerCase() === preset ? " active" : "")}
                disabled={busy}
                onClick={() => setValue(preset)}
              >
                {preset.toUpperCase()}
              </button>
            ))}
          </div>
          <input
            ref={inputRef}
            className="dlg-input"
            value={value}
            readOnly={busy}
            placeholder={t("formatPlaceholder")}
            onChange={(e) => setValue(e.target.value)}
          />
          <p className="dlg-hint" role="status">
            {error}
          </p>
        </>
      )}
    </FormDialog>
  );
}

function OpenWithDialog({ entry, onClose }: { entry: FileEntry; onClose: () => void }) {
  const { t } = useI18n();
  const cancelRef = useRef<HTMLButtonElement>(null);
  const [apps, setApps] = useState<AppCandidate[] | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    let current = true;
    api
      .listOpenWithApps(entry.path)
      .then((found) => {
        if (current) setApps(found);
      })
      .catch((e) => {
        if (current) {
          setApps([]);
          setError(String(e));
        }
      });
    return () => {
      current = false;
    };
  }, [entry.path]);

  return (
    <ModalDialog titleId="open-with-title" role="dialog" initialFocus={cancelRef} onClose={onClose}>
      <h3 id="open-with-title">{t("openWithTitle", { name: entry.name })}</h3>
      <div className="app-list">
        {apps === null && <div className="side-empty">{t("loading")}</div>}
        {apps?.length === 0 && !error && <div className="side-empty">{t("noAppsFound")}</div>}
        {apps?.map((app) => (
          <button
            key={app.desktopId}
            type="button"
            className="ctx-item"
            onClick={() => {
              setError("");
              api
                .openPathWith(entry.path, app.desktopId)
                .then(onClose)
                .catch((e) => setError(String(e)));
            }}
          >
            {app.name}
          </button>
        ))}
      </div>
      <p className="dlg-hint" role="status">
        {error && describeUserError(error, t)}
      </p>
      <div className="dlg-actions">
        <button ref={cancelRef} type="button" className="btn" onClick={onClose}>
          {t("cancel")}
        </button>
      </div>
    </ModalDialog>
  );
}

interface DialogsProps {
  dialog: DialogState;
  onClose: () => void;
  /** Terminam quando o pedido foi atendido e rejeitam com o motivo da falha. */
  onCreateFolder: (parent: string, name: string) => Promise<void>;
  onCreateFile: (parent: string, name: string) => Promise<void>;
  onRename: (entry: FileEntry, name: string) => Promise<void>;
  onConvertFilee: (entries: FileEntry[], format: string) => Promise<void>;
  onEmptyTrash: () => void;
  onDeletePermanently: (entries: FileEntry[]) => void;
  onDeleteWithoutTrash: (entries: FileEntry[]) => void;
  onCreateTag: (name: string, color: string) => void;
  onDeleteTag: (id: string) => void;
  tagNames: string[];
}

/** A janela aberta no momento, se houver. */
export function Dialogs({
  dialog,
  onClose,
  onCreateFolder,
  onCreateFile,
  onRename,
  onConvertFilee,
  onEmptyTrash,
  onDeletePermanently,
  onDeleteWithoutTrash,
  onCreateTag,
  onDeleteTag,
  tagNames,
}: DialogsProps) {
  const { t } = useI18n();
  if (!dialog) return null;

  switch (dialog.type) {
    case "newFolder":
      return (
        <NameDialog
          title={t("newFolderTitleDlg")}
          action={t("create")}
          initial={t("newFolderDefaultName")}
          onSubmit={(name) => onCreateFolder(dialog.parent, name)}
          onClose={onClose}
        />
      );
    case "newFile":
      return (
        <NameDialog
          title={t("newFileTitleDlg")}
          action={t("create")}
          initial={t("newFileDefaultName")}
          onSubmit={(name) => onCreateFile(dialog.parent, name)}
          onClose={onClose}
        />
      );
    // O ícone de pasta tem componente próprio.
    case "folderIcon":
      return null;
    case "rename":
      return (
        <NameDialog
          title={t("renameTitleDlg")}
          action={t("renameTitleDlg")}
          initial={dialog.entry.name}
          onSubmit={(name) =>
            name === dialog.entry.name ? undefined : onRename(dialog.entry, name)
          }
          onClose={onClose}
        />
      );
    case "newTag":
      return <NewTagDialog taken={tagNames} onCreate={onCreateTag} onClose={onClose} />;
    case "confirmDeleteTag":
      return (
        <ConfirmDialog
          title={t("removeTag")}
          description={t("removeTagDesc", { name: dialog.name })}
          action={t("removeTag")}
          onConfirm={() => onDeleteTag(dialog.id)}
          onClose={onClose}
        />
      );
    case "openWith":
      return <OpenWithDialog entry={dialog.entry} onClose={onClose} />;
    case "fileeConvert":
      return (
        <ConvertDialog entries={dialog.entries} onConvert={onConvertFilee} onClose={onClose} />
      );
    case "confirmEmptyTrash":
      return (
        <ConfirmDialog
          title={t("emptyTrashQuestion")}
          description={t("emptyTrashDesc")}
          action={t("emptyTrashAction")}
          onConfirm={onEmptyTrash}
          onClose={onClose}
        />
      );
    case "confirmDeleteWithoutTrash":
    case "confirmPermanentDelete": {
      const { entries } = dialog;
      const noTrash = dialog.type === "confirmDeleteWithoutTrash";
      const what =
        entries.length === 1
          ? t("permanentDeleteOne", { name: entries[0].name })
          : t("permanentDeleteMany", { count: entries.length });
      return (
        <ConfirmDialog
          title={t("permanentDeleteQuestion")}
          description={`${noTrash ? `${t("trashNotAvailable")} ` : ""}${what} ${t("actionCannotBeUndone")}`}
          action={t("deleteAction")}
          onConfirm={() => (noTrash ? onDeleteWithoutTrash : onDeletePermanently)(entries)}
          onClose={onClose}
        />
      );
    }
  }
}
