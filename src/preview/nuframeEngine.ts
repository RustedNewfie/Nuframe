export type AppTheme = 'light' | 'dark';
export type OutputFormat = 'jpeg' | 'webp' | 'png';
export type ArchiveFormat = 'cbz' | 'cbr' | 'cb7' | 'cbt';

export const APP_VERSION = '0.3.0';
export const DEFAULT_MAX_WIDTH = 800;
export const DEFAULT_MAX_HEIGHT = 1280;
export const MIN_WIDTH = 240;
export const MAX_WIDTH = 4320;
export const MIN_HEIGHT = 320;
export const MAX_HEIGHT = 7680;
export const DEFAULT_QUALITY = 80;

export interface NuframePrefs {
  maxWidth: number;
  maxHeight: number;
  language: string;
  theme: AppTheme;
  defaultArchiveFormat: ArchiveFormat;
  defaultImageFormat: OutputFormat;
}

export const DEFAULT_PREFS: NuframePrefs = {
  maxWidth: DEFAULT_MAX_WIDTH,
  maxHeight: DEFAULT_MAX_HEIGHT,
  language: 'en',
  theme: 'light',
  defaultArchiveFormat: 'cbz',
  defaultImageFormat: 'jpeg',
};

const VALID_THEMES: ReadonlySet<AppTheme> = new Set(['light', 'dark']);
const VALID_ARCHIVE_FORMATS: ReadonlySet<ArchiveFormat> = new Set(['cbz', 'cbr', 'cb7', 'cbt']);
const VALID_OUTPUT_FORMATS: ReadonlySet<OutputFormat> = new Set(['jpeg', 'webp', 'png']);

export function sanitizePrefs(
  raw: unknown,
  validLanguages?: ReadonlyArray<string>,
): NuframePrefs {
  if (!raw || typeof raw !== 'object') {
    return DEFAULT_PREFS;
  }
  const obj = raw as Record<string, unknown>;
  const maxWidth =
    typeof obj.maxWidth === 'number' &&
    Number.isInteger(obj.maxWidth) &&
    obj.maxWidth >= MIN_WIDTH &&
    obj.maxWidth <= MAX_WIDTH
      ? obj.maxWidth
      : DEFAULT_PREFS.maxWidth;
  const maxHeight =
    typeof obj.maxHeight === 'number' &&
    Number.isInteger(obj.maxHeight) &&
    obj.maxHeight >= MIN_HEIGHT &&
    obj.maxHeight <= MAX_HEIGHT
      ? obj.maxHeight
      : DEFAULT_PREFS.maxHeight;
  const theme =
    typeof obj.theme === 'string' && VALID_THEMES.has(obj.theme as AppTheme)
      ? (obj.theme as AppTheme)
      : DEFAULT_PREFS.theme;
  const defaultArchiveFormat =
    typeof obj.defaultArchiveFormat === 'string' &&
    VALID_ARCHIVE_FORMATS.has(obj.defaultArchiveFormat as ArchiveFormat)
      ? (obj.defaultArchiveFormat as ArchiveFormat)
      : DEFAULT_PREFS.defaultArchiveFormat;
  const defaultImageFormat =
    typeof obj.defaultImageFormat === 'string' &&
    VALID_OUTPUT_FORMATS.has(obj.defaultImageFormat as OutputFormat)
      ? (obj.defaultImageFormat as OutputFormat)
      : DEFAULT_PREFS.defaultImageFormat;
  const language =
    typeof obj.language === 'string' &&
    obj.language.trim().length > 0 &&
    (!validLanguages || validLanguages.includes(obj.language))
      ? obj.language
      : DEFAULT_PREFS.language;

  return {
    maxWidth,
    maxHeight,
    language,
    theme,
    defaultArchiveFormat,
    defaultImageFormat,
  };
}

export interface MockArchiveEntry {
  path: string;
  bytes: number;
  width?: number;
  height?: number;
  hasAlpha?: boolean;
}

export interface ComicQueueItem {
  id: string;
  name: string;
  sourcePath: string;
  origBytes: number;
  format: ArchiveFormat;
  entries: MockArchiveEntry[];
  isRealFile?: boolean;
}

export interface ConversionOptions {
  format: OutputFormat;
  archiveFormat: ArchiveFormat;
  quality: number;
  lossless: boolean;
  maxWidth: number;
  maxHeight: number;
  removeOsJunk: boolean;
  flattenToRoot: boolean;
  grayscale: boolean;
}

export interface ProcessedStats {
  images: number;
  resized: number;
  flattened: number;
  osJunkRemoved: number;
  nonImagesRemoved: number;
  grayscale: number;
  issues: number;
  cbrZipFallback: boolean;
  details: Array<[string, string]>;
}

export interface ConsoleLine {
  id: string;
  kind: 'info' | 'success' | 'warning' | 'error';
  text: string;
  boldSpan?: string;
}

const MAX_COLLISION_ATTEMPTS = 10_000;

let nextConsoleIdSeq = 0;

function nextConsoleId(prefix: string): string {
  nextConsoleIdSeq += 1;
  return `${prefix}-${nextConsoleIdSeq}`;
}

export type DimensionErrorCode =
  | 'width_number'
  | 'height_number'
  | 'width_range'
  | 'height_range';

export interface DimensionValidationResult {
  ok: boolean;
  width?: number;
  height?: number;
  error?: string;
  errorCode?: DimensionErrorCode;
  widthInvalid?: boolean;
  heightInvalid?: boolean;
}

export interface DimensionErrorTemplates {
  err_width_number: string;
  err_height_number: string;
  err_width_range: string;
  err_height_range: string;
}

export function validateDimensions(widthRaw: string, heightRaw: string): DimensionValidationResult {
  const wTrim = widthRaw.trim();
  const hTrim = heightRaw.trim();
  if (!/^\d+$/.test(wTrim)) {
    return {
      ok: false,
      error: `Width must be a whole number (${MIN_WIDTH}–${MAX_WIDTH} px).`,
      errorCode: 'width_number',
      widthInvalid: true,
      heightInvalid: !/^\d+$/.test(hTrim) || Number(hTrim) < MIN_HEIGHT || Number(hTrim) > MAX_HEIGHT,
    };
  }
  if (!/^\d+$/.test(hTrim)) {
    const w = Number(wTrim);
    return {
      ok: false,
      error: `Height must be a whole number (${MIN_HEIGHT}–${MAX_HEIGHT} px).`,
      errorCode: 'height_number',
      widthInvalid: w < MIN_WIDTH || w > MAX_WIDTH,
      heightInvalid: true,
    };
  }
  const width = Number(wTrim);
  const height = Number(hTrim);
  const hOutOfRange = height < MIN_HEIGHT || height > MAX_HEIGHT;
  if (width < MIN_WIDTH || width > MAX_WIDTH) {
    return {
      ok: false,
      error: `Width must be between ${MIN_WIDTH} and ${MAX_WIDTH} px.`,
      errorCode: 'width_range',
      widthInvalid: true,
      heightInvalid: hOutOfRange,
    };
  }
  if (hOutOfRange) {
    return {
      ok: false,
      error: `Height must be between ${MIN_HEIGHT} and ${MAX_HEIGHT} px.`,
      errorCode: 'height_range',
      widthInvalid: false,
      heightInvalid: true,
    };
  }
  return { ok: true, width, height };
}

export function formatDimensionError(
  result: DimensionValidationResult,
  tr: DimensionErrorTemplates,
): string | undefined {
  if (result.ok || !result.errorCode) return result.error;
  const isWidth = result.errorCode === 'width_number' || result.errorCode === 'width_range';
  const min = String(isWidth ? MIN_WIDTH : MIN_HEIGHT);
  const max = String(isWidth ? MAX_WIDTH : MAX_HEIGHT);
  const tpl =
    result.errorCode === 'width_number'
      ? tr.err_width_number
      : result.errorCode === 'height_number'
        ? tr.err_height_number
        : result.errorCode === 'width_range'
          ? tr.err_width_range
          : tr.err_height_range;
  return tpl.replace('{min}', min).replace('{max}', max);
}

export function isSupportedComic(fileName: string): boolean {
  const base = entryFileName(fileName).toLowerCase();
  return ['.cbz', '.cbr', '.cb7', '.cbt'].some(
    (ext) => base.endsWith(ext) && base.length > ext.length,
  );
}

export function isComicInfoEntry(path: string): boolean {
  return entryFileName(path).toLowerCase() === 'comicinfo.xml';
}

export function naturalCmp(a: string, b: string): number {
  let i = 0;
  let j = 0;
  while (i < a.length && j < b.length) {
    const ca = a.charCodeAt(i);
    const cb = b.charCodeAt(j);
    const da = ca >= 48 && ca <= 57;
    const db = cb >= 48 && cb <= 57;
    if (da && db) {
      const si = i;
      const sj = j;
      while (i < a.length && a.charCodeAt(i) >= 48 && a.charCodeAt(i) <= 57) i += 1;
      while (j < b.length && b.charCodeAt(j) >= 48 && b.charCodeAt(j) <= 57) j += 1;
      const na = a.slice(si, i);
      const nb = b.slice(sj, j);
      const ta = na.replace(/^0+/, '');
      const tb = nb.replace(/^0+/, '');
      if (ta.length !== tb.length) return ta.length - tb.length;
      if (ta !== tb) return ta < tb ? -1 : 1;
      if (na.length !== nb.length) return na.length - nb.length;
    } else {
      const la = a[i].toLowerCase();
      const lb = b[j].toLowerCase();
      if (la !== lb) return la < lb ? -1 : 1;
      i += 1;
      j += 1;
    }
  }
  return a.length - i - (b.length - j);
}

export function isConvertibleImage(path: string): boolean {
  const base = entryFileName(path);
  const dotIdx = base.lastIndexOf('.');
  if (dotIdx <= 0 || dotIdx === base.length - 1) return false;
  const ext = base.slice(dotIdx + 1).toLowerCase();
  return ['jpg', 'jpeg', 'png', 'gif', 'bmp', 'tif', 'tiff', 'webp'].includes(ext);
}

export interface FileClassificationResult<T> {
  accepted: T[];
  skippedDuplicate: number;
  skippedUnsupported: number;
}

/** Classify incoming files into newly accepted comics, duplicate comics, and unsupported files. */
export function classifyIncomingComicFiles<T extends { name: string }>(
  existingNames: Iterable<string>,
  files: ReadonlyArray<T>,
): FileClassificationResult<T> {
  const seen = new Set<string>();
  for (const name of existingNames) {
    seen.add(name.toLowerCase());
  }
  const accepted: T[] = [];
  let skippedDuplicate = 0;
  let skippedUnsupported = 0;
  for (const file of files) {
    if (!isSupportedComic(file.name)) {
      skippedUnsupported += 1;
      continue;
    }
    const key = file.name.toLowerCase();
    if (seen.has(key)) {
      skippedDuplicate += 1;
      continue;
    }
    seen.add(key);
    accepted.push(file);
  }
  return { accepted, skippedDuplicate, skippedUnsupported };
}

/** Filter supported comic files deduplicating against existing queue names and within the same batch (case-insensitive). */
export function filterNewComicFiles<T extends { name: string }>(
  existingNames: Iterable<string>,
  files: ReadonlyArray<T>,
): T[] {
  return classifyIncomingComicFiles(existingNames, files).accepted;
}

export function isOsJunkEntry(path: string): boolean {
  const normalized = path.replace(/\\/g, '/').toLowerCase();
  if (normalized.startsWith('__macosx/') || normalized.includes('/__macosx/')) {
    return true;
  }
  const fileName = normalized.split('/').pop() ?? normalized;
  if (fileName.startsWith('._')) return true;
  return [
    '.ds_store',
    'thumbs.db',
    'desktop.ini',
    'ehthumbs.db',
    'ehthumbs_vista.db',
    '.localized',
  ].includes(fileName);
}

export function isInSubfolder(path: string): boolean {
  return path.replace(/\\/g, '/').replace(/^\/+/, '').includes('/');
}

export function entryFileName(path: string): string {
  const parts = path.replace(/\\/g, '/').split('/');
  return parts[parts.length - 1] || path;
}

export function uniqueRootName(candidate: string, usedLower: Set<string>): string {
  const key = candidate.toLowerCase();
  if (!usedLower.has(key)) {
    usedLower.add(key);
    return candidate;
  }
  const dotIdx = candidate.lastIndexOf('.');
  const stem = dotIdx > 0 ? candidate.slice(0, dotIdx) : candidate;
  const ext = dotIdx > 0 ? candidate.slice(dotIdx) : '';
  for (let counter = 1; counter <= MAX_COLLISION_ATTEMPTS; counter += 1) {
    const next = `${stem}_${counter}${ext}`;
    const nextKey = next.toLowerCase();
    if (!usedLower.has(nextKey)) {
      usedLower.add(nextKey);
      return next;
    }
  }
  throw new Error(`Too many filename collisions for ${candidate}`);
}

export function nonDestructiveOutputName(
  sourceName: string,
  archiveFormat: ArchiveFormat,
  existingNames: Set<string>,
): string {
  const dotIdx = sourceName.lastIndexOf('.');
  const stem = dotIdx > 0 ? sourceName.slice(0, dotIdx) : sourceName;
  const candidate = `${stem}.${archiveFormat}`;
  if (!existingNames.has(candidate.toLowerCase())) {
    return candidate;
  }
  for (let idx = 1; idx <= MAX_COLLISION_ATTEMPTS; idx += 1) {
    const alt = `${stem}-${idx}.${archiveFormat}`;
    if (!existingNames.has(alt.toLowerCase())) {
      return alt;
    }
  }
  throw new Error(`Too many output collisions for ${sourceName}`);
}

/** Exact 4-level E-Ink grayscale quantization (0, 85, 170, 255) preserving alpha. */
export function quantizeEInkGrayscale(r: number, g: number, b: number): number {
  const y = Math.round(0.2126 * r + 0.7152 * g + 0.0722 * b);
  return Math.floor((y * 3 + 127) / 255) * 85;
}

export function simulateArchiveConversion(
  item: ComicQueueItem,
  opts: ConversionOptions,
  existingOutputs: Set<string>,
): { newBytes: number; outputName: string; stats: ProcessedStats; flattenedPreview: string[] } {
  let osJunkRemoved = 0;
  let nonImagesRemoved = 0;
  let flattened = 0;
  let images = 0;
  let resized = 0;
  let grayscale = 0;
  let newBytes = 256; // ZIP central directory overhead
  const usedLower = new Set<string>();
  const flattenedPreview: string[] = [];

  const usedFinalLower = new Set<string>();
  const keptNonImages: string[] = [];
  let comicinfoPreserved = 0;
  for (const entry of item.entries) {
    if (isOsJunkEntry(entry.path) || isConvertibleImage(entry.path)) continue;
    if (!opts.removeOsJunk || isComicInfoEntry(entry.path)) {
      const normalized = entry.path.replace(/\\/g, '/');
      usedFinalLower.add(
        (opts.flattenToRoot ? entryFileName(normalized) : normalized).toLowerCase(),
      );
    }
  }
  const outputExt = opts.format === 'jpeg' ? 'jpg' : opts.format;

  for (const entry of item.entries) {
    if (isOsJunkEntry(entry.path)) {
      if (opts.removeOsJunk) {
        osJunkRemoved += 1;
        continue;
      }
      newBytes += Math.round(entry.bytes * 0.85);
      continue;
    }
    if (!isConvertibleImage(entry.path)) {
      if (isComicInfoEntry(entry.path)) {
        comicinfoPreserved += 1;
        const normalized = entry.path.replace(/\\/g, '/');
        if (opts.flattenToRoot && isInSubfolder(normalized)) flattened += 1;
        keptNonImages.push(opts.flattenToRoot ? entryFileName(normalized) : normalized);
        newBytes += Math.round(entry.bytes * 0.72);
        continue;
      }
      if (opts.removeOsJunk) {
        nonImagesRemoved += 1;
        continue;
      }
      const normalized = entry.path.replace(/\\/g, '/');
      if (opts.flattenToRoot && isInSubfolder(normalized)) flattened += 1;
      keptNonImages.push(opts.flattenToRoot ? entryFileName(normalized) : normalized);
      newBytes += Math.round(entry.bytes * 0.72);
      continue;
    }

    images += 1;
    let targetName = entry.path.replace(/\\/g, '/');
    if (opts.flattenToRoot) {
      if (isInSubfolder(targetName)) flattened += 1;
      targetName = uniqueRootName(entryFileName(targetName), usedLower);
    }
    const slashIdx = targetName.lastIndexOf('/');
    const dirPrefix = slashIdx >= 0 ? targetName.slice(0, slashIdx) : '';
    const fileName = slashIdx >= 0 ? targetName.slice(slashIdx + 1) : targetName;
    const stemDot = fileName.lastIndexOf('.');
    const stem = stemDot > 0 ? fileName.slice(0, stemDot) : fileName;
    const candidate = `${stem}.${outputExt}`;
    if (dirPrefix) {
      const first = `${dirPrefix}/${candidate}`;
      if (!usedFinalLower.has(first.toLowerCase())) {
        usedFinalLower.add(first.toLowerCase());
        flattenedPreview.push(first);
      } else {
        let assigned = false;
        for (let counter = 1; counter <= MAX_COLLISION_ATTEMPTS; counter += 1) {
          const alt = `${dirPrefix}/${stem}_${counter}.${outputExt}`;
          if (!usedFinalLower.has(alt.toLowerCase())) {
            usedFinalLower.add(alt.toLowerCase());
            flattenedPreview.push(alt);
            assigned = true;
            break;
          }
        }
        if (!assigned) {
          throw new Error(`Too many filename collisions for ${first}`);
        }
      }
    } else {
      flattenedPreview.push(uniqueRootName(candidate, usedFinalLower));
    }

    const origW = entry.width ?? 1400;
    const origH = entry.height ?? 2100;
    let scale = 1;
    if (origW > opts.maxWidth || origH > opts.maxHeight) {
      scale = Math.min(opts.maxWidth / origW, opts.maxHeight / origH);
      resized += 1;
    }

    // Estimate realistic compressed page size proportional to pixel count & codec
    const pixelFactor = scale * scale;
    let codecFactor = 0.42;
    if (opts.format === 'jpeg') {
      codecFactor = 0.16 + (opts.quality / 100) * 0.34;
    } else if (opts.format === 'webp') {
      codecFactor = opts.lossless ? 0.52 : 0.11 + (opts.quality / 100) * 0.25;
    } else {
      codecFactor = 0.68;
    }
    if (opts.grayscale) {
      grayscale += 1;
      codecFactor *= 0.62;
    }
    // Stored images in .cbz/.cbr ZIP and .cbt tar are not DEFLATE-9 compressed.
    const zipFactor =
      opts.archiveFormat === 'cbt' || opts.archiveFormat === 'cbz' || opts.archiveFormat === 'cbr'
        ? 1.0
        : 0.94;
    newBytes += Math.max(4096, Math.round(entry.bytes * pixelFactor * codecFactor * zipFactor));
  }

  flattenedPreview.push(...keptNonImages);
  flattenedPreview.sort(naturalCmp);

  const outputName = nonDestructiveOutputName(item.name, opts.archiveFormat, existingOutputs);
  const details: Array<[string, string]> = [];
  let issues = 0;
  if (comicinfoPreserved > 0) {
    details.push(['ComicInfo.xml', 'preserved']);
  }
  if (images === 0) {
    issues = 1;
    details.push(['warning', 'No convertible image pages found in archive']);
  }
  const cbrZipFallback = opts.archiveFormat === 'cbr';
  if (cbrZipFallback) {
    details.push(['container', 'ZIP (Stored pages, DEFLATE-9 text/XML; .cbr extension, no system rar)']);
  } else if (opts.archiveFormat === 'cb7') {
    details.push(['container', '7z (LZMA2 via pure-Rust sevenz-rust2)']);
  } else if (opts.archiveFormat === 'cbt') {
    details.push(['container', 'tar (GNU header, mode 0644, mtime 0)']);
  }

  return {
    newBytes,
    outputName,
    flattenedPreview,
    stats: {
      images,
      resized,
      flattened,
      osJunkRemoved,
      nonImagesRemoved,
      grayscale,
      issues,
      cbrZipFallback,
      details,
    },
  };
}

export interface LogLabelTemplates {
  log_images: string;
  log_resized: string;
  log_flattened: string;
  log_junk_removed: string;
  log_grayscale: string;
  log_issues: string;
}

const DEFAULT_LOG_LABELS: LogLabelTemplates = {
  log_images: 'images',
  log_resized: 'resized',
  log_flattened: 'flattened',
  log_junk_removed: 'junk scrubbed',
  log_grayscale: 'grayscale',
  log_issues: 'issues',
};

export interface SummaryLabelTemplates {
  summary_mid: string;
  summary_tail: string;
  summary_saved: string;
}

const DEFAULT_SUMMARY_LABELS: SummaryLabelTemplates = {
  summary_mid: ' out of ',
  summary_tail: ' successfully converted - ',
  summary_saved: 'Saved',
};

export function formatCompactLogLine(
  fileName: string,
  origBytes: number,
  newBytes: number,
  stats: ProcessedStats,
  format: OutputFormat,
  labels: LogLabelTemplates = DEFAULT_LOG_LABELS,
): ConsoleLine {
  const pct = origBytes > 0 ? (100 * (origBytes - newBytes)) / origBytes : 0;
  const sizeSpan = `${(origBytes / 1e6).toFixed(2)}→${(newBytes / 1e6).toFixed(2)} MB (${pct >= 0 ? '+' : ''}${pct.toFixed(1)}%)`;
  const parts = [`${stats.images} ${labels.log_images} (${format.toUpperCase()})`];
  if (stats.resized > 0) parts.push(`${stats.resized} ${labels.log_resized}`);
  if (stats.flattened > 0) parts.push(`${stats.flattened} ${labels.log_flattened}`);
  const scrubbed = stats.osJunkRemoved + stats.nonImagesRemoved;
  if (scrubbed > 0) parts.push(`${scrubbed} ${labels.log_junk_removed}`);
  if (stats.grayscale > 0) parts.push(`${stats.grayscale} ${labels.log_grayscale}`);
  if (stats.issues > 0) parts.push(`${stats.issues} ${labels.log_issues}`);
  const hasIssues = stats.issues > 0;
  return {
    id: nextConsoleId(fileName),
    kind: hasIssues ? 'warning' : 'success',
    text: `${hasIssues ? '⚠' : '✓'} ${fileName}: ${sizeSpan} · ${parts.join(', ')}`,
    boldSpan: sizeSpan,
  };
}

export function formatBatchSummaryLine(
  successCount: number,
  totalCount: number,
  totalOrigBytes: number,
  totalNewBytes: number,
  labels: SummaryLabelTemplates = DEFAULT_SUMMARY_LABELS,
): ConsoleLine {
  const savedBytes = totalOrigBytes - totalNewBytes;
  const savedMb = savedBytes / 1e6;
  const pct = totalOrigBytes > 0 ? (100 * savedBytes) / totalOrigBytes : 0;
  const boldSpan =
    savedMb >= 0
      ? `${labels.summary_saved} ${savedMb.toFixed(2)} MB (${pct.toFixed(1)}%)`
      : `+${(-savedMb).toFixed(2)} MB (${pct.toFixed(1)}%)`;
  return {
    id: nextConsoleId('summary'),
    kind: successCount > 0 ? 'success' : 'error',
    text: `${successCount}${labels.summary_mid}${totalCount}${labels.summary_tail}${boldSpan}`,
    boldSpan,
  };
}

export interface QueueRowMeta {
  pageCount: number;
  junkCount: number;
  hasNested: boolean;
}

/** Compute page, junk, and subfolder metadata for a queued archive row. */
export function summarizeQueueRow(item: ComicQueueItem): QueueRowMeta {
  let pageCount = 0;
  let junkCount = 0;
  let hasNested = false;
  for (const entry of item.entries) {
    if (isOsJunkEntry(entry.path)) {
      junkCount += 1;
    } else if (isConvertibleImage(entry.path)) {
      pageCount += 1;
    } else if (!isComicInfoEntry(entry.path)) {
      junkCount += 1;
    }
    if (!hasNested && isInSubfolder(entry.path)) {
      hasNested = true;
    }
  }
  return { pageCount, junkCount, hasNested };
}

/** Format an accurate status notice for added, duplicate, and unsupported file drops. */
export function formatDropNotice(
  counts: { added: number; skippedDuplicate: number; skippedUnsupported: number },
  labels: {
    notice_added_files: string;
    notice_unsupported_files: string;
    notice_duplicate_files?: string;
    notice_unsupported_count?: string;
  },
): string | null {
  const { added, skippedDuplicate, skippedUnsupported } = counts;
  if (added === 0 && skippedDuplicate === 0 && skippedUnsupported === 0) {
    return null;
  }
  const parts: string[] = [];
  if (added > 0) {
    parts.push(labels.notice_added_files.replace('{count}', String(added)));
  }
  if (skippedDuplicate > 0) {
    const dupTpl =
      labels.notice_duplicate_files ?? 'Skipped {count} duplicate(s) already in queue.';
    parts.push(dupTpl.replace('{count}', String(skippedDuplicate)));
  }
  if (skippedUnsupported > 0) {
    const unsupTpl = labels.notice_unsupported_count ?? '{count} unsupported file(s) skipped.';
    parts.push(
      added > 0 || skippedDuplicate > 0
        ? unsupTpl.replace('{count}', String(skippedUnsupported))
        : labels.notice_unsupported_files,
    );
  }
  return parts.join(' ');
}

export const DEMO_COMICS: ComicQueueItem[] = [
  {
    id: 'demo-1',
    name: 'Harbor_Tales_01.cbz',
    sourcePath: '~/Comics/Harbor_Tales_01.cbz',
    origBytes: 18_400_000,
    format: 'cbz',
    entries: [
      { path: 'Issue_01/00_cover.png', bytes: 2_600_000, width: 1600, height: 2400, hasAlpha: true },
      { path: 'Issue_01/ch1/01.jpg', bytes: 2_100_000, width: 1400, height: 2100 },
      { path: 'Issue_01/ch1/02.jpg', bytes: 2_050_000, width: 1400, height: 2100 },
      { path: 'Issue_01/ch1/03.jpg', bytes: 2_250_000, width: 1400, height: 2100 },
      { path: 'Issue_01/ch2/01.jpg', bytes: 2_300_000, width: 1400, height: 2100 },
      { path: 'Issue_01/ch2/02.png', bytes: 3_100_000, width: 1600, height: 2400 },
      { path: 'Issue_01/ch2/03.jpg', bytes: 3_940_000, width: 1800, height: 2700 },
      { path: '__MACOSX/._00_cover.png', bytes: 4_096 },
      { path: 'Issue_01/.DS_Store', bytes: 6_148 },
      { path: 'Issue_01/ComicInfo.xml', bytes: 49_756 },
    ],
  },
  {
    id: 'demo-2',
    name: 'Foghorn_Noir_04.cbr',
    sourcePath: '~/Comics/Foghorn_Noir_04.cbr',
    origBytes: 14_200_000,
    format: 'cbr',
    entries: [
      { path: 'pages/p001.jpg', bytes: 2_400_000, width: 1500, height: 2250 },
      { path: 'pages/p002.jpg', bytes: 2_350_000, width: 1500, height: 2250 },
      { path: 'pages/p003.jpg', bytes: 2_450_000, width: 1500, height: 2250 },
      { path: 'pages/p004.jpg', bytes: 2_300_000, width: 1500, height: 2250 },
      { path: 'pages/p005.jpg', bytes: 2_320_000, width: 1500, height: 2250 },
      { path: 'pages/p006.jpg', bytes: 2_360_000, width: 780, height: 1180 },
      { path: 'pages/Thumbs.db', bytes: 12_288 },
      { path: 'desktop.ini', bytes: 7_712 },
    ],
  },
  {
    id: 'demo-3',
    name: 'North_Atlantic_Sketches.cbz',
    sourcePath: '~/Comics/North_Atlantic_Sketches.cbz',
    origBytes: 9_600_000,
    format: 'cbz',
    entries: [
      { path: 'cover.png', bytes: 2_100_000, width: 1200, height: 1800, hasAlpha: true },
      { path: '01.png', bytes: 2_500_000, width: 1200, height: 1800 },
      { path: '02.png', bytes: 2_400_000, width: 1200, height: 1800 },
      { path: '03.png', bytes: 2_590_000, width: 760, height: 1120 },
      { path: 'readme.txt', bytes: 10_000 },
    ],
  },
];
