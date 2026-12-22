import { useEffect, useRef, useState } from "react";
import type { ContextMenuState } from "../types/files";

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
