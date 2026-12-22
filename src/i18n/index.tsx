import { createContext, useContext, useMemo, type ReactNode } from "react";
import type {
  FileEntry,
  LanguagePreference,
  ResolvedLanguage,
  TagDef,
} from "../types/files";
import { TRANSLATIONS, type TranslationKey } from "./translations";

export const LANGUAGE_OPTIONS: { value: LanguagePreference; label?: string }[] = [
  { value: "system" },
  { value: "en", label: "English" },
  { value: "pt-BR", label: "Português (Brasil)" },
  { value: "es", label: "Español" },
  { value: "zh-CN", label: "简体中文" },
  { value: "ru", label: "Русский" },
];

export function resolveLanguage(
  pref: LanguagePreference,
  systemLocale?: string | null,
): ResolvedLanguage {
  if (pref !== "system") return pref;
  const raw = (
    systemLocale ||
    (typeof navigator !== "undefined" ? navigator.language : "") ||
    "en"
  )
    .toLowerCase()
    .replace("_", "-");
  if (raw.startsWith("pt")) return "pt-BR";
  if (raw.startsWith("es")) return "es";
  if (raw.startsWith("zh")) return "zh-CN";
  if (raw.startsWith("ru")) return "ru";
  return "en";
}

function interpolate(template: string, vars?: Record<string, string | number>): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (_, k) =>
    k in vars ? String(vars[k]) : `{${k}}`,
  );
}

const DEFAULT_TAG_KEY_BY_ID: Record<string, TranslationKey> = {
  red: "tagRed",
  orange: "tagOrange",
  yellow: "tagYellow",
  green: "tagGreen",
  blue: "tagBlue",
  purple: "tagPurple",
  gray: "tagGray",
};

const DEFAULT_TAG_NAMES_PT: Record<string, string> = {
  red: "Vermelho",
  orange: "Laranja",
  yellow: "Amarelo",
  green: "Verde",
  blue: "Azul",
  purple: "Roxo",
  gray: "Cinza",
};

const PLACE_KEY_BY_ID: Record<string, TranslationKey> = {
  home: "placeHome",
  recent: "placeRecent",
  documents: "placeDocuments",
  pictures: "placePictures",
  music: "placeMusic",
  videos: "placeVideos",
  downloads: "placeDownloads",
  trash: "placeTrash",
};

const STORAGE_CAT_KEY_BY_ID: Record<string, TranslationKey> = {
  apps: "catApps",
  images: "catImages",
  documents: "catDocuments",
  videos: "catVideos",
  audio: "catAudio",
  other: "catOther",
};

const CLEANER_KEYS_BY_ID: Record<string, { name: TranslationKey; desc: TranslationKey }> = {
  trash: { name: "cleanerTrashName", desc: "cleanerTrashDesc" },
  thumbnails: { name: "cleanerThumbsName", desc: "cleanerThumbsDesc" },
  user_cache: { name: "cleanerUserCacheName", desc: "cleanerUserCacheDesc" },
  flatpak_cache: { name: "cleanerFlatpakName", desc: "cleanerFlatpakDesc" },
  user_tmp: { name: "cleanerTmpName", desc: "cleanerTmpDesc" },
  folder_icons: { name: "cleanerFolderIconsName", desc: "cleanerFolderIconsDesc" },
  apt_cache: { name: "cleanerAptName", desc: "cleanerAptDesc" },
  pacman_cache: { name: "cleanerPacmanName", desc: "cleanerPacmanDesc" },
  dnf_cache: { name: "cleanerDnfName", desc: "cleanerDnfDesc" },
  system_logs: { name: "cleanerLogsName", desc: "cleanerLogsDesc" },
};

export interface I18nApi {
  lang: ResolvedLanguage;
  t: (key: TranslationKey, vars?: Record<string, string | number>) => string;
  placeLabel: (id: string, fallback: string) => string;
  driveLabel: (drive: { mountPoint: string; name: string }) => string;
  tagLabel: (tag: TagDef) => string;
  storageCategoryLabel: (id: string, fallback: string) => string;
  cleanerCategoryCopy: (
    id: string,
    fallbackName: string,
    fallbackDesc: string,
  ) => { name: string; description: string };
  formatFileKind: (entry: FileEntry) => string;
}

export function createI18n(lang: ResolvedLanguage): I18nApi {
  const dict = TRANSLATIONS[lang] ?? TRANSLATIONS.en;
  const t = (key: TranslationKey, vars?: Record<string, string | number>) =>
    interpolate(dict[key] ?? TRANSLATIONS.en[key], vars);

  const placeLabel = (id: string, fallback: string) => {
    const k = PLACE_KEY_BY_ID[id];
    return k ? t(k) : fallback;
  };

  const driveLabel = (drive: { mountPoint: string; name: string }) => {
    if (
      drive.mountPoint === "/" &&
      (!drive.name || drive.name === "Sistema de Arquivos" || drive.name === "File System")
    ) {
      return t("fileSystem");
    }
    return drive.name;
  };

  const tagLabel = (tag: TagDef) => {
    const k = DEFAULT_TAG_KEY_BY_ID[tag.id];
    if (k && tag.name === DEFAULT_TAG_NAMES_PT[tag.id]) {
      return t(k);
    }
    return tag.name;
  };

  const storageCategoryLabel = (id: string, fallback: string) => {
    const k = STORAGE_CAT_KEY_BY_ID[id];
    return k ? t(k) : fallback;
  };

  const cleanerCategoryCopy = (id: string, fallbackName: string, fallbackDesc: string) => {
    const k = CLEANER_KEYS_BY_ID[id];
    if (!k) return { name: fallbackName, description: fallbackDesc };
    return { name: t(k.name), description: t(k.desc) };
  };

  const formatFileKind = (entry: FileEntry): string => {
    if (entry.isDir) return t("kindFolder");
    const lower = entry.name.toLowerCase();
    if (
      [".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst", ".tar.lz", ".tar.lzma", ".tgz"].some((s) =>
        lower.endsWith(s),
      )
    ) {
      return t("kindTarArchive");
    }
    const ext = (entry.extension ?? "").toLowerCase();
    const up = ext.toUpperCase();
    switch (ext) {
      case "png":
      case "jpg":
      case "jpeg":
      case "gif":
      case "webp":
      case "bmp":
      case "svg":
      case "avif":
      case "ico":
        return t("kindImage", { ext: up });
      case "mp4":
      case "mkv":
      case "webm":
      case "mov":
      case "avi":
      case "m4v":
        return t("kindVideo", { ext: up });
      case "mp3":
      case "flac":
      case "ogg":
      case "wav":
      case "m4a":
      case "opus":
      case "aac":
        return t("kindAudio", { ext: up });
      case "zip":
      case "tar":
      case "gz":
      case "xz":
      case "7z":
      case "rar":
      case "bz2":
      case "zst":
        return t("kindArchive", { ext: up });
      case "deb":
        return t("kindDeb");
      case "rpm":
        return t("kindRpm");
      case "flatpak":
      case "flatpakref":
      case "flatpakrepo":
        return t("kindFlatpak");
      case "snap":
        return t("kindSnap");
      case "appimage":
        return t("kindAppImage");
      case "exe":
      case "msi":
        return t("kindWinExe");
      case "bin":
      case "run":
        return t("kindExe");
      case "iso":
      case "img":
        return t("kindDiskImg");
      case "psd":
      case "psb":
        return t("kindPsd");
      case "pdf":
        return t("kindPdf");
      case "docx":
        return t("kindWord");
      case "odt":
        return t("kindOdt");
      case "xlsx":
      case "xls":
      case "ods":
        return t("kindSpreadsheet");
      case "pptx":
      case "ppt":
      case "odp":
        return t("kindPresentation");
      case "rs":
        return t("kindCode", { lang: "Rust" });
      case "ts":
      case "tsx":
        return t("kindCode", { lang: "TypeScript" });
      case "js":
      case "jsx":
      case "mjs":
        return t("kindCode", { lang: "JavaScript" });
      case "py":
        return t("kindCode", { lang: "Python" });
      case "html":
      case "css":
      case "json":
      case "toml":
      case "yaml":
      case "yml":
      case "xml":
      case "sh":
      case "c":
      case "h":
      case "cpp":
      case "go":
      case "java":
      case "sql":
      case "ini":
      case "conf":
      case "desktop":
        return t("kindCode", { lang: up });
      case "md":
      case "txt":
      case "log":
      case "csv":
      case "tsv":
        return t("kindText", { ext: up });
      case "":
        return t("kindFile");
      default:
        return t("kindExtFile", { ext: up });
    }
  };

  return {
    lang,
    t,
    placeLabel,
    driveLabel,
    tagLabel,
    storageCategoryLabel,
    cleanerCategoryCopy,
    formatFileKind,
  };
}

const I18nContext = createContext<I18nApi>(createI18n("en"));

export function I18nProvider({
  lang,
  children,
}: {
  lang: ResolvedLanguage;
  children: ReactNode;
}) {
  const value = useMemo(() => createI18n(lang), [lang]);
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18nApi {
  return useContext(I18nContext);
}
