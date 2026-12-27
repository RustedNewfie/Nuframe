import { useEffect, useRef, useState } from 'react';
import { Copy, Check, FileCode, FileText } from 'lucide-react';
import { getTranslations } from './i18n';
import type { RepoFileEntry } from './rustFiles';
import { getEInkTokens } from './themeTokens';

export function SourceExplorerView({
  isDark,
  lang = 'en',
  files,
}: {
  isDark: boolean;
  lang?: string;
  files?: RepoFileEntry[];
}) {
  const [loadedFiles, setLoadedFiles] = useState<RepoFileEntry[]>(files ?? []);
  useEffect(() => {
    if (files !== undefined) {
      setLoadedFiles(files);
      return;
    }
    let cancelled = false;
    import('./rustFiles')
      .then((m) => {
        if (!cancelled) setLoadedFiles(m.REPO_FILES);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [files]);

  const repoFiles = files ?? loadedFiles;
  const [activePath, setActivePath] = useState(() => repoFiles[0]?.path ?? '');
  const [query, setQuery] = useState('');
  const [copied, setCopied] = useState(false);
  const [copyError, setCopyError] = useState<string | null>(null);
  const copyTimerRef = useRef<number | null>(null);
  const viewerRef = useRef<HTMLDivElement>(null);
  const preRef = useRef<HTMLPreElement>(null);
  const t = getEInkTokens(isDark);
  const tr = getTranslations(lang);
  const activeFile = repoFiles.find((f) => f.path === activePath) ?? repoFiles[0];
  const normalizedQuery = query.trim().toLowerCase();
  const groupedFiles = (['Rust Core', 'Rust GUI', 'Documentation', 'Build'] as const).map(
    (group) => ({
      group,
      items: repoFiles.filter(
        (f) =>
          f.group === group &&
          (normalizedQuery === '' || f.path.toLowerCase().includes(normalizedQuery)),
      ),
    }),
  );
  const totalMatches = groupedFiles.reduce((acc, g) => acc + g.items.length, 0);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  const handleSelectFile = (path: string) => {
    setActivePath(path);
    if (preRef.current) {
      preRef.current.scrollTop = 0;
    }
    if (typeof window !== 'undefined' && window.innerWidth < 768) {
      viewerRef.current?.scrollIntoView({ block: 'nearest' });
    }
  };

  const handleCopy = async () => {
    if (!activeFile) return;
    try {
      await navigator.clipboard.writeText(activeFile.content);
      setCopyError(null);
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
      setCopied(true);
      copyTimerRef.current = window.setTimeout(() => {
        setCopied(false);
        copyTimerRef.current = null;
      }, 1500);
    } catch {
      setCopied(false);
      setCopyError(tr.notice_copy_failed);
    }
  };

  return (
    <div className={`border rounded-none grid grid-cols-1 md:grid-cols-[260px_1fr] min-h-[540px] ${t.panelBorder}`}>
      <aside className={`border-b md:border-b-0 md:border-r p-3 space-y-4 overflow-y-auto max-h-[640px] ${t.dividerClass}`}>
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={tr.placeholder_filter_files}
          aria-label={tr.placeholder_filter_files}
          className={`w-full px-2.5 py-1.5 text-xs font-mono border rounded-none ${t.inputClass}`}
        />
        {totalMatches === 0 ? (
          <div className={`border rounded-none p-3 text-xs space-y-2 ${t.dividerClass}`}>
            <p className={t.mutedClass}>{tr.empty_filter_files}</p>
            <button
              type="button"
              onClick={() => setQuery('')}
              className={`px-2.5 py-1 text-xs border rounded-none cursor-pointer ${t.secondaryBtn}`}
            >
              {tr.btn_clear_filter}
            </button>
          </div>
        ) : (
          groupedFiles.map(({ group, items }) => {
            if (items.length === 0) return null;
            return (
              <div key={group} className="space-y-1">
                <div className={`text-xs font-bold px-2 py-1 flex items-center justify-between ${t.mutedClass}`}>
                  <span>{group}</span>
                  <span className="font-mono tabular-nums text-[10px]">{items.length}</span>
                </div>
                {items.map((file) => {
                  const active = file.path === activeFile?.path;
                  return (
                    <button
                      key={file.path}
                      type="button"
                      aria-current={active ? 'page' : undefined}
                      onClick={() => handleSelectFile(file.path)}
                      className={`w-full px-2 py-1.5 text-left text-xs font-mono flex items-center gap-2 border rounded-none cursor-pointer eink-focus ${
                        active
                          ? isDark
                            ? 'bg-white text-black border-white font-bold'
                            : 'bg-black text-white border-black font-bold'
                          : `border-transparent ${t.hoverRow}`
                      }`}
                    >
                      {group === 'Documentation' ? (
                        <FileText className="w-3.5 h-3.5 shrink-0" />
                      ) : (
                        <FileCode className="w-3.5 h-3.5 shrink-0" />
                      )}
                      <span className="truncate">{file.path}</span>
                    </button>
                  );
                })}
              </div>
            );
          })
        )}
      </aside>

      <div ref={viewerRef} className="flex flex-col min-w-0">
        <div className={`px-4 py-2.5 border-b flex items-center justify-between gap-3 ${t.dividerClass}`}>
          <span className="text-xs font-mono font-bold truncate">{activeFile?.path ?? ''}</span>
          <button
            type="button"
            disabled={!activeFile}
            onClick={handleCopy}
            className={`px-2.5 py-1.5 text-xs border rounded-none inline-flex items-center gap-1.5 cursor-pointer whitespace-nowrap shrink-0 ${t.secondaryBtn}`}
          >
            {copied ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
            <span>{copied ? tr.btn_copied : tr.btn_copy}</span>
          </button>
        </div>
        <p
          role="status"
          aria-live="polite"
          className={
            copyError
              ? `px-4 py-1.5 text-xs border-b ${t.dividerClass} ${isDark ? 'text-amber-400' : 'text-amber-800'}`
              : 'sr-only'
          }
        >
          {copyError ?? ''}
        </p>
        <pre
          ref={preRef}
          tabIndex={0}
          aria-label={activeFile?.path ?? tr.placeholder_filter_files}
          className={`p-4 text-xs font-mono leading-relaxed overflow-auto max-h-[590px] select-text eink-focus ${
            isDark ? 'bg-black text-neutral-100' : 'bg-white text-neutral-900'
          }`}
        >
          <code>{activeFile?.content ?? ''}</code>
        </pre>
      </div>
    </div>
  );
}
