import type {
  CleanerCategory,
  CleanerPart,
  CleanerResult,
  FsIssue,
  IssueKind,
} from "../src/types/files.ts";

const PROTECTIVE: IssueKind[] = ["symlink", "otherDevice", "linkedTrash"];

export const issue = (kind: IssueKind, path = "", detail = ""): FsIssue => ({
  kind,
  path,
  detail,
  protective: PROTECTIVE.includes(kind),
});

export const part = (id: string, over: Partial<CleanerPart> = {}): CleanerPart => ({
  id,
  name: id,
  path: `/c/${id}`,
  bytes: 10,
  itemCount: 1,
  errors: [],
  locked: false,
  ...over,
});

export const category = (over: Partial<CleanerCategory>): CleanerCategory => ({
  id: "thumbnails",
  byParts: false,
  upperBound: false,
  bytes: 5,
  itemCount: 1,
  requiresRoot: false,
  defaultSelected: true,
  parts: [],
  errors: [],
  ...over,
});

const totals = (parts: CleanerPart[]) => ({
  bytes: parts.reduce((sum, p) => sum + p.bytes, 0),
  itemCount: parts.reduce((sum, p) => sum + p.itemCount, 0),
});

export const caches = (...parts: CleanerPart[]) =>
  category({ id: "user_cache", byParts: true, parts, ...totals(parts) });

/** A Lixeira lista os itens, mas é marcada por inteiro. */
export const trash = (...parts: CleanerPart[]) =>
  category({ id: "trash", parts, ...totals(parts) });

export const result = (over: Partial<CleanerResult>): CleanerResult => ({
  freedBytes: 0,
  cleanedIds: [],
  partialIds: [],
  errors: [],
  notices: [],
  cancelled: false,
  stopped: false,
  ...over,
});
