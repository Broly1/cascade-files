import { Eject, ExternalLink, HardDrive, RefreshCw, Usb } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { useI18n } from "../i18n";
import type { DriveInfo, DriveStorageReport } from "../types/files";
import { formatBytes } from "../utils/format";
import { SystemIcon } from "../utils/systemIcons";

const SCAN_PIXELS = (() => {
  const out: { x: number; y: number; phase: number; base: number }[] = [];
  for (let r = 0; r < 8; r++) {
    for (let c = 0; c < 9; c++) {
      const hash = ((r * 37 + c * 17) % 11) / 11;
      out.push({
        x: 13 + c * 4.3,
        y: 16 + r * 4.2,
        phase: (r * 0.7 + c * 1.1) % (Math.PI * 2),
        base: hash > 0.32 ? 1 : 0.35,
      });
    }
  }
  return out;
})();

function easeInOutCubic(t: number): number {
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
}

function DiskScanLoader() {
  const rawId = useId();
  const uid = rawId.replace(/[^a-zA-Z0-9_-]/g, "");
  const leftRectRef = useRef<SVGRectElement>(null);
  const rightRectRef = useRef<SVGRectElement>(null);
  const beamRef = useRef<SVGLineElement>(null);
  const glowRef = useRef<SVGRectElement>(null);
  const pixelRefs = useRef<(SVGRectElement | null)[]>([]);

  useEffect(() => {
    const reduced =
      typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches;
    if (reduced) return;

    let raf = 0;
    const tick = (now: number) => {
      const cycle = (now % 3200) / 3200;
      let progress: number;
      if (cycle < 0.4) {
        progress = easeInOutCubic(cycle / 0.4);
      } else if (cycle < 0.5) {
        progress = 1;
      } else if (cycle < 0.9) {
        progress = 1 - easeInOutCubic((cycle - 0.5) / 0.4);
      } else {
        progress = 0;
      }
      const x = 8 + progress * 48;
      const xStr = x.toFixed(2);
      const rightW = Math.max(0, 64 - x).toFixed(2);

      leftRectRef.current?.setAttribute("width", xStr);
      rightRectRef.current?.setAttribute("x", xStr);
      rightRectRef.current?.setAttribute("width", rightW);
      beamRef.current?.setAttribute("x1", xStr);
      beamRef.current?.setAttribute("x2", xStr);
      glowRef.current?.setAttribute("x", (x - 3).toFixed(2));

      for (let i = 0; i < SCAN_PIXELS.length; i++) {
        const node = pixelRefs.current[i];
        if (!node) continue;
        const p = SCAN_PIXELS[i];
        const twinkle = 0.25 + 0.7 * (0.5 + 0.5 * Math.sin(now * 0.008 + p.phase)) * p.base;
        node.setAttribute("opacity", twinkle.toFixed(2));
      }
      raf = window.requestAnimationFrame(tick);
    };
    raf = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(raf);
  }, []);

  return (
    <svg
      className="storage-scan-svg"
      width={64}
      height={64}
      viewBox="0 0 64 64"
      fill="none"
      aria-hidden="true"
    >
      <defs>
        <clipPath id={`scan-l-${uid}`}>
          <rect ref={leftRectRef} x={0} y={0} width={32} height={64} />
        </clipPath>
        <clipPath id={`scan-r-${uid}`}>
          <rect ref={rightRectRef} x={32} y={0} width={32} height={64} />
        </clipPath>
      </defs>

      <g
        clipPath={`url(#scan-l-${uid})`}
        stroke="var(--text)"
        strokeWidth={2.6}
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <rect x={10} y={11} width={44} height={42} rx={9} />
        <circle cx={32} cy={29} r={12.5} />
        <circle cx={32} cy={29} r={3.5} />
        <path d="M42 46l-7.5-9.5" />
        <circle cx={43.5} cy={47} r={1.8} fill="var(--accent)" stroke="none" />
      </g>

      <g clipPath={`url(#scan-r-${uid})`}>
        <rect
          x={10}
          y={11}
          width={44}
          height={42}
          rx={9}
          stroke="var(--text)"
          strokeWidth={2.6}
          fill="none"
        />
        {SCAN_PIXELS.map((p, i) => (
          <rect
            key={i}
            ref={(el) => {
              pixelRefs.current[i] = el;
            }}
            x={p.x.toFixed(1)}
            y={p.y.toFixed(1)}
            width={2.8}
            height={2.8}
            rx={0.7}
            fill="var(--text-dim-strong)"
            opacity={0.65}
          />
        ))}
      </g>

      <rect
        ref={glowRef}
        x={29}
        y={9}
        width={6}
        height={46}
        rx={3}
        fill="var(--accent)"
        opacity={0.14}
      />
      <line
        ref={beamRef}
        x1={32}
        y1={8}
        x2={32}
        y2={56}
        stroke="var(--accent)"
        strokeWidth={2.6}
        strokeLinecap="round"
      />
    </svg>
  );
}

interface Props {
  drives: DriveInfo[];
  reports: Record<string, DriveStorageReport>;
  loading: Record<string, boolean>;
  onRefreshAll: () => void;
  onOpenDrive: (mountPoint: string) => void;
  onEjectDrive: (mountPoint: string) => void;
}

function DonutChart({
  report,
  loading,
  hoveredId,
  onHover,
}: {
  report?: DriveStorageReport;
  loading: boolean;
  hoveredId: string | null;
  onHover: (id: string | null) => void;
}) {
  const { lang, t, storageCategoryLabel } = useI18n();
  const size = 224;
  const stroke = 40;
  const hoverStroke = 45;
  const pad = 10;
  const r = (size - hoverStroke - pad) / 2;
  const circ = 2 * Math.PI * r;
  const total = report?.totalBytes ?? 0;

  const nonEmpty = report && total > 0 ? report.categories.filter((c) => c.bytes > 0) : [];
  const MIN_ARC = 9;
  const rawLens = nonEmpty.map((c) => (c.bytes / total) * circ);
  let added = 0;
  const adjusted = rawLens.map((len) => {
    if (len < MIN_ARC) {
      added += MIN_ARC - len;
      return MIN_ARC;
    }
    return len;
  });
  if (added > 0) {
    const reducible = adjusted.reduce((acc, l) => acc + (l > MIN_ARC + 4 ? l - (MIN_ARC + 4) : 0), 0);
    if (reducible > 0) {
      for (let i = 0; i < adjusted.length; i++) {
        if (adjusted[i] > MIN_ARC + 4) {
          const share = ((adjusted[i] - (MIN_ARC + 4)) / reducible) * Math.min(added, reducible);
          adjusted[i] -= share;
        }
      }
    }
  }
  const sumLens = adjusted.reduce((a, b) => a + b, 0);
  const scale = sumLens > circ ? circ / sumLens : 1;

  let offset = 0;
  const segments = nonEmpty.map((cat, i) => {
    const len = adjusted[i] * scale;
    const drawLen = Math.max(len - 1.5, 2);
    const dashOffset = -offset;
    offset += len;
    const dec = lang === "pt-BR" || lang === "es" || lang === "ru" ? "," : ".";
    const pct = ((cat.bytes / total) * 100).toFixed(1).replace(".", dec);
    return { cat, len, drawLen, dashOffset, pct };
  });

  const hovered = hoveredId ? segments.find((s) => s.cat.id === hoveredId) : undefined;

  return (
    <div className="storage-donut-wrap">
      <svg
        width={size}
        height={size}
        viewBox={`0 0 ${size} ${size}`}
        className={"storage-donut" + (loading ? " loading" : "")}
      >
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke="var(--storage-track)"
          strokeWidth={stroke}
        />
        <g transform={`rotate(-90 ${size / 2} ${size / 2})`}>
          {segments.map((s) => (
            <circle
              key={s.cat.id}
              cx={size / 2}
              cy={size / 2}
              r={r}
              fill="none"
              stroke={s.cat.color}
              strokeWidth={hoveredId === s.cat.id ? hoverStroke : stroke}
              strokeDasharray={`${s.drawLen} ${circ}`}
              strokeDashoffset={s.dashOffset}
              strokeLinecap="butt"
              className="storage-arc"
              onMouseEnter={() => onHover(s.cat.id)}
              onMouseLeave={() => onHover(null)}
            />
          ))}
        </g>
      </svg>
      <div className="storage-donut-center">
        {hovered ? (
          <>
            <span className="storage-center-kicker">
              {storageCategoryLabel(hovered.cat.id, hovered.cat.label)}
            </span>
            <strong className="storage-center-val">{formatBytes(hovered.cat.bytes, lang)}</strong>
            <span className="storage-center-dim">{t("pctOfDisk", { pct: hovered.pct })}</span>
          </>
        ) : report ? (
          <>
            <span className="storage-center-kicker">{t("freeLabel")}</span>
            <strong className="storage-center-val">{formatBytes(report.availBytes, lang)}</strong>
            <span className="storage-center-sep" aria-hidden="true" />
            <span className="storage-center-kicker">{t("totalLabel")}</span>
            <span className="storage-center-total">{formatBytes(report.totalBytes, lang)}</span>
          </>
        ) : (
          <span className="storage-center-sub">
            {loading ? t("calculating") : t("noData")}
          </span>
        )}
      </div>
    </div>
  );
}

export function StorageView({
  drives,
  reports,
  loading,
  onRefreshAll,
  onOpenDrive,
  onEjectDrive,
}: Props) {
  const { lang, t, driveLabel, storageCategoryLabel } = useI18n();
  const [hoveredMap, setHoveredMap] = useState<Record<string, string | null>>({});
  const ordered = [...drives].sort((a, b) => {
    if (a.mountPoint === "/") return -1;
    if (b.mountPoint === "/") return 1;
    return a.name.localeCompare(b.name);
  });

  const externalCount = ordered.filter((d) => d.mountPoint !== "/").length;

  return (
    <div className="storage-view">
      <div className="storage-head">
        <div>
          <h2>{t("storageTitle")}</h2>
          <p className="storage-subtitle">{t("storageSubtitle")}</p>
        </div>
        <button type="button" className="btn sm" onClick={onRefreshAll}>
          <RefreshCw size={13} /> {t("refresh")}
        </button>
      </div>

      <div className="storage-cards">
        {ordered.map((drv) => {
          const rep = reports[drv.mountPoint];
          const isLoading = !!loading[drv.mountPoint];
          const isRoot = drv.mountPoint === "/";
          return (
            <section key={drv.mountPoint} className="storage-card">
              <div className="storage-card-head">
                <div className="storage-card-title">
                  <SystemIcon
                    name={drv.removable ? "drive-removable-media" : "drive-harddisk"}
                    size={20}
                    fallback={drv.removable ? <Usb size={18} /> : <HardDrive size={18} />}
                  />
                  <div>
                    <div className="storage-drive-name">
                      <span>{driveLabel(drv)}</span>
                      {drv.removable && <span className="badge">{t("removableBadge")}</span>}
                      {isRoot && <span className="badge">{t("primaryBadge")}</span>}
                    </div>
                    <div className="storage-drive-meta">
                      {drv.mountPoint} • {drv.device}
                      {rep?.partial ? t("partialSample") : ""}
                    </div>
                  </div>
                </div>
                <div className="storage-card-actions">
                  <button
                    type="button"
                    className="btn sm"
                    onClick={() => onOpenDrive(drv.mountPoint)}
                    title={t("openDriveTitle")}
                  >
                    <ExternalLink size={13} /> {t("open")}
                  </button>
                  {drv.removable && (
                    <button
                      type="button"
                      className="btn sm"
                      onClick={() => onEjectDrive(drv.mountPoint)}
                      title={t("ejectDriveTitle")}
                    >
                      <Eject size={13} /> {t("eject")}
                    </button>
                  )}
                </div>
              </div>

              <div className="storage-card-body">
                <DonutChart
                  report={
                    rep ?? {
                      mountPoint: drv.mountPoint,
                      name: driveLabel(drv),
                      device: drv.device,
                      totalBytes: drv.totalBytes,
                      usedBytes: drv.usedBytes,
                      availBytes: drv.availBytes,
                      removable: drv.removable,
                      categories: [],
                      partial: false,
                    }
                  }
                  loading={isLoading}
                  hoveredId={hoveredMap[drv.mountPoint] ?? null}
                  onHover={(id) =>
                    setHoveredMap((prev) => ({ ...prev, [drv.mountPoint]: id }))
                  }
                />

                <div className="storage-legend">
                  {isLoading && !rep ? (
                    <div className="storage-scanning" role="status" aria-live="polite">
                      <DiskScanLoader />
                      <strong className="storage-scanning-label">{t("analyzingCategories")}</strong>
                    </div>
                  ) : rep ? (
                    rep.categories.map((cat) => {
                      const pct =
                        rep.totalBytes > 0
                          ? Math.min(100, (cat.bytes / rep.totalBytes) * 100)
                          : 0;
                      const isRowActive = hoveredMap[drv.mountPoint] === cat.id;
                      return (
                        <div
                          key={cat.id}
                          className={"storage-legend-row" + (isRowActive ? " active" : "")}
                          onMouseEnter={() =>
                            cat.bytes > 0 &&
                            setHoveredMap((prev) => ({ ...prev, [drv.mountPoint]: cat.id }))
                          }
                          onMouseLeave={() =>
                            setHoveredMap((prev) => ({ ...prev, [drv.mountPoint]: null }))
                          }
                        >
                          <span className="storage-dot" style={{ background: cat.color }} />
                          <div className="storage-legend-info">
                            <div className="storage-legend-top">
                              <span className="storage-cat-name">
                                {storageCategoryLabel(cat.id, cat.label)}
                              </span>
                              <span className="storage-cat-size">{formatBytes(cat.bytes, lang)}</span>
                            </div>
                            <div className="storage-mini-bar">
                              <div
                                className="storage-mini-fill"
                                style={{
                                  width: `${cat.bytes > 0 ? Math.max(pct, 2.5) : 0}%`,
                                  background: cat.color,
                                }}
                              />
                            </div>
                          </div>
                        </div>
                      );
                    })
                  ) : (
                    <div className="storage-scanning-idle">{t("clickRefreshToAnalyze")}</div>
                  )}
                </div>
              </div>
            </section>
          );
        })}
      </div>

      {externalCount === 0 && (
        <div className="storage-hint">
          {t("externalDrivesHint")}
        </div>
      )}
    </div>
  );
}
