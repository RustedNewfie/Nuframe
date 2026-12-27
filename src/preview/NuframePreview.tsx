import { Suspense, lazy, useEffect, useRef, useState } from 'react';
import {
  Check,
  Copy,
  Eye,
  FileArchive,
  FolderOpen,
  Info,
  Minimize2,
  Plus,
  Settings,
  SlidersHorizontal,
  Trash2,
  Undo2,
  X,
} from 'lucide-react';
import { AboutModal } from './AboutModal';
import { SettingsModal } from './SettingsModal';
import { LANGUAGES, getTranslations } from './i18n';
import {
  APP_VERSION,
  type ArchiveFormat,
  type ComicQueueItem,
  type ConsoleLine,
  DEFAULT_PREFS,
  DEFAULT_QUALITY,
  DEMO_COMICS,
  type NuframePrefs,
  type OutputFormat,
  classifyIncomingComicFiles,
  formatBatchSummaryLine,
  formatCompactLogLine,
  formatDimensionError,
  formatDropNotice,
  quantizeEInkGrayscale,
  sanitizePrefs,
  simulateArchiveConversion,
  summarizeQueueRow,
  validateDimensions,
} from './nuframeEngine';
import { getEInkTokens } from './themeTokens';

const SourceExplorerView = lazy(() =>
  Promise.all([import('./SourceExplorerView'), import('./rustFiles')]).then(([m, r]) => ({
    default: (props: { isDark: boolean; lang?: string }) => (
      <m.SourceExplorerView {...props} files={r.REPO_FILES} />
    ),
  })),
);

const PREFS_STORAGE_KEY = 'nuframe_prefs_v0_1_0';
const PREV_PREFS_STORAGE_KEYS = [
  'nuframe_prefs_v0_0_6',
  'nuframe_prefs_v0_0_5',
  'nuframe_prefs_v0_0_4',
  'nuframe_prefs_v0_0_1',
];

function loadStoredPrefs(): NuframePrefs {
  try {
    let raw = localStorage.getItem(PREFS_STORAGE_KEY);
    if (!raw) {
      for (const key of PREV_PREFS_STORAGE_KEYS) {
        raw = localStorage.getItem(key);
        if (raw) break;
      }
    }
    if (!raw) return DEFAULT_PREFS;
    return sanitizePrefs(
      JSON.parse(raw),
      LANGUAGES.map((l) => l.code),
    );
  } catch {
    return DEFAULT_PREFS;
  }
}

export function NuframePreview() {
  const [prefs, setPrefs] = useState<NuframePrefs>(() => loadStoredPrefs());
  const [activeTab, setActiveTab] = useState<'optimizer' | 'source'>('optimizer');
  const [queue, setQueue] = useState<ComicQueueItem[]>(DEMO_COMICS);
  const [outputDir, setOutputDir] = useState<string | null>(null);
  const [imageFormat, setImageFormat] = useState<OutputFormat>(() => prefs.defaultImageFormat);
  const [archiveFormat, setArchiveFormat] = useState<ArchiveFormat>(() => prefs.defaultArchiveFormat);
  const [quality, setQuality] = useState(DEFAULT_QUALITY);
  const [lossless, setLossless] = useState(false);
  const [maxWidth, setMaxWidth] = useState(String(prefs.maxWidth));
  const [maxHeight, setMaxHeight] = useState(String(prefs.maxHeight));
  const [removeOsJunk, setRemoveOsJunk] = useState(true);
  const [flattenToRoot, setFlattenToRoot] = useState(true);
  const [grayscale, setGrayscale] = useState(false);
  const [isDragging, setIsDragging] = useState(false);
  const [consoleLines, setConsoleLines] = useState<ConsoleLine[]>([]);
  const [consoleCopied, setConsoleCopied] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [showAbout, setShowAbout] = useState(false);
  const [existingOutputs, setExistingOutputs] = useState<Set<string>>(() => new Set());
  const [notice, setNotice] = useState<string | null>(null);
  const [lastClearedQueue, setLastClearedQueue] = useState<ComicQueueItem[] | null>(null);
  const [consolePulse, setConsolePulse] = useState(false);

  const fileInputRef = useRef<HTMLInputElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const dragDepthRef = useRef(0);
  const copyTimerRef = useRef<number | null>(null);
  const pulseTimerRef = useRef<number | null>(null);
  const removeBtnRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const restoreBtnRef = useRef<HTMLButtonElement | null>(null);
  const undoBtnRef = useRef<HTMLButtonElement | null>(null);
  const seqRef = useRef(0);
  const isDark = prefs.theme === 'dark';
  const t = getEInkTokens(isDark);
  const tr = getTranslations(prefs.language);

  useEffect(() => {
    document.documentElement.classList.toggle('dark', isDark);
  }, [isDark]);

  useEffect(() => {
    document.documentElement.lang = prefs.language;
  }, [prefs.language]);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
      if (pulseTimerRef.current !== null) window.clearTimeout(pulseTimerRef.current);
    };
  }, []);

  // Draw a crisp live 4-level E-Ink quantization comparison strip when grayscale is toggled
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    const w = canvas.width;
    const h = canvas.height;
    const imgData = ctx.createImageData(w, h);
    for (let x = 0; x < w; x++) {
      const ramp = Math.round((x / (w - 1)) * 255);
      const val = grayscale ? quantizeEInkGrayscale(ramp, ramp, ramp) : ramp;
      for (let y = 0; y < h; y++) {
        const idx = (y * w + x) * 4;
        imgData.data[idx] = val;
        imgData.data[idx + 1] = val;
        imgData.data[idx + 2] = val;
        imgData.data[idx + 3] = 255;
      }
    }
    ctx.putImageData(imgData, 0, 0);
  }, [grayscale, activeTab]);

  const validation = validateDimensions(maxWidth, maxHeight);
  const validationError = formatDimensionError(validation, tr);
  const canRun = validation.ok && queue.length > 0;

  const handleSavePrefs = (next: NuframePrefs) => {
    setPrefs(next);
    setMaxWidth(String(next.maxWidth));
    setMaxHeight(String(next.maxHeight));
    try {
      localStorage.setItem(PREFS_STORAGE_KEY, JSON.stringify(next));
    } catch {
      // ignore storage errors
    }
  };

  const addFiles = (files: FileList | File[]) => {
    const { accepted, skippedDuplicate, skippedUnsupported } = classifyIncomingComicFiles(
      queue.map((q) => q.name),
      Array.from(files),
    );
    const added: ComicQueueItem[] = accepted.map((file) => {
      const ext = (file.name.toLowerCase().split('.').pop() ?? 'cbz') as ArchiveFormat;
      const actualBytes = Math.max(0, file.size);
      seqRef.current += 1;
      return {
        id: `${file.name}-${seqRef.current}`,
        name: file.name,
        sourcePath: `~/Downloads/${file.name}`,
        origBytes: actualBytes,
        format: ext,
        isRealFile: true,
        entries: [
          { path: 'chapter/001.png', bytes: Math.round(actualBytes * 0.45), width: 1400, height: 2100 },
          { path: 'chapter/002.jpg', bytes: Math.round(actualBytes * 0.45), width: 1400, height: 2100 },
          { path: '__MACOSX/._001.png', bytes: Math.min(4096, Math.round(actualBytes * 0.1)) },
        ],
      };
    });
    if (added.length > 0) {
      setQueue((prev) => [...prev, ...added]);
      setLastClearedQueue(null);
    }
    const msg = formatDropNotice(
      { added: added.length, skippedDuplicate, skippedUnsupported },
      tr,
    );
    if (msg) setNotice(msg);
  };

  const runBatch = (dryRun: boolean) => {
    if (!validation.ok || validation.width === undefined || validation.height === undefined) return;
    const opts = {
      format: imageFormat,
      archiveFormat,
      quality,
      lossless,
      maxWidth: validation.width,
      maxHeight: validation.height,
      removeOsJunk,
      flattenToRoot,
      grayscale,
    };

    const nextLines: ConsoleLine[] = [];
    const outputs = new Set(existingOutputs);
    let okCount = 0;
    let totalOrig = 0;
    let totalNew = 0;

    const containerLabel =
      archiveFormat === 'cbz'
        ? 'ZIP — Stored pages, DEFLATE-9 text/XML'
        : archiveFormat === 'cb7'
          ? '7z / LZMA2'
          : archiveFormat === 'cbt'
            ? 'tar'
            : 'CBR — system rar CLI or ZIP fallback';
    const stamp = new Date().toLocaleTimeString([], {
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
      hour12: false,
    });
    const displayOutputDir = outputDir ?? tr.label_output_next_to_source;
    seqRef.current += 1;
    const batchSeq = seqRef.current;
    nextLines.push({
      id: `hdr-${batchSeq}`,
      kind: 'info',
      text: dryRun
        ? tr.log_header_preview
            .replace('{stamp}', stamp)
            .replace('{dir}', displayOutputDir)
        : tr.log_header_convert
            .replace('{stamp}', stamp)
            .replace('{dir}', displayOutputDir)
            .replace('{container}', containerLabel),
    });

    for (const item of queue) {
      const res = simulateArchiveConversion(item, opts, outputs);
      if (!dryRun) {
        outputs.add(res.outputName.toLowerCase());
      }
      okCount += 1;
      totalOrig += item.origBytes;
      totalNew += res.newBytes;
      const line = formatCompactLogLine(
        dryRun ? item.name : res.outputName,
        item.origBytes,
        res.newBytes,
        res.stats,
        imageFormat,
        tr,
      );
      nextLines.push(line);
      if (res.stats.details.length > 0) {
        nextLines.push({
          id: `det-${batchSeq}-${item.id}`,
          kind: 'info',
          text: `  ${res.stats.details.map(([k, v]) => `${k}: ${v}`).join(', ')}`,
        });
      }
    }

    nextLines.push(formatBatchSummaryLine(okCount, queue.length, totalOrig, totalNew, tr));
    setConsoleLines(nextLines);
    if (!dryRun) {
      setExistingOutputs(outputs);
    }
    if (pulseTimerRef.current !== null) window.clearTimeout(pulseTimerRef.current);
    setConsolePulse(true);
    pulseTimerRef.current = window.setTimeout(() => {
      setConsolePulse(false);
      pulseTimerRef.current = null;
    }, 120);
    setNotice(
      dryRun
        ? tr.notice_preview_done
        : tr.notice_convert_done
            .replace('{count}', String(okCount))
            .replace('{dir}', displayOutputDir),
    );
  };

  const consoleText = consoleLines.map((l) => l.text).join('\n');

  const handleCopyConsole = async () => {
    if (!consoleText) return;
    try {
      await navigator.clipboard.writeText(consoleText);
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
      setConsoleCopied(true);
      copyTimerRef.current = window.setTimeout(() => {
        setConsoleCopied(false);
        copyTimerRef.current = null;
      }, 1500);
    } catch {
      setConsoleCopied(false);
      setNotice(tr.notice_copy_failed);
    }
  };

  return (
    <div
      className={`min-h-screen font-eink ${
        isDark ? 'bg-black text-white' : 'bg-white text-black'
      }`}
    >
      {/* Top Bar Contract: Brand wordmark — nav links — primary action/controls */}
      <header
        className={`border-b px-4 sm:px-8 py-3.5 ${t.panelBorder}`}
      >
        <div className="max-w-[1200px] mx-auto flex flex-wrap items-center justify-between gap-x-6 gap-y-2.5">
          <div className="flex items-center gap-3 shrink-0">
            <img
              src="/icon.png"
              alt={tr.app_title}
              referrerPolicy="no-referrer"
              className={`w-8 h-8 border object-contain bg-white shrink-0 ${t.panelBorder}`}
            />
            <span className="text-lg font-bold tracking-tight whitespace-nowrap shrink-0">
              {tr.app_title}
            </span>
          </div>

          <nav className="flex flex-wrap items-center gap-x-5 gap-y-2 text-xs font-bold">
            <div
              className="flex items-center gap-5"
              role="tablist"
              aria-label={tr.aria_workspace_views}
              onKeyDown={(e) => {
                if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
                  e.preventDefault();
                  const nextTab = activeTab === 'optimizer' ? 'source' : 'optimizer';
                  setActiveTab(nextTab);
                  const nextId = nextTab === 'optimizer' ? 'tab-optimizer' : 'tab-source';
                  document.getElementById(nextId)?.focus();
                }
              }}
            >
              <button
                id="tab-optimizer"
                type="button"
                role="tab"
                aria-selected={activeTab === 'optimizer'}
                aria-controls="panel-optimizer"
                tabIndex={activeTab === 'optimizer' ? 0 : -1}
                onClick={() => setActiveTab('optimizer')}
                className={`py-1 whitespace-nowrap shrink-0 cursor-pointer border-b-2 transition-colors eink-focus ${
                  activeTab === 'optimizer'
                    ? isDark
                      ? 'border-white text-white'
                      : 'border-black text-black'
                    : `border-transparent ${t.mutedClass} hover:opacity-100`
                }`}
              >
                {tr.tab_optimizer}
              </button>
              <button
                id="tab-source"
                type="button"
                role="tab"
                aria-selected={activeTab === 'source'}
                aria-controls="panel-source"
                tabIndex={activeTab === 'source' ? 0 : -1}
                onClick={() => setActiveTab('source')}
                className={`py-1 whitespace-nowrap shrink-0 cursor-pointer border-b-2 transition-colors eink-focus ${
                  activeTab === 'source'
                    ? isDark
                      ? 'border-white text-white'
                      : 'border-black text-black'
                    : `border-transparent ${t.mutedClass} hover:opacity-100`
                }`}
              >
                {tr.tab_source}
              </button>
            </div>
            <button
              type="button"
              onClick={() => setShowSettings(true)}
              className={`py-1 whitespace-nowrap shrink-0 cursor-pointer border-b-2 border-transparent hover:underline inline-flex items-center gap-1.5 eink-focus ${t.mutedClass}`}
            >
              <Settings className="w-3.5 h-3.5" />
              <span>{tr.btn_settings}</span>
            </button>
            <button
              type="button"
              onClick={() => setShowAbout(true)}
              className={`py-1 whitespace-nowrap shrink-0 cursor-pointer border-b-2 border-transparent hover:underline inline-flex items-center gap-1.5 eink-focus ${t.mutedClass}`}
            >
              <Info className="w-3.5 h-3.5" />
              <span>{tr.btn_about}</span>
            </button>
          </nav>
        </div>
      </header>

      <main className="max-w-[1200px] mx-auto px-4 sm:px-8 py-6 space-y-6">
        {/* Quiet intro line */}
        <div className="flex flex-wrap items-baseline justify-between gap-3">
          <div>
            <h1 className="text-xl sm:text-2xl font-bold tracking-tight">
              {tr.hero_title}
            </h1>
            <p className={`text-xs mt-1 ${t.mutedClass}`}>
              {tr.label_web_preview} · v{APP_VERSION} · MIT License ·{' '}
              {prefs.theme === 'dark' ? tr.theme_dark_label : tr.theme_light_label}
            </p>
          </div>
          <div
            role="status"
            aria-live="polite"
            className={`inline-flex items-center gap-2 text-xs font-mono ${
              notice ? '' : 'sr-only'
            } ${isDark ? 'text-neutral-200' : 'text-neutral-700'}`}
          >
            <span>{notice ?? ''}</span>
            {notice && (
              <button
                type="button"
                aria-label={tr.btn_close}
                onClick={() => setNotice(null)}
                className={`p-0.5 border rounded-none cursor-pointer ${t.secondaryBtn}`}
              >
                <X className="w-3 h-3" />
              </button>
            )}
          </div>
        </div>

        {activeTab === 'source' ? (
          <div id="panel-source" role="tabpanel" aria-labelledby="tab-source">
            <Suspense
              fallback={
                <div className={`border rounded-none p-6 text-xs font-mono ${t.panelBorder} ${t.mutedClass}`}>
                  {tr.tab_source}…
                </div>
              }
            >
              <SourceExplorerView isDark={isDark} lang={prefs.language} />
            </Suspense>
          </div>
        ) : (
          <div
            id="panel-optimizer"
            role="tabpanel"
            aria-labelledby="tab-optimizer"
            className="grid grid-cols-1 lg:grid-cols-[1fr_380px] gap-6 items-start"
          >
            {/* LEFT: Queue & Copyable Console */}
            <div className="space-y-6 min-w-0">
              {/* Batch Queue Panel */}
              <section
                aria-label={tr.heading_queue}
                className={`border rounded-none p-4 space-y-4 ${t.panelBorder}`}
                onDragEnter={(e) => {
                  if (!Array.from(e.dataTransfer.types).includes('Files')) return;
                  e.preventDefault();
                  dragDepthRef.current += 1;
                  setIsDragging(true);
                }}
                onDragOver={(e) => {
                  if (!Array.from(e.dataTransfer.types).includes('Files')) return;
                  e.preventDefault();
                }}
                onDragLeave={() => {
                  if (dragDepthRef.current === 0) return;
                  dragDepthRef.current = Math.max(0, dragDepthRef.current - 1);
                  if (dragDepthRef.current === 0) {
                    setIsDragging(false);
                  }
                }}
                onDrop={(e) => {
                  if (!Array.from(e.dataTransfer.types).includes('Files')) return;
                  e.preventDefault();
                  dragDepthRef.current = 0;
                  setIsDragging(false);
                  if (e.dataTransfer.files.length > 0) {
                    addFiles(e.dataTransfer.files);
                  }
                }}
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-2">
                    <FileArchive className="w-4 h-4" />
                    <h2 className="text-sm font-bold">{tr.heading_queue}</h2>
                    <span className={`text-xs font-mono tabular-nums ${t.mutedClass}`}>
                      ({queue.length})
                    </span>
                  </div>

                  <div className="flex flex-wrap items-center gap-2">
                    <input
                      ref={fileInputRef}
                      type="file"
                      accept=".cbz,.cbr,.cb7,.cbt"
                      multiple
                      className="hidden"
                      onChange={(e) => {
                        if (e.target.files) addFiles(e.target.files);
                        e.target.value = '';
                      }}
                    />
                    <button
                      type="button"
                      title={tr.tooltip_add_comics}
                      onClick={() => fileInputRef.current?.click()}
                      className={`px-3 py-1.5 text-xs font-bold border rounded-none inline-flex items-center gap-1.5 cursor-pointer transition-colors whitespace-nowrap ${t.primaryBtn}`}
                    >
                      <Plus className="w-3.5 h-3.5" />
                      <span>{tr.btn_add_comics}</span>
                    </button>
                    <button
                      type="button"
                      title={`${tr.tooltip_output_folder} (${tr.label_simulated})`}
                      onClick={() => {
                        const next =
                          outputDir === '~/Comics/Optimized'
                            ? '~/E-Reader/Comics'
                            : '~/Comics/Optimized';
                        setOutputDir(next);
                        setNotice(tr.notice_output_switched.replace('{dir}', next));
                      }}
                      className={`px-3 py-1.5 text-xs border rounded-none inline-flex items-center gap-1.5 cursor-pointer whitespace-nowrap ${t.secondaryBtn}`}
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                      <span>{tr.btn_output_folder}</span>
                    </button>
                    <button
                      type="button"
                      title={tr.tooltip_clear}
                      disabled={queue.length === 0}
                      onClick={() => {
                        setLastClearedQueue(queue);
                        setQueue([]);
                        setNotice(tr.notice_queue_cleared);
                        window.requestAnimationFrame(() => {
                          (undoBtnRef.current ?? restoreBtnRef.current)?.focus();
                        });
                      }}
                      className={`px-3 py-1.5 text-xs border rounded-none inline-flex items-center gap-1.5 cursor-pointer whitespace-nowrap disabled:cursor-not-allowed ${t.secondaryBtn}`}
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                      <span>{tr.btn_clear}</span>
                    </button>
                    {lastClearedQueue && lastClearedQueue.length > 0 && (
                      <button
                        ref={undoBtnRef}
                        type="button"
                        aria-label={tr.btn_undo_restore.replace(
                          '{count}',
                          String(lastClearedQueue.length),
                        )}
                        title={tr.btn_undo_restore.replace(
                          '{count}',
                          String(lastClearedQueue.length),
                        )}
                        onClick={() => {
                          setQueue(lastClearedQueue);
                          setLastClearedQueue(null);
                          setNotice(null);
                        }}
                        className={`px-3 py-1.5 text-xs border rounded-none inline-flex items-center gap-1.5 cursor-pointer whitespace-nowrap ${t.secondaryBtn}`}
                      >
                        <Undo2 className="w-3.5 h-3.5" />
                        <span>({lastClearedQueue.length})</span>
                      </button>
                    )}
                  </div>
                </div>

                {/* Output folder path line + reset to next-to-source */}
                <div className={`text-xs flex flex-wrap items-center justify-between gap-2 pb-2 border-b ${t.dividerClass}`}>
                  <div className="flex flex-wrap items-center gap-2 min-w-0">
                    <span className={`font-bold ${t.mutedClass}`}>{tr.label_output}:</span>
                    <span className="font-mono break-all">
                      {outputDir ?? tr.label_output_next_to_source}
                    </span>
                  </div>
                  <button
                    type="button"
                    disabled={outputDir === null}
                    onClick={() => {
                      setOutputDir(null);
                      setNotice(tr.notice_output_reset);
                    }}
                    className={`px-2 py-1 text-[11px] border rounded-none cursor-pointer whitespace-nowrap disabled:cursor-not-allowed ${t.secondaryBtn}`}
                  >
                    {tr.btn_reset_output_folder}
                  </button>
                </div>

                {/* Scrollable Drop Queue */}
                <div
                  className={`border border-dashed p-3 max-h-[220px] overflow-y-auto overflow-x-auto ${
                    isDragging
                      ? isDark
                        ? 'border-white bg-neutral-900'
                        : 'border-black bg-neutral-100'
                      : t.dropZoneBorder
                  }`}
                >
                  {queue.length === 0 ? (
                    <div className={`py-8 text-center text-xs ${t.mutedClass}`}>
                      <p>{tr.drop_prompt}</p>
                      <button
                        ref={restoreBtnRef}
                        type="button"
                        onClick={() => {
                          setQueue(DEMO_COMICS);
                          setLastClearedQueue(null);
                        }}
                        className={`mt-3 px-3 py-1.5 text-xs border rounded-none cursor-pointer ${t.secondaryBtn}`}
                      >
                        {tr.btn_restore_samples}
                      </button>
                    </div>
                  ) : (
                    <table className="w-full text-xs border-collapse">
                      <thead>
                        <tr className={`border-b text-left ${t.dividerClass}`}>
                          <th className="py-1.5 pr-3 font-bold">{tr.col_archive}</th>
                          <th className="py-1.5 px-2 font-bold text-right">{tr.col_pages}</th>
                          <th className="py-1.5 px-2 font-bold text-right">{tr.col_size}</th>
                          <th className="py-1.5 pl-2 font-bold text-right">{tr.col_action}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {queue.map((item, idx) => {
                          const { pageCount, junkCount, hasNested } = summarizeQueueRow(item);
                          return (
                            <tr
                              key={item.id}
                              className={`border-b last:border-b-0 ${t.dividerClass} ${t.hoverRow}`}
                            >
                              <td className="py-2 pr-3 font-mono">
                                <div className="flex items-center gap-2">
                                  <span
                                    title={item.name}
                                    className="font-bold truncate max-w-[240px]"
                                  >
                                    {item.name}
                                  </span>
                                  {item.isRealFile && (
                                    <span
                                      className={`px-1.5 py-0.5 text-[10px] font-sans border rounded-none shrink-0 ${t.dividerClass} ${t.mutedClass}`}
                                    >
                                      {tr.label_simulated}
                                    </span>
                                  )}
                                </div>
                                <div className={`text-[11px] ${t.mutedClass}`}>
                                  {item.isRealFile
                                    ? tr.label_demo_estimate
                                    : `${
                                        junkCount > 0
                                          ? tr.queue_meta_junk.replace('{count}', String(junkCount))
                                          : tr.queue_meta_clean
                                      } · ${hasNested ? tr.queue_meta_nested : tr.queue_meta_root}`}
                                </div>
                              </td>
                              <td className="py-2 px-2 text-right font-mono tabular-nums whitespace-nowrap">
                                {pageCount}
                              </td>
                              <td className="py-2 px-2 text-right font-mono tabular-nums whitespace-nowrap">
                                {(item.origBytes / 1e6).toFixed(2)} MB
                              </td>
                              <td className="py-2 pl-2 text-right whitespace-nowrap">
                                <button
                                  ref={(el) => {
                                    removeBtnRefs.current[idx] = el;
                                  }}
                                  type="button"
                                  aria-label={`${tr.btn_remove} ${item.name}`}
                                  onClick={() =>
                                    setQueue((prev) => {
                                      setLastClearedQueue(prev);
                                      const next = prev.filter((q) => q.id !== item.id);
                                      removeBtnRefs.current.length = next.length;
                                      window.requestAnimationFrame(() => {
                                        if (next.length === 0) {
                                          (undoBtnRef.current ?? restoreBtnRef.current)?.focus();
                                        } else {
                                          const targetIdx = Math.min(idx, next.length - 1);
                                          removeBtnRefs.current[targetIdx]?.focus();
                                        }
                                      });
                                      return next;
                                    })
                                  }
                                  className={`px-2.5 py-1.5 min-h-[28px] text-[11px] border rounded-none cursor-pointer ${t.secondaryBtn}`}
                                >
                                  {tr.btn_remove}
                                </button>
                              </td>
                            </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  )}
                </div>

                {/* Primary Actions */}
                <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
                  <span className={`text-xs ${t.mutedClass}`}>
                    {tr.label_output_summary}
                  </span>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      disabled={!canRun}
                      title={tr.tooltip_preview}
                      onClick={() => runBatch(true)}
                      className={`px-4 py-2 text-xs font-bold border rounded-none inline-flex items-center gap-1.5 cursor-pointer transition-colors whitespace-nowrap disabled:cursor-not-allowed ${t.secondaryBtn}`}
                    >
                      <Eye className="w-3.5 h-3.5" />
                      <span>{tr.btn_preview}</span>
                    </button>
                    <button
                      type="button"
                      disabled={!canRun}
                      title={tr.tooltip_convert}
                      onClick={() => runBatch(false)}
                      className={`px-4 py-2 text-xs font-bold border rounded-none inline-flex items-center gap-1.5 cursor-pointer transition-colors whitespace-nowrap disabled:cursor-not-allowed ${t.primaryBtn}`}
                    >
                      <Minimize2 className="w-3.5 h-3.5" />
                      <span>{tr.btn_convert}</span>
                    </button>
                  </div>
                </div>
              </section>

              {/* Compact Selectable Copyable Console */}
              <section
                aria-label={tr.heading_console}
                className={`border rounded-none p-4 space-y-3 transition-shadow duration-100 ${t.panelBorder} ${
                  consolePulse ? 'ring-1 ring-current' : ''
                }`}
              >
                <div className="flex items-center justify-between gap-3">
                  <h2 className="text-sm font-bold" title={tr.tooltip_console}>
                    {tr.heading_console}
                  </h2>
                  <button
                    type="button"
                    disabled={consoleLines.length === 0}
                    onClick={handleCopyConsole}
                    className={`px-2.5 py-1.5 text-xs border rounded-none inline-flex items-center gap-1.5 cursor-pointer disabled:cursor-not-allowed whitespace-nowrap ${t.secondaryBtn}`}
                  >
                    {consoleCopied ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                    <span>{consoleCopied ? tr.btn_copied : tr.btn_copy_log}</span>
                  </button>
                </div>

                <pre
                  tabIndex={0}
                  role="log"
                  aria-label={tr.aria_console_log}
                  title={tr.tooltip_console}
                  className={`w-full min-h-[156px] max-h-[260px] overflow-auto p-3 text-xs font-mono tabular-nums leading-relaxed border rounded-none whitespace-pre-wrap break-words select-text ${t.inputClass}`}
                >
                  {consoleLines.length === 0 ? (
                    <span className={t.mutedClass}>{tr.console_placeholder}</span>
                  ) : (
                    consoleLines.map((line) => {
                      const cls =
                        line.kind === 'error'
                          ? isDark
                            ? 'text-red-400'
                            : 'text-red-600'
                          : line.kind === 'warning'
                            ? isDark
                              ? 'text-amber-400'
                              : 'text-amber-800'
                            : line.kind === 'success'
                              ? isDark
                                ? 'text-green-400'
                                : 'text-green-700'
                              : '';
                      const spanIdx = line.boldSpan ? line.text.indexOf(line.boldSpan) : -1;
                      return (
                        <div key={line.id} className={cls}>
                          {spanIdx >= 0 && line.boldSpan ? (
                            <>
                              {line.text.slice(0, spanIdx)}
                              <strong className="font-bold">{line.boldSpan}</strong>
                              {line.text.slice(spanIdx + line.boldSpan.length)}
                            </>
                          ) : (
                            line.text
                          )}
                        </div>
                      );
                    })
                  )}
                </pre>
              </section>
            </div>

            {/* RIGHT: Options Panel */}
            <aside
              aria-label={tr.heading_options}
              className={`border rounded-none p-4 space-y-5 ${t.panelBorder}`}
            >
              <h2 className="text-sm font-bold flex items-center gap-2">
                <SlidersHorizontal className="w-4 h-4" />
                <span>{tr.heading_options}</span>
              </h2>

              {/* Output Image Format DIRECTLY ABOVE Quality Slider */}
              <div className="space-y-3">
                <div className="space-y-1.5">
                  <span className="text-xs font-bold block" title={tr.tooltip_image_format}>
                    {tr.label_image_format}
                  </span>
                  <div className="grid grid-cols-3 gap-1.5" role="group" aria-label={tr.label_image_format}>
                    {(['jpeg', 'webp', 'png'] as const).map((fmt) => {
                      const active = imageFormat === fmt;
                      const label = fmt === 'jpeg' ? 'JPEG' : fmt === 'webp' ? 'WebP' : 'PNG';
                      return (
                        <button
                          key={fmt}
                          type="button"
                          aria-pressed={active}
                          title={tr.tooltip_image_format}
                          onClick={() => {
                            setImageFormat(fmt);
                            setNotice(null);
                          }}
                          className={`py-1.5 px-2 text-xs font-bold border rounded-none cursor-pointer whitespace-nowrap ${
                            active ? t.primaryBtn : t.secondaryBtn
                          }`}
                        >
                          {label}
                        </button>
                      );
                    })}
                  </div>
                </div>

                {/* Quality Slider directly beneath Output Format */}
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between text-xs">
                    <label htmlFor="nuframe-quality-slider" title={tr.tooltip_quality}>
                      {tr.label_quality}
                    </label>
                    <span className="font-mono tabular-nums font-bold">
                      {imageFormat === 'png'
                        ? tr.label_lossless
                        : imageFormat === 'webp' && lossless
                          ? tr.label_lossless_webp
                          : quality}
                    </span>
                  </div>
                  <input
                    id="nuframe-quality-slider"
                    type="range"
                    min={10}
                    max={100}
                    step={1}
                    disabled={imageFormat === 'png' || (imageFormat === 'webp' && lossless)}
                    aria-valuetext={
                      imageFormat === 'png'
                        ? tr.label_lossless
                        : imageFormat === 'webp' && lossless
                          ? tr.label_lossless_webp
                          : undefined
                    }
                    value={quality}
                    onChange={(e) => {
                      setQuality(Number(e.target.value));
                      setNotice(null);
                    }}
                    className={`w-full eink-slider disabled:opacity-40 cursor-pointer disabled:cursor-not-allowed ${isDark ? 'bg-[#484848]' : 'bg-[#D8D8D8]'}`}
                  />
                  {imageFormat === 'webp' && (
                    <label className="flex items-center gap-2 text-xs cursor-pointer pt-0.5">
                      <input
                        type="checkbox"
                        checked={lossless}
                        onChange={(e) => {
                          setLossless(e.target.checked);
                          setNotice(null);
                        }}
                        className="accent-current w-4 h-4 rounded-none eink-focus"
                      />
                      <span>{tr.chk_lossless}</span>
                    </label>
                  )}
                  <p className={`text-[11px] ${t.mutedClass}`}>
                    {imageFormat === 'jpeg'
                      ? tr.caption_jpeg
                      : imageFormat === 'webp'
                        ? lossless
                          ? tr.caption_webp_lossless
                          : tr.caption_webp_lossy.replace('{quality}', String(quality))
                        : tr.caption_png}
                  </p>
                </div>
              </div>

              {/* Output Archive Format (.cbz / .cbr / .cb7 / .cbt) */}
              <div className={`pt-4 border-t space-y-2 ${t.dividerClass}`}>
                <span className="text-xs font-bold block" title={tr.tooltip_archive_format}>
                  {tr.label_archive_format}
                </span>
                <div className="grid grid-cols-2 gap-1.5" role="group" aria-label={tr.label_archive_format}>
                  {(['cbz', 'cbr', 'cb7', 'cbt'] as const).map((af) => {
                    const active = archiveFormat === af;
                    return (
                      <button
                        key={af}
                        type="button"
                        aria-pressed={active}
                        title={tr.tooltip_archive_format}
                        onClick={() => {
                          setArchiveFormat(af);
                          setNotice(null);
                        }}
                        className={`py-1.5 px-2 text-xs font-bold border rounded-none cursor-pointer whitespace-nowrap ${
                          active ? t.primaryBtn : t.secondaryBtn
                        }`}
                      >
                        {af === 'cbz' ? '.cbz (ZIP)' : af === 'cb7' ? '.cb7 (7z)' : af === 'cbt' ? '.cbt (tar)' : '.cbr'}
                      </button>
                    );
                  })}
                </div>
                {archiveFormat === 'cbr' && (
                  <p className={`text-[11px] ${t.mutedClass}`}>
                    {tr.label_cbr_note}
                  </p>
                )}
              </div>

              {/* Proportional Resizing */}
              <div className={`pt-4 border-t space-y-2 ${t.dividerClass}`}>
                <span className="text-xs font-bold block" title={tr.tooltip_dimensions}>
                  {tr.label_max_dimensions}
                </span>
                <div className="flex items-center gap-2">
                  <label htmlFor="opt-max-width" className="sr-only">
                    {tr.aria_max_width}
                  </label>
                  <input
                    id="opt-max-width"
                    type="text"
                    inputMode="numeric"
                    aria-invalid={Boolean(validation.widthInvalid)}
                    aria-describedby={!validation.ok ? 'opt-dims-error' : undefined}
                    value={maxWidth}
                    onChange={(e) => {
                      setMaxWidth(e.target.value);
                      setNotice(null);
                    }}
                    title={tr.tooltip_dimensions}
                    className={`w-20 px-2.5 py-1.5 text-xs font-mono tabular-nums border rounded-none ${
                      validation.widthInvalid ? 'border-red-600 dark:border-red-400 ' : ''
                    }${t.inputClass}`}
                  />
                  <span className="text-xs" aria-hidden="true">
                    ×
                  </span>
                  <label htmlFor="opt-max-height" className="sr-only">
                    {tr.aria_max_height}
                  </label>
                  <input
                    id="opt-max-height"
                    type="text"
                    inputMode="numeric"
                    aria-invalid={Boolean(validation.heightInvalid)}
                    aria-describedby={!validation.ok ? 'opt-dims-error' : undefined}
                    value={maxHeight}
                    onChange={(e) => {
                      setMaxHeight(e.target.value);
                      setNotice(null);
                    }}
                    title={tr.tooltip_dimensions}
                    className={`w-20 px-2.5 py-1.5 text-xs font-mono tabular-nums border rounded-none ${
                      validation.heightInvalid ? 'border-red-600 dark:border-red-400 ' : ''
                    }${t.inputClass}`}
                  />
                  <span className={`text-xs font-mono ${t.mutedClass}`}>px</span>
                </div>
                {!validation.ok && validationError ? (
                  <p
                    id="opt-dims-error"
                    role="alert"
                    className={`text-xs font-bold ${isDark ? 'text-red-400' : 'text-red-600'}`}
                  >
                    {validationError}
                  </p>
                ) : (
                  <p className={`text-[11px] ${t.mutedClass}`}>
                    {tr.label_dims_bounds}
                  </p>
                )}
              </div>

              {/* Cleanup & Optional E-Ink Grayscale */}
              <div className={`pt-4 border-t space-y-2.5 ${t.dividerClass}`}>
                <label className="flex items-start gap-2.5 text-xs cursor-pointer" title={tr.tooltip_os_junk}>
                  <input
                    type="checkbox"
                    checked={removeOsJunk}
                    onChange={(e) => {
                      setRemoveOsJunk(e.target.checked);
                      setNotice(null);
                    }}
                    className="mt-0.5 accent-current w-4 h-4 shrink-0 eink-focus"
                  />
                  <span>{tr.chk_remove_os_junk}</span>
                </label>

                <label className="flex items-start gap-2.5 text-xs cursor-pointer" title={tr.tooltip_flatten}>
                  <input
                    type="checkbox"
                    checked={flattenToRoot}
                    onChange={(e) => {
                      setFlattenToRoot(e.target.checked);
                      setNotice(null);
                    }}
                    className="mt-0.5 accent-current w-4 h-4 shrink-0 eink-focus"
                  />
                  <span>{tr.chk_flatten_root}</span>
                </label>

                <div className="space-y-0.5" title={tr.tooltip_grayscale}>
                  <label className="flex items-start gap-2.5 text-xs cursor-pointer">
                    <input
                      type="checkbox"
                      checked={grayscale}
                      aria-describedby="opt-grayscale-hint"
                      onChange={(e) => {
                        setGrayscale(e.target.checked);
                        setNotice(null);
                      }}
                      className="mt-0.5 accent-current w-4 h-4 shrink-0 eink-focus"
                    />
                    <span>{tr.chk_grayscale}</span>
                  </label>
                  <p id="opt-grayscale-hint" className={`pl-6 text-[11px] ${t.mutedClass}`}>
                    {tr.label_grayscale_hint}
                  </p>
                </div>

                {/* Live 4-level luminance ramp canvas */}
                <div className="pt-1 space-y-1">
                  <div className={`flex items-center justify-between text-[11px] ${t.mutedClass}`}>
                    <span>{tr.heading_preview_sample}</span>
                    <span className="font-mono">{grayscale ? tr.label_4_levels : tr.label_256_levels}</span>
                  </div>
                  <canvas
                    ref={canvasRef}
                    width={320}
                    height={22}
                    role="img"
                    aria-label={`${tr.heading_preview_sample}: ${
                      grayscale ? tr.label_4_levels : tr.label_256_levels
                    }`}
                    data-testid="eink-ramp-canvas"
                    className={`w-full h-[22px] border ${t.panelBorder}`}
                  />
                </div>
              </div>
            </aside>
          </div>
        )}
      </main>

      <SettingsModal
        open={showSettings}
        prefs={prefs}
        onSave={handleSavePrefs}
        onClose={() => setShowSettings(false)}
      />
      <AboutModal
        open={showAbout}
        onClose={() => setShowAbout(false)}
        isDark={isDark}
        lang={prefs.language}
      />
    </div>
  );
}
