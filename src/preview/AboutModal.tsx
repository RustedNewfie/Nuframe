import { useEffect, useRef } from 'react';
import { ExternalLink, Mail, Star, X } from 'lucide-react';
import { type LangCode, getTranslations } from './i18n';
import { APP_VERSION } from './nuframeEngine';
import { getEInkTokens } from './themeTokens';

interface AboutModalProps {
  open: boolean;
  onClose: () => void;
  isDark: boolean;
  lang: LangCode;
}

export function AboutModal({ open, onClose, isDark, lang }: AboutModalProps) {
  const panelRef = useRef<HTMLDivElement>(null);
  const closeBtnRef = useRef<HTMLButtonElement>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);
  const wasOpenRef = useRef(false);

  useEffect(() => {
    if (open && !wasOpenRef.current) {
      prevFocusRef.current = document.activeElement as HTMLElement | null;
      window.requestAnimationFrame(() => closeBtnRef.current?.focus());
    } else if (!open && wasOpenRef.current) {
      prevFocusRef.current?.focus();
      prevFocusRef.current = null;
    }
    wasOpenRef.current = open;
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
        return;
      }
      if (e.key === 'Tab' && panelRef.current) {
        const focusable = Array.from(
          panelRef.current.querySelectorAll<HTMLElement>(
            'a[href], button:not([disabled]), input:not([disabled]), [tabindex]:not([tabindex="-1"])',
          ),
        );
        if (focusable.length === 0) return;
        const first = focusable[0];
        const last = focusable[focusable.length - 1];
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [open, onClose]);

  if (!open) return null;
  const tr = getTranslations(lang);
  const t = getEInkTokens(isDark);

  const renderMadeWith = (label: string) => {
    const heart = label.includes('♥') ? '♥' : label.includes('❤') ? '❤' : null;
    if (!heart) return label;
    const [before, ...rest] = label.split(heart);
    return (
      <>
        {before}
        <span className="text-[#DC2626]" aria-label="love">
          &#x2764;&#xFE0E;
        </span>
        {rest.join(heart)}
      </>
    );
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/50 flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="nuframe-about-title"
      onClick={onClose}
    >
      <div
        ref={panelRef}
        className={`border-[1.5px] max-w-[560px] w-full max-h-[calc(100vh-2rem)] overflow-y-auto rounded-none font-eink ${t.frameClass}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className={`px-5 py-3.5 border-b flex items-center justify-between ${t.dividerClass}`}>
          <h2 id="nuframe-about-title" className="text-base font-bold tracking-tight whitespace-nowrap">
            {tr.about_title}
          </h2>
          <button
            ref={closeBtnRef}
            type="button"
            onClick={onClose}
            aria-label={tr.btn_close}
            className={`min-w-[32px] min-h-[32px] flex items-center justify-center border rounded-none transition-colors cursor-pointer ${t.secondaryBtn}`}
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-5">
          <div className="flex items-start gap-4">
            <img
              src="/icon.png"
              alt={tr.hero_title}
              referrerPolicy="no-referrer"
              className={`w-16 h-16 border object-contain bg-white shrink-0 ${t.panelBorder}`}
            />
            <div>
              <h3 className="text-base font-bold leading-snug whitespace-nowrap">{tr.hero_title}</h3>
              <p className={`text-xs font-mono tabular-nums mt-0.5 ${t.mutedClass}`}>
                {tr.label_version} {APP_VERSION} (MIT License)
              </p>
              <p className={`text-xs mt-2 leading-relaxed ${t.mutedClass}`}>
                {tr.about_description}
              </p>
            </div>
          </div>

          <div className={`pt-4 border-t space-y-2.5 text-xs ${t.dividerClass}`}>
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
              <span className="font-bold">{tr.label_website}</span>
              <a
                href="https://RustedNewfie.github.io"
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 hover:underline eink-focus"
              >
                <span>RustedNewfie.github.io</span>
                <ExternalLink className="w-3.5 h-3.5 shrink-0" />
              </a>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
              <span className="font-bold">{tr.label_email}</span>
              <a
                href="mailto:RustedNewfie@iCloud.com"
                className="inline-flex items-center gap-1 hover:underline eink-focus"
              >
                <span>RustedNewfie@iCloud.com</span>
                <Mail className="w-3.5 h-3.5 shrink-0" />
              </a>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
              <span className="font-bold">{tr.label_icons_credit}</span>
              <a
                href="https://lucide.dev"
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 hover:underline eink-focus"
              >
                <span>Lucide Icons (ISC)</span>
                <ExternalLink className="w-3.5 h-3.5 shrink-0" />
              </a>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1">
              <span className="font-bold">{tr.label_companion_apps}</span>
              <span className="inline-flex items-center gap-2">
                <a
                  href="https://github.com/RustedNewfie/Nuflow"
                  target="_blank"
                  rel="noreferrer"
                  className="hover:underline eink-focus"
                >
                  Nuflow
                </a>
                <span aria-hidden="true">·</span>
                <a
                  href="https://github.com/RustedNewfie/Nufolio"
                  target="_blank"
                  rel="noreferrer"
                  className="hover:underline eink-focus"
                >
                  Nufolio
                </a>
              </span>
            </div>
          </div>

          <div className={`pt-4 border-t space-y-2.5 ${t.dividerClass}`}>
            <p className={`text-xs leading-relaxed ${t.mutedClass}`}>{tr.about_star_text}</p>
            <a
              href="https://github.com/RustedNewfie/Nuframe"
              target="_blank"
              rel="noreferrer"
              className={`inline-flex items-center gap-1.5 px-4 py-1.5 text-xs font-bold border rounded-none transition-colors cursor-pointer eink-focus ${t.primaryBtn}`}
            >
              <Star className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
              <span>{tr.btn_star_github}</span>
            </a>
          </div>

          <div className={`pt-4 border-t flex items-center justify-between gap-4 ${t.dividerClass}`}>
            <p className={`text-xs ${t.mutedClass}`}>{renderMadeWith(tr.label_made_with)}</p>
            <button
              type="button"
              onClick={onClose}
              className={`px-4 py-2 min-h-[38px] text-xs font-bold border rounded-none transition-colors cursor-pointer whitespace-nowrap shrink-0 ${t.primaryBtn}`}
            >
              {tr.btn_close}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
