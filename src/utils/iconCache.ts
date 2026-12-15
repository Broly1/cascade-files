import { useEffect, useState } from "react";
import { api } from "../api/tauri";

const COMPOUND_EXTS = [
  ".tar.gz",
  ".tar.xz",
  ".tar.bz2",
  ".tar.zst",
  ".tar.lz",
  ".tar.lzma",
];

export function iconKeyForFile(name: string): string {
  const lower = name.toLowerCase();
  for (const suffix of COMPOUND_EXTS) {
    if (lower.endsWith(suffix)) {
      return `file${suffix}`;
    }
  }
  const dot = lower.lastIndexOf(".");
  if (dot > 0 && dot < lower.length - 1) {
    return `file${lower.slice(dot)}`;
  }
  return name.slice(0, 64);
}

const resolved = new Map<string, string | null>();
/** Bumped when the icon theme changes, so mounted icons re-resolve. */
let epoch = 0;
const resetSubs = new Set<() => void>();

/** Drops resolved file-type icons (the icon theme changed) and re-renders users. */
export function resetThemeFileIcons() {
  resolved.clear();
  epoch += 1;
  for (const fn of resetSubs) fn();
}
const pending = new Set<string>();
const inFlight = new Set<string>();
const listeners = new Map<string, Set<() => void>>();
let flushScheduled = false;

function notify(key: string) {
  const subs = listeners.get(key);
  if (!subs) return;
  for (const fn of subs) {
    fn();
  }
}

function scheduleFlush() {
  if (flushScheduled) return;
  flushScheduled = true;
  queueMicrotask(() => {
    flushScheduled = false;
    if (pending.size === 0) return;
    const batch = Array.from(pending);
    pending.clear();
    for (const k of batch) {
      inFlight.add(k);
    }
    api
      .resolveMimeIcons(batch)
      .then((res) => {
        for (const k of batch) {
          inFlight.delete(k);
          resolved.set(k, res[k] ?? null);
          notify(k);
        }
      })
      .catch(() => {
        for (const k of batch) {
          inFlight.delete(k);
          resolved.set(k, null);
          notify(k);
        }
      });
  });
}

export function useThemeFileIcon(fileName: string, enabled: boolean): string | null {
  const key = enabled ? iconKeyForFile(fileName) : "";
  const [, bump] = useState(0);

  useEffect(() => {
    const onReset = () => bump((n) => n + 1);
    resetSubs.add(onReset);
    return () => {
      resetSubs.delete(onReset);
    };
  }, []);

  useEffect(() => {
    if (!enabled || !key || resolved.has(key)) return;
    let set = listeners.get(key);
    if (!set) {
      set = new Set();
      listeners.set(key, set);
    }
    const onResolve = () => bump((n) => n + 1);
    set.add(onResolve);
    if (!inFlight.has(key)) {
      pending.add(key);
      scheduleFlush();
    }
    return () => {
      const s = listeners.get(key);
      if (s) {
        s.delete(onResolve);
        if (s.size === 0) listeners.delete(key);
      }
    };
    // epoch: re-request after the icon theme changed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, enabled, epoch]);

  return enabled && key ? (resolved.get(key) ?? null) : null;
}
