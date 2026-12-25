import { useEffect, useRef, useState } from 'react';
import { Copy, Check, FileCode, FileText } from 'lucide-react';
import { getTranslations } from './i18n';
import { REPO_FILES } from './rustFiles';
import { getEInkTokens } from './themeTokens';

export function SourceExplorerView({ isDark, lang = 'en' }: { isDark: boolean; lang?: string }) {
  const [activePath, setActivePath] = useState(REPO_FILES[0].path);
  const [copied, setCopied] = useState(false);
  const [copyError, setCopyError] = useState<string | null>(null);
  const copyTimerRef = useRef<number | null>(null);
  const t = getEInkTokens(isDark);
  const tr = getTranslations(lang);
  const activeFile = REPO_FILES.find((f) => f.path === activePath) ?? REPO_FILES[0];

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  const handleCopy = async () => {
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
        {(['Rust Core', 'Rust GUI', 'Documentation', 'Build'] as const).map((group) => {
          const items = REPO_FILES.filter((f) => f.group === group);
          return (
            <div key={group} className="space-y-1">
              <div className={`text-xs font-bold px-2 py-1 ${t.mutedClass}`}>{group}</div>
              {items.map((file) => {
                const active = file.path === activePath;
                return (
                  <button
                    key={file.path}
                    type="button"
                    aria-current={active ? 'page' : undefined}
                    onClick={() => setActivePath(file.path)}
                    className={`w-full px-2 py-1.5 text-left text-xs font-mono flex items-center gap-2 border rounded-none cursor-pointer transition-colors eink-focus ${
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
        })}
      </aside>

      <div className="flex flex-col min-w-0">
        <div className={`px-4 py-2.5 border-b flex items-center justify-between gap-3 ${t.dividerClass}`}>
          <span className="text-xs font-mono font-bold truncate">{activeFile.path}</span>
          <button
            type="button"
            onClick={handleCopy}
            className={`px-2.5 py-1.5 text-xs border rounded-none inline-flex items-center gap-1.5 cursor-pointer whitespace-nowrap shrink-0 ${t.secondaryBtn}`}
          >
            {copied ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
            <span>{copied ? tr.btn_copied : tr.btn_copy}</span>
          </button>
        </div>
        {copyError && (
          <p
            role="status"
            aria-live="polite"
            className={`px-4 py-1.5 text-xs border-b ${t.dividerClass} ${isDark ? 'text-amber-400' : 'text-amber-800'}`}
          >
            {copyError}
          </p>
        )}
        <pre
          className={`p-4 text-xs font-mono leading-relaxed overflow-auto max-h-[590px] select-text ${
            isDark ? 'bg-black text-neutral-100' : 'bg-white text-neutral-900'
          }`}
        >
          <code>{activeFile.content}</code>
        </pre>
      </div>
    </div>
  );
}
