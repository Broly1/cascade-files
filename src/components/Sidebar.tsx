import { HardDrive, Network, PieChart, Pin, Plus, Sparkles, X, Eject } from "lucide-react";
import { useEffect, useState, type HTMLAttributes, type ReactNode } from "react";
import { useI18n } from "../i18n";
import type { DriveInfo, NetworkMount, SidebarPlace, TagDef } from "../types/files";
import { formatBytes } from "../utils/format";
import { ThemedPlaceIcon } from "./FileIcon";
import { SystemIcon } from "../utils/systemIcons";
import { FolderGlyph } from "./FolderGlyph";

const DEFAULT_TAG_IDS = new Set(["red", "orange", "yellow", "green", "blue", "purple", "gray"]);

interface Props {
  places: SidebarPlace[];
  pinned: string[];
  drives: DriveInfo[];
  network: NetworkMount[];
  tags: TagDef[];
  tagCounts: Record<string, number>;
  folderColors: Record<string, string>;
  activePath: string;
  onNavigate: (path: string) => void;
  onUnpin: (path: string) => void;
  onEject: (mountPoint: string) => void;
  onDropOnPath: (destPath: string, copy: boolean, dt?: DataTransfer, forceMove?: boolean) => void;
  onDropToTrash: () => void;
  onDropToPin: () => void;
  onSelectTag: (tagId: string) => void;
  onDropToTag: (tagId: string) => void;
  onNewTag: () => void;
  onDeleteTag: (tagId: string) => void;
}

interface SideItemProps {
  label: string;
  title: string;
  active: boolean;
  dropTarget: boolean;
  icon: ReactNode;
  onOpen: () => void;
  /** Eventos de arrastar e soltar. */
  drop?: HTMLAttributes<HTMLDivElement>;
  /** O que vai no lugar do nome, quando não é só ele. */
  content?: ReactNode;
  badge?: ReactNode;
  /** Um botão ao lado: fica fora do principal, porque um não pode conter o outro. */
  action?: ReactNode;
}

/** Uma linha da barra lateral, que o teclado também alcança. */
function SideItem({
  label,
  title,
  active,
  dropTarget,
  icon,
  onOpen,
  drop,
  content,
  badge,
  action,
}: SideItemProps) {
  return (
    <div
      className={"side-item" + (active ? " active" : "") + (dropTarget ? " drop-target" : "")}
      title={title}
      {...drop}
    >
      <button
        type="button"
        className="side-main"
        aria-current={active ? "page" : undefined}
        onClick={onOpen}
      >
        {icon}
        {content ?? <span className="side-label">{label}</span>}
        {badge}
      </button>
      {action}
    </div>
  );
}

export function Sidebar(p: Props) {
  const { lang, t, placeLabel, driveLabel, tagLabel } = useI18n();
  const [dropId, setDropId] = useState<string | null>(null);

  useEffect(() => {
    const clear = () => setDropId(null);
    window.addEventListener("dragend", clear);
    window.addEventListener("drop", clear);
    window.addEventListener("blur", clear);
    window.addEventListener("pointerdown", clear);
    return () => {
      window.removeEventListener("dragend", clear);
      window.removeEventListener("drop", clear);
      window.removeEventListener("blur", clear);
      window.removeEventListener("pointerdown", clear);
    };
  }, []);

  const dropProps = (
    id: string,
    onDrop: (copy: boolean, dt: DataTransfer, forceMove: boolean) => void,
    disabled = false,
  ) => ({
    onDragOver: (e: React.DragEvent) => {
      if (disabled) return;
      e.preventDefault();
      e.stopPropagation();
      e.dataTransfer.dropEffect = e.ctrlKey ? "copy" : "move";
      setDropId(id);
    },
    onDragLeave: (e: React.DragEvent) => {
      const rel = e.relatedTarget as Node | null;
      if (rel && e.currentTarget.contains(rel)) return;
      setDropId((d) => (d === id ? null : d));
    },
    onDrop: (e: React.DragEvent) => {
      if (disabled) return;
      e.preventDefault();
      e.stopPropagation();
      setDropId(null);
      onDrop(e.ctrlKey, e.dataTransfer, e.shiftKey);
    },
  });

  const item = (
    key: string,
    path: string,
    icon: ReactNode,
    label: string,
    extra?: { badge?: ReactNode; action?: ReactNode },
    dnd?: ReturnType<typeof dropProps>,
  ) => (
    <SideItem
      key={key}
      label={label}
      title={path}
      active={p.activePath === path}
      dropTarget={dropId === key}
      icon={icon}
      onOpen={() => p.onNavigate(path)}
      drop={dnd}
      {...extra}
    />
  );

  return (
    <aside className="sidebar">
      <div className="side-section">
        <div className="side-title">{t("sideSystem")}</div>
        {item(
          "sys-storage",
          "cascade://storage",
          <PieChart size={15} strokeWidth={1.8} />,
          t("storage"),
        )}
        {item(
          "sys-cleaner",
          "cascade://cleaner",
          <Sparkles size={15} strokeWidth={1.8} />,
          t("cleaner"),
        )}
      </div>
      <div className="side-section">
        <div className="side-title">{t("sidePlaces")}</div>
        {p.places.map((pl) =>
          item(
            pl.id,
            pl.path,
            <ThemedPlaceIcon placeId={pl.id} icon={pl.icon} />,
            placeLabel(pl.id, pl.name),
            undefined,
            dropProps(
              pl.id,
              (copy, dt, forceMove) => {
                if (pl.kind === "trash") p.onDropToTrash();
                else if (pl.kind === "standard") p.onDropOnPath(pl.path, copy, dt, forceMove);
              },
              pl.kind === "recent",
            ),
          ),
        )}
      </div>

      <div
        className={"side-section" + (dropId === "pinned-zone" ? " drop-target" : "")}
        {...dropProps("pinned-zone", () => p.onDropToPin())}
      >
        <div className="side-title">{t("sidePinned")}</div>
        {p.pinned.length === 0 && (
          <div className="side-empty">{t("sidePinnedEmpty")}</div>
        )}
        {p.pinned.map((path) => {
          const fcol = p.folderColors[path];
          return item(
            "pin" + path,
            path,
            <FolderGlyph
              path={path}
              size={15}
              color={fcol}
              fallback={
                fcol ? (
                  <Pin size={15} strokeWidth={1.8} style={{ color: fcol }} />
                ) : (
                  <SystemIcon
                    name="folder"
                    size={16}
                    fallback={<Pin size={15} strokeWidth={1.8} />}
                  />
                )
              }
            />,
            path.split("/").pop() || path,
            {
              action: (
                <button
                  type="button"
                  className="side-x"
                  title={t("unpin")}
                  aria-label={t("unpin")}
                  onClick={() => p.onUnpin(path)}
                >
                  <X size={12} />
                </button>
              ),
            },
            dropProps("pin" + path, (copy, dt, forceMove) =>
              p.onDropOnPath(path, copy, dt, forceMove),
            ),
          );
        })}
      </div>

      <div className="side-section">
        <div className="side-title">{t("sideDrives")}</div>
        {p.drives.map((d) => {
          const pct = d.totalBytes ? Math.min(100, (d.usedBytes / d.totalBytes) * 100) : 0;
          const key = "drv" + d.mountPoint;
          const label = driveLabel(d);
          return (
            <SideItem
              key={d.mountPoint}
              label={label}
              title={t("driveTooltip", {
                device: d.device,
                avail: formatBytes(d.availBytes, lang),
                total: formatBytes(d.totalBytes, lang),
              })}
              active={p.activePath === d.mountPoint}
              dropTarget={dropId === key}
              icon={
                <SystemIcon
                  name={d.removable ? "drive-removable-media" : "drive-harddisk"}
                  size={16}
                  fallback={<HardDrive size={15} strokeWidth={1.8} />}
                />
              }
              onOpen={() => p.onNavigate(d.mountPoint)}
              drop={dropProps(key, (copy, dt, forceMove) =>
                p.onDropOnPath(d.mountPoint, copy, dt, forceMove),
              )}
              content={
                <span className="drive-main">
                  <span className="side-label">{label}</span>
                  <span className="usage">
                    <span className="usage-bar" style={{ width: `${pct}%` }} />
                  </span>
                </span>
              }
              action={
                d.removable && (
                  <button
                    type="button"
                    className="side-x always"
                    title={t("eject")}
                    aria-label={t("eject")}
                    onClick={() => p.onEject(d.mountPoint)}
                  >
                    <Eject size={13} />
                  </button>
                )
              }
            />
          );
        })}
      </div>

      <div className="side-section">
        <div className="side-title">{t("sideNetwork")}</div>
        {p.network.length === 0 && (
          <div className="side-empty">{t("sideNetworkEmpty")}</div>
        )}
        {p.network.map((n) =>
          item(
            "net" + n.path,
            n.path,
            <SystemIcon
              name="folder-remote"
              size={16}
              fallback={<Network size={15} strokeWidth={1.8} />}
            />,
            n.name,
            { badge: <span className="badge">{n.protocol}</span> },
            dropProps("net" + n.path, (copy, dt, forceMove) =>
              p.onDropOnPath(n.path, copy, dt, forceMove),
            ),
          ),
        )}
      </div>

      <div className="side-section">
        <div className="side-title-row">
          <div className="side-title">{t("sideTags")}</div>
          <button
            type="button"
            className="side-add"
            title={t("newTag")}
            onClick={p.onNewTag}
          >
            <Plus size={12} />
          </button>
        </div>
        {p.tags.map((tag) => {
          const key = "tag-" + tag.id;
          const tagPath = `cascade://tag/${tag.id}`;
          const count = p.tagCounts[tag.id] ?? 0;
          const custom = !DEFAULT_TAG_IDS.has(tag.id);
          const label = tagLabel(tag);
          return (
            <SideItem
              key={tag.id}
              label={label}
              title={`${t("tagFallback")}: ${label}`}
              active={p.activePath === tagPath}
              dropTarget={dropId === key}
              icon={<span className="side-tag-dot" style={{ background: tag.color }} />}
              onOpen={() => p.onSelectTag(tag.id)}
              drop={dropProps(key, () => p.onDropToTag(tag.id))}
              badge={count > 0 && <span className="badge">{count}</span>}
              action={
                custom && (
                  <button
                    type="button"
                    className="side-x"
                    title={t("removeTag")}
                    aria-label={t("removeTag")}
                    onClick={() => p.onDeleteTag(tag.id)}
                  >
                    <X size={12} />
                  </button>
                )
              }
            />
          );
        })}
      </div>
    </aside>
  );
}
