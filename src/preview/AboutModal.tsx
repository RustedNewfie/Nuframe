import { ExternalLink, Mail, X } from 'lucide-react';
import { type LangCode, getTranslations } from './i18n';
import { getEInkTokens } from './themeTokens';

interface AboutModalProps {
  open: boolean;
  onClose: () => void;
  isDark: boolean;
  lang: LangCode;
}

export function AboutModal({ open, onClose, isDark, lang }: AboutModalProps) {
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
        <span style={{ color: '#DC2626' }} aria-label="love">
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
        className={`border-[1.5px] max-w-md w-full rounded-none font-eink ${t.frameClass}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className={`px-5 py-3.5 border-b flex items-center justify-between ${t.dividerClass}`}>
          <h2 id="nuframe-about-title" className="text-sm font-bold tracking-tight">
            {tr.about_title}
          </h2>
          <button
            type="button"
            onClick={onClose}
            aria-label={tr.btn_close}
            className={`p-1 border rounded-none transition-colors cursor-pointer ${t.secondaryBtn}`}
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4">
          <div className="flex items-start gap-4">
            <img
              src="/icon.png"
              alt="Nuframe Newfoundland dog compressing comic books icon"
              referrerPolicy="no-referrer"
              className={`w-16 h-16 border object-contain bg-white shrink-0 ${t.panelBorder}`}
            />
            <div>
              <h3 className="text-sm font-bold">Nuframe — CBR/CBZ Comic Optimizer</h3>
              <p className={`text-xs font-mono tabular-nums mt-0.5 ${t.mutedClass}`}>
                {tr.label_version} 0.0.4 (MIT License)
              </p>
              <p className={`text-xs mt-1.5 leading-relaxed ${t.mutedClass}`}>
                Native macOS, Windows &amp; Linux Rust GUI (eframe/egui) for CBZ, CBR, CB7 (7z), and
                CBT (tar) archives with Nuflow&apos;s E-Ink Bitter Pro typography, 44 languages,
                JPEG/WebP/PNG conversion, root flattening, OS junk scrubbing, and 4-level E-Ink
                grayscale.
              </p>
            </div>
          </div>

          <div className={`pt-3 border-t space-y-2 text-xs ${t.dividerClass}`}>
            <div className="flex items-center justify-between gap-4">
              <span className="font-bold">{tr.label_website}</span>
              <a
                href="https://RustedNewfie.github.io"
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 hover:underline"
              >
                <span>RustedNewfie.github.io</span>
                <ExternalLink className="w-3 h-3" />
              </a>
            </div>
            <div className="flex items-center justify-between gap-4">
              <span className="font-bold">{tr.label_email}</span>
              <a
                href="mailto:RustedNewfie@iCloud.com"
                className="inline-flex items-center gap-1 hover:underline"
              >
                <span>RustedNewfie@iCloud.com</span>
                <Mail className="w-3 h-3" />
              </a>
            </div>
            <div className="flex items-center justify-between gap-4">
              <span className="font-bold">{tr.label_icons_credit}</span>
              <a
                href="https://lucide.dev"
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 hover:underline"
              >
                <span>Lucide Icons (ISC)</span>
                <ExternalLink className="w-3 h-3" />
              </a>
            </div>
            <div className="flex items-center justify-between gap-4">
              <span className="font-bold">Companion apps</span>
              <span className="inline-flex items-center gap-2">
                <a
                  href="https://github.com/RustedNewfie/Nuflow"
                  target="_blank"
                  rel="noreferrer"
                  className="hover:underline"
                >
                  Nuflow
                </a>
                <span aria-hidden="true">·</span>
                <a
                  href="https://github.com/RustedNewfie/Nufolio"
                  target="_blank"
                  rel="noreferrer"
                  className="hover:underline"
                >
                  Nufolio
                </a>
              </span>
            </div>
          </div>

          <div className={`pt-3 border-t flex items-center justify-between ${t.dividerClass}`}>
            <p className={`text-xs ${t.mutedClass}`}>{renderMadeWith(tr.label_made_with)}</p>
            <button
              type="button"
              onClick={onClose}
              className={`px-4 py-1.5 text-xs font-bold border rounded-none transition-colors cursor-pointer whitespace-nowrap shrink-0 ${t.primaryBtn}`}
            >
              {tr.btn_close}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
