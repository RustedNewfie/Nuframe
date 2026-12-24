import { useEffect, useRef, useState } from 'react';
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
} from 'lucide-react';
import { AboutModal } from './AboutModal';
import { SettingsModal } from './SettingsModal';
import { SourceExplorerView } from './SourceExplorerView';
import { getTranslations } from './i18n';
import {
  type ArchiveFormat,
  type ComicQueueItem,
  type ConsoleLine,
  DEFAULT_PREFS,
  DEFAULT_QUALITY,
  DEMO_COMICS,
  type NuframePrefs,
  type OutputFormat,
  formatBatchSummaryLine,
  formatCompactLogLine,
  isSupportedComic,
  quantizeEInkGrayscale,
  simulateArchiveConversion,
  validateDimensions,
} from './nuframeEngine';
import { getEInkTokens } from './themeTokens';

const PREFS_STORAGE_KEY = 'nuframe_prefs_v0_0_4';
const LEGACY_PREFS_STORAGE_KEY = 'nuframe_prefs_v0_0_1';

function loadStoredPrefs(): NuframePrefs {
  try {
    const raw =
      localStorage.getItem(PREFS_STORAGE_KEY) ?? localStorage.getItem(LEGACY_PREFS_STORAGE_KEY);
    if (!raw) return DEFAULT_PREFS;
    const parsed = JSON.parse(raw) as Partial<NuframePrefs>;
    return {
      ...DEFAULT_PREFS,
      ...parsed,
    };
  } catch {
    return DEFAULT_PREFS;
  }
}

export function NuframePreview() {
  const [prefs, setPrefs] = useState<NuframePrefs>(() => loadStoredPrefs());
  const [activeTab, setActiveTab] = useState<'optimizer' | 'source'>('optimizer');
  const [queue, setQueue] = useState<ComicQueueItem[]>(DEMO_COMICS);
  const [outputDir, setOutputDir] = useState('~/Comics/Optimized');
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

  const fileInputRef = useRef<HTMLInputElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const isDark = prefs.theme === 'dark';
  const t = getEInkTokens(isDark);
  const tr = getTranslations(prefs.language);

  useEffect(() => {
    document.documentElement.classList.toggle('dark', isDark);
  }, [isDark]);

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
    const added: ComicQueueItem[] = [];
    for (const file of Array.from(files)) {
      if (!isSupportedComic(file.name)) continue;
      if (queue.some((q) => q.name.toLowerCase() === file.name.toLowerCase())) continue;
      const ext = (file.name.toLowerCase().split('.').pop() ?? 'cbz') as ArchiveFormat;
      added.push({
        id: `${file.name}-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        name: file.name,
        sourcePath: `~/Downloads/${file.name}`,
        origBytes: Math.max(file.size, 240_000),
        format: ext,
        isRealFile: true,
        entries: [
          { path: 'chapter/001.png', bytes: Math.round(Math.max(file.size, 240_000) * 0.45), width: 1400, height: 2100 },
          { path: 'chapter/002.jpg', bytes: Math.round(Math.max(file.size, 240_000) * 0.45), width: 1400, height: 2100 },
          { path: '__MACOSX/._001.png', bytes: 4096 },
        ],
      });
    }
    if (added.length > 0) {
      setQueue((prev) => [...prev, ...added]);
      setNotice(`Added ${added.length} comic archive${added.length > 1 ? 's' : ''} to queue.`);
    } else {
      setNotice('Only .cbz, .cbr, .cb7 and .cbt comic book archives are accepted.');
    }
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
    nextLines.push({
      id: `hdr-${Date.now()}`,
      kind: 'info',
      text: dryRun
        ? `Dry-run preview (temporary storage — no files written to ${outputDir})`
        : `Saving non-destructive archives to ${outputDir} (${containerLabel})`,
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
      );
      nextLines.push(line);
      if (res.stats.details.length > 0) {
        nextLines.push({
          id: `det-${item.id}-${Date.now()}`,
          kind: 'info',
          text: `  ${res.stats.details.map(([k, v]) => `${k}: ${v}`).join(', ')}`,
        });
      }
    }

    nextLines.push(formatBatchSummaryLine(okCount, queue.length, totalOrig, totalNew));
    setConsoleLines(nextLines);
    if (!dryRun) {
      setExistingOutputs(outputs);
    }
    setNotice(
      dryRun
        ? 'Dry-run preview complete in temporary storage.'
        : `Saved ${okCount} non-destructive archive(s) to ${outputDir}.`,
    );
  };

  const consoleText = consoleLines.map((l) => l.text).join('\n');

  const handleCopyConsole = async () => {
    if (!consoleText) return;
    try {
      await navigator.clipboard.writeText(consoleText);
      setConsoleCopied(true);
      setTimeout(() => setConsoleCopied(false), 1500);
    } catch {
      // ignore restricted clipboard
    }
  };

  return (
    <div
      className={`min-h-screen font-eink transition-colors duration-150 ${
        isDark ? 'bg-black text-white' : 'bg-white text-black'
      }`}
    >
      {/* Top Bar Contract: Brand wordmark — nav links — primary action/controls */}
      <header
        className={`border-b px-4 sm:px-8 py-3.5 ${t.panelBorder}`}
      >
        <div className="max-w-[1200px] mx-auto flex items-center justify-between gap-6">
          <div className="flex items-center gap-3 shrink-0">
            <img
              src="/icon.png"
              alt="Nuframe icon"
              referrerPolicy="no-referrer"
              className={`w-8 h-8 border object-contain bg-white shrink-0 ${t.panelBorder}`}
            />
            <span className="text-lg font-bold tracking-tight whitespace-nowrap shrink-0">
              {tr.app_title}
            </span>
          </div>

          <nav className="flex items-center gap-5 text-xs font-bold">
            <button
              type="button"
              onClick={() => setActiveTab('optimizer')}
              className={`py-1 whitespace-nowrap shrink-0 cursor-pointer border-b-2 transition-colors ${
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
              type="button"
              onClick={() => setActiveTab('source')}
              className={`py-1 whitespace-nowrap shrink-0 cursor-pointer border-b-2 transition-colors ${
                activeTab === 'source'
                  ? isDark
                    ? 'border-white text-white'
                    : 'border-black text-black'
                  : `border-transparent ${t.mutedClass} hover:opacity-100`
              }`}
            >
              {tr.tab_source}
            </button>
            <button
              type="button"
              onClick={() => setShowSettings(true)}
              className={`py-1 whitespace-nowrap shrink-0 cursor-pointer border-b-2 border-transparent hover:underline inline-flex items-center gap-1.5 ${t.mutedClass}`}
            >
              <Settings className="w-3.5 h-3.5" />
              <span>{tr.btn_settings}</span>
            </button>
            <button
              type="button"
              onClick={() => setShowAbout(true)}
              className={`py-1 whitespace-nowrap shrink-0 cursor-pointer border-b-2 border-transparent hover:underline inline-flex items-center gap-1.5 ${t.mutedClass}`}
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
              Nuframe — CBR/CBZ Comic Optimizer
            </h1>
            <p className={`text-xs mt-1 ${t.mutedClass}`}>
              Web preview of the native Rust (eframe/egui) desktop application · v0.0.4 · MIT License ·{' '}
              {prefs.theme === 'dark' ? tr.theme_dark_label : tr.theme_light_label}
            </p>
          </div>
          {notice && (
            <p className={`text-xs font-mono ${isDark ? 'text-neutral-200' : 'text-neutral-700'}`}>
              {notice}
            </p>
          )}
        </div>

        {activeTab === 'source' ? (
          <SourceExplorerView isDark={isDark} />
        ) : (
          <div className="grid grid-cols-1 lg:grid-cols-[1fr_380px] gap-6 items-start">
            {/* LEFT: Queue & Copyable Console */}
            <div className="space-y-6 min-w-0">
              {/* Batch Queue Panel */}
              <section
                aria-label={tr.heading_queue}
                className={`border rounded-none p-4 space-y-4 ${t.panelBorder}`}
                onDragOver={(e) => {
                  e.preventDefault();
                  setIsDragging(true);
                }}
                onDragLeave={() => setIsDragging(false)}
                onDrop={(e) => {
                  e.preventDefault();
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
                      title={tr.tooltip_output_folder}
                      onClick={() =>
                        setOutputDir((prev) =>
                          prev === '~/Comics/Optimized'
                            ? '~/E-Reader/Comics'
                            : '~/Comics/Optimized',
                        )
                      }
                      className={`px-3 py-1.5 text-xs border rounded-none inline-flex items-center gap-1.5 cursor-pointer transition-colors whitespace-nowrap ${t.secondaryBtn}`}
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                      <span>{tr.btn_output_folder}</span>
                    </button>
                    <button
                      type="button"
                      title={tr.tooltip_clear}
                      disabled={queue.length === 0}
                      onClick={() => {
                        setQueue([]);
                        setNotice('Queue cleared.');
                      }}
                      className={`px-3 py-1.5 text-xs border rounded-none inline-flex items-center gap-1.5 cursor-pointer transition-colors whitespace-nowrap disabled:cursor-not-allowed ${t.secondaryBtn}`}
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                      <span>{tr.btn_clear}</span>
                    </button>
                  </div>
                </div>

                {/* Output folder path line */}
                <div className={`text-xs flex flex-wrap items-center gap-2 pb-2 border-b ${t.dividerClass}`}>
                  <span className={`font-bold ${t.mutedClass}`}>Output:</span>
                  <span className="font-mono break-all">{outputDir}</span>
                </div>

                {/* Scrollable Drop Queue */}
                <div
                  className={`border border-dashed p-3 max-h-[220px] overflow-y-auto transition-colors ${
                    isDragging
                      ? isDark
                        ? 'border-white bg-neutral-900'
                        : 'border-black bg-neutral-100'
                      : t.dividerClass
                  }`}
                >
                  {queue.length === 0 ? (
                    <div className={`py-8 text-center text-xs ${t.mutedClass}`}>
                      <p>{tr.drop_prompt}</p>
                      <button
                        type="button"
                        onClick={() => setQueue(DEMO_COMICS)}
                        className={`mt-3 px-3 py-1.5 text-xs border rounded-none cursor-pointer ${t.secondaryBtn}`}
                      >
                        Restore sample comics
                      </button>
                    </div>
                  ) : (
                    <table className="w-full text-xs border-collapse">
                      <thead>
                        <tr className={`border-b text-left ${t.dividerClass}`}>
                          <th className="py-1.5 pr-3 font-bold">Archive</th>
                          <th className="py-1.5 px-2 font-bold text-right">Pages</th>
                          <th className="py-1.5 px-2 font-bold text-right">Size</th>
                          <th className="py-1.5 pl-2 font-bold text-right">Action</th>
                        </tr>
                      </thead>
                      <tbody>
                        {queue.map((item) => {
                          const pageCount = item.entries.filter(
                            (e) => !e.path.startsWith('__MACOSX') && /\.(jpe?g|png|webp|gif|bmp|tiff?)$/i.test(e.path),
                          ).length;
                          const junkCount = item.entries.length - pageCount;
                          return (
                            <tr
                              key={item.id}
                              className={`border-b last:border-b-0 ${t.dividerClass} ${t.hoverRow}`}
                            >
                              <td className="py-2 pr-3 font-mono">
                                <div className="font-bold truncate max-w-[260px]">{item.name}</div>
                                <div className={`text-[11px] ${t.mutedClass}`}>
                                  {junkCount > 0 ? `${junkCount} non-image/junk` : 'clean archive'} ·{' '}
                                  {item.entries.some((e) => e.path.includes('/'))
                                    ? 'nested subfolders'
                                    : 'root layout'}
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
                                  type="button"
                                  aria-label={`Remove ${item.name}`}
                                  onClick={() =>
                                    setQueue((prev) => prev.filter((q) => q.id !== item.id))
                                  }
                                  className={`px-2 py-1 text-[11px] border rounded-none cursor-pointer ${t.secondaryBtn}`}
                                >
                                  Remove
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
                    Non-destructive output · Stored images / DEFLATE-9 text in .cbz, pure-Rust .cb7/.cbt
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
                className={`border rounded-none p-4 space-y-3 ${t.panelBorder}`}
              >
                <div className="flex items-center justify-between gap-3">
                  <h2 className="text-sm font-bold" title={tr.tooltip_console}>
                    {tr.heading_console}
                  </h2>
                  <button
                    type="button"
                    disabled={consoleLines.length === 0}
                    onClick={handleCopyConsole}
                    className={`px-2.5 py-1 text-xs border rounded-none inline-flex items-center gap-1.5 cursor-pointer disabled:cursor-not-allowed whitespace-nowrap ${t.secondaryBtn}`}
                  >
                    {consoleCopied ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                    <span>{consoleCopied ? 'Copied' : 'Copy log'}</span>
                  </button>
                </div>

                <textarea
                  readOnly
                  aria-label="Conversion console log"
                  title={tr.tooltip_console}
                  value={consoleText}
                  placeholder="Click Preview for a safe dry-run report, or Convert to save optimized archives. Selectable with mouse or Cmd+A / Cmd+C."
                  rows={8}
                  className={`w-full p-3 text-xs font-mono tabular-nums leading-relaxed border rounded-none resize-y select-text ${t.inputClass}`}
                />
                {consoleLines.length > 0 && (() => {
                  const last = consoleLines[consoleLines.length - 1];
                  const cls =
                    last.kind === 'error'
                      ? isDark
                        ? 'text-red-400'
                        : 'text-red-600'
                      : last.kind === 'warning'
                        ? isDark
                          ? 'text-amber-400'
                          : 'text-amber-800'
                        : isDark
                          ? 'text-green-400'
                          : 'text-green-700';
                  return <p className={`text-xs font-mono tabular-nums ${cls}`}>{last.text}</p>;
                })()}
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
                          title={tr.tooltip_image_format}
                          onClick={() => setImageFormat(fmt)}
                          className={`py-1.5 px-2 text-xs font-bold border rounded-none cursor-pointer transition-colors whitespace-nowrap ${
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
                        ? 'Lossless RGBA'
                        : imageFormat === 'webp' && lossless
                          ? 'Lossless WebP'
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
                    value={quality}
                    onChange={(e) => setQuality(Number(e.target.value))}
                    className={`w-full eink-slider disabled:opacity-40 cursor-pointer ${isDark ? 'bg-[#484848]' : 'bg-[#D8D8D8]'}`}
                  />
                  {imageFormat === 'webp' && (
                    <label className="flex items-center gap-2 text-xs cursor-pointer pt-0.5">
                      <input
                        type="checkbox"
                        checked={lossless}
                        onChange={(e) => setLossless(e.target.checked)}
                        className="accent-current w-4 h-4 rounded-none"
                      />
                      <span>{tr.chk_lossless}</span>
                    </label>
                  )}
                  <p className={`text-[11px] ${t.mutedClass}`}>
                    {imageFormat === 'jpeg'
                      ? 'image/jpeg · alpha composited over white'
                      : imageFormat === 'webp'
                        ? 'image/webp · lossy quality 80 or lossless'
                        : 'image/png · lossless gray8/LA8/RGB8/RGBA8 encoding'}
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
                        title={tr.tooltip_archive_format}
                        onClick={() => setArchiveFormat(af)}
                        className={`py-1.5 px-2 text-xs font-bold border rounded-none cursor-pointer transition-colors whitespace-nowrap ${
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
                    Uses system rar CLI when installed; otherwise writes ZIP (Stored pages, DEFLATE-9 text/XML) with .cbr extension.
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
                    Max width
                  </label>
                  <input
                    id="opt-max-width"
                    type="text"
                    inputMode="numeric"
                    value={maxWidth}
                    onChange={(e) => setMaxWidth(e.target.value)}
                    title={tr.tooltip_dimensions}
                    className={`w-20 px-2.5 py-1.5 text-xs font-mono tabular-nums border rounded-none ${t.inputClass}`}
                  />
                  <span className="text-xs" aria-hidden="true">
                    ×
                  </span>
                  <label htmlFor="opt-max-height" className="sr-only">
                    Max height
                  </label>
                  <input
                    id="opt-max-height"
                    type="text"
                    inputMode="numeric"
                    value={maxHeight}
                    onChange={(e) => setMaxHeight(e.target.value)}
                    title={tr.tooltip_dimensions}
                    className={`w-20 px-2.5 py-1.5 text-xs font-mono tabular-nums border rounded-none ${t.inputClass}`}
                  />
                  <span className={`text-xs font-mono ${t.mutedClass}`}>px</span>
                </div>
                {!validation.ok ? (
                  <p
                    role="alert"
                    className={`text-xs font-bold ${isDark ? 'text-red-400' : 'text-red-600'}`}
                  >
                    {validation.error}
                  </p>
                ) : (
                  <p className={`text-[11px] ${t.mutedClass}`}>
                    Bounds: 240–4,320 W × 320–7,680 H. Smaller images stay untouched.
                  </p>
                )}
              </div>

              {/* Cleanup & Optional E-Ink Grayscale */}
              <div className={`pt-4 border-t space-y-2.5 ${t.dividerClass}`}>
                <label className="flex items-start gap-2.5 text-xs cursor-pointer" title={tr.tooltip_os_junk}>
                  <input
                    type="checkbox"
                    checked={removeOsJunk}
                    onChange={(e) => setRemoveOsJunk(e.target.checked)}
                    className="mt-0.5 accent-current w-4 h-4 shrink-0"
                  />
                  <span>{tr.chk_remove_os_junk}</span>
                </label>

                <label className="flex items-start gap-2.5 text-xs cursor-pointer" title={tr.tooltip_flatten}>
                  <input
                    type="checkbox"
                    checked={flattenToRoot}
                    onChange={(e) => setFlattenToRoot(e.target.checked)}
                    className="mt-0.5 accent-current w-4 h-4 shrink-0"
                  />
                  <span>{tr.chk_flatten_root}</span>
                </label>

                <label className="flex items-start gap-2.5 text-xs cursor-pointer" title={tr.tooltip_grayscale}>
                  <input
                    type="checkbox"
                    checked={grayscale}
                    onChange={(e) => setGrayscale(e.target.checked)}
                    className="mt-0.5 accent-current w-4 h-4 shrink-0"
                  />
                  <span>
                    <span className="block">{tr.chk_grayscale}</span>
                    <span className={`block text-[11px] mt-0.5 ${t.mutedClass}`}>
                      Quantizes luminance to 0, 85, 170, 255 preserving alpha.
                    </span>
                  </span>
                </label>

                {/* Live 4-level luminance ramp canvas */}
                <div className="pt-1 space-y-1">
                  <div className={`flex items-center justify-between text-[11px] ${t.mutedClass}`}>
                    <span>{tr.heading_preview_sample}</span>
                    <span className="font-mono">{grayscale ? '4 levels' : '256 levels'}</span>
                  </div>
                  <canvas
                    ref={canvasRef}
                    width={320}
                    height={22}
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
