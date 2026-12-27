import { useEffect, useRef, useState } from 'react';
import { ChevronDown, Image as ImageIcon, Languages, Moon, Sun, X } from 'lucide-react';
import { FlagIcon } from './FlagIcon';
import { LANGUAGES, getTranslations } from './i18n';
import {
  DEFAULT_PREFS,
  type NuframePrefs,
  formatDimensionError,
  validateDimensions,
} from './nuframeEngine';
import { getEInkTokens } from './themeTokens';

interface SettingsModalProps {
  open: boolean;
  prefs: NuframePrefs;
  onSave: (next: NuframePrefs) => void;
  onClose: () => void;
}

export function shouldOpenListboxUpward(
  rectBottom: number,
  rectTop: number,
  viewportHeight: number,
  menuMaxHeight = 250,
): boolean {
  const spaceBelow = viewportHeight - rectBottom;
  return spaceBelow < menuMaxHeight && rectTop > spaceBelow;
}

export function findLanguageTypeaheadIndex(
  languages: ReadonlyArray<{ code: string; nativeName: string }>,
  query: string,
  currentIdx: number,
): number {
  const needle = query.trim().toLowerCase();
  if (!needle || languages.length === 0) return -1;
  const total = languages.length;
  const start = needle.length === 1 ? (currentIdx + 1) % total : Math.max(0, currentIdx);
  for (let offset = 0; offset < total; offset += 1) {
    const idx = (start + offset) % total;
    const item = languages[idx];
    if (
      item.nativeName.toLowerCase().startsWith(needle) ||
      item.code.toLowerCase().startsWith(needle)
    ) {
      return idx;
    }
  }
  return -1;
}

export function SettingsModal({ open, prefs, onSave, onClose }: SettingsModalProps) {
  const [draftWidth, setDraftWidth] = useState(String(prefs.maxWidth));
  const [draftHeight, setDraftHeight] = useState(String(prefs.maxHeight));
  const [draftLang, setDraftLang] = useState(prefs.language);
  const [draftTheme, setDraftTheme] = useState(prefs.theme);
  const [langMenuOpen, setLangMenuOpen] = useState(false);
  const [listboxUpward, setListboxUpward] = useState(false);
  const [highlightedIdx, setHighlightedIdx] = useState(0);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const typeaheadRef = useRef({ buf: '', time: 0 });

  const panelRef = useRef<HTMLDivElement>(null);
  const closeBtnRef = useRef<HTMLButtonElement>(null);
  const langContainerRef = useRef<HTMLDivElement>(null);
  const langBtnRef = useRef<HTMLButtonElement>(null);
  const listboxRef = useRef<HTMLDivElement>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);
  const wasOpenRef = useRef(false);

  const closeModal = () => {
    setLangMenuOpen(false);
    onClose();
  };

  useEffect(() => {
    if (open && !wasOpenRef.current) {
      setDraftWidth(String(prefs.maxWidth));
      setDraftHeight(String(prefs.maxHeight));
      setDraftLang(prefs.language);
      setDraftTheme(prefs.theme);
      setLangMenuOpen(false);
      setStatusMsg(null);
      prevFocusRef.current = document.activeElement as HTMLElement | null;
      window.requestAnimationFrame(() => closeBtnRef.current?.focus());
    } else if (!open && wasOpenRef.current) {
      prevFocusRef.current?.focus();
      prevFocusRef.current = null;
    }
    wasOpenRef.current = open;
  }, [open, prefs]);

  useEffect(() => {
    if (!open) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        if (langMenuOpen) {
          setLangMenuOpen(false);
          langBtnRef.current?.focus();
        } else {
          setLangMenuOpen(false);
          onClose();
        }
        return;
      }
      if (e.key === 'Tab' && panelRef.current) {
        const focusable = Array.from(
          panelRef.current.querySelectorAll<HTMLElement>(
            'button:not([disabled]), input:not([disabled]), [tabindex]:not([tabindex="-1"])',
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
  }, [open, langMenuOpen, onClose]);

  useEffect(() => {
    if (!langMenuOpen) return;
    const handlePointerDown = (e: MouseEvent) => {
      if (langContainerRef.current && !langContainerRef.current.contains(e.target as Node)) {
        setLangMenuOpen(false);
      }
    };
    document.addEventListener('mousedown', handlePointerDown);
    return () => document.removeEventListener('mousedown', handlePointerDown);
  }, [langMenuOpen]);

  useEffect(() => {
    if (!langMenuOpen || !listboxRef.current) return;
    const opts = listboxRef.current.querySelectorAll<HTMLButtonElement>('[role="option"]');
    const idx = Math.max(
      0,
      LANGUAGES.findIndex((l) => l.code === draftLang),
    );
    setHighlightedIdx(idx);
    const target = opts[idx];
    target?.scrollIntoView({ block: 'nearest' });
    window.requestAnimationFrame(() => target?.focus());
    // Intentionally re-run only when dropdown opens, not on every draftLang change.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [langMenuOpen]);

  if (!open) return null;

  const isDark = draftTheme === 'dark';
  const t = getEInkTokens(isDark);
  const tr = getTranslations(draftLang);
  const validation = validateDimensions(draftWidth, draftHeight);
  const validationError = formatDimensionError(validation, tr);
  const currentLang = LANGUAGES.find((l) => l.code === draftLang) ?? LANGUAGES[0];

  const handleSave = () => {
    if (!validation.ok || validation.width === undefined || validation.height === undefined) {
      return;
    }
    onSave({
      ...prefs,
      maxWidth: validation.width,
      maxHeight: validation.height,
      language: draftLang,
      theme: draftTheme,
    });
    setStatusMsg(tr.status_settings_saved);
  };

  const handleReset = () => {
    setDraftWidth(String(DEFAULT_PREFS.maxWidth));
    setDraftHeight(String(DEFAULT_PREFS.maxHeight));
    setDraftLang(DEFAULT_PREFS.language);
    setDraftTheme(DEFAULT_PREFS.theme);
    setStatusMsg(getTranslations(DEFAULT_PREFS.language).status_settings_reset);
  };

  const commitLanguage = (code: string) => {
    setDraftLang(code);
    setLangMenuOpen(false);
    setStatusMsg(null);
    langBtnRef.current?.focus();
  };

  const handleListboxKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'Tab') {
      setLangMenuOpen(false);
      return;
    }
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      const picked = LANGUAGES[highlightedIdx];
      if (picked) commitLanguage(picked.code);
      return;
    }
    const moveHighlight = (nextIndex: number) => {
      setHighlightedIdx(nextIndex);
      const opts = listboxRef.current?.querySelectorAll<HTMLButtonElement>('[role="option"]');
      opts?.[nextIndex]?.scrollIntoView({ block: 'nearest' });
      opts?.[nextIndex]?.focus();
    };
    if (
      e.key !== 'ArrowDown' &&
      e.key !== 'ArrowUp' &&
      e.key !== 'Home' &&
      e.key !== 'End'
    ) {
      if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
        e.preventDefault();
        const now = Date.now();
        const prev = typeaheadRef.current;
        const ch = e.key.toLowerCase();
        const nextBuf =
          now - prev.time < 650 && !(prev.buf.length === 1 && prev.buf === ch)
            ? prev.buf + ch
            : ch;
        typeaheadRef.current = { buf: nextBuf, time: now };
        const matched = findLanguageTypeaheadIndex(LANGUAGES, nextBuf, highlightedIdx);
        if (matched >= 0) {
          moveHighlight(matched);
        }
      }
      return;
    }
    e.preventDefault();
    let nextIndex = highlightedIdx;
    if (e.key === 'ArrowDown') nextIndex = (nextIndex + 1) % LANGUAGES.length;
    else if (e.key === 'ArrowUp') nextIndex = (nextIndex - 1 + LANGUAGES.length) % LANGUAGES.length;
    else if (e.key === 'Home') nextIndex = 0;
    else if (e.key === 'End') nextIndex = LANGUAGES.length - 1;
    moveHighlight(nextIndex);
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/50 flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="nuframe-settings-title"
      onClick={closeModal}
    >
      <div
        ref={panelRef}
        className={`border-[1.5px] max-w-lg w-full max-h-[calc(100vh-2rem)] overflow-y-auto rounded-none font-eink ${t.frameClass}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className={`px-5 py-3.5 border-b flex items-center justify-between ${t.dividerClass}`}>
          <h2 id="nuframe-settings-title" className="text-sm font-bold tracking-tight">
            {tr.settings_title}
          </h2>
          <button
            ref={closeBtnRef}
            type="button"
            onClick={closeModal}
            aria-label={tr.btn_close}
            className={`p-1.5 min-w-[28px] min-h-[28px] flex items-center justify-center border rounded-none cursor-pointer transition-colors ${t.secondaryBtn}`}
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-5">
          {/* Default Max Dimensions */}
          <div className="space-y-2">
            <h3 className="text-sm font-bold flex items-center gap-2">
              <ImageIcon className="w-4 h-4" />
              <span>{tr.settings_dims_heading}</span>
            </h3>
            <p className={`text-xs ${t.mutedClass}`}>{tr.settings_dims_desc}</p>
            <div className="flex flex-wrap items-center gap-2 pt-1">
              <label className="text-xs font-bold" htmlFor="settings-max-width">
                W
              </label>
              <input
                id="settings-max-width"
                type="text"
                inputMode="numeric"
                aria-invalid={Boolean(validation.widthInvalid)}
                aria-describedby={!validation.ok ? 'settings-dims-error' : undefined}
                value={draftWidth}
                onChange={(e) => {
                  setDraftWidth(e.target.value);
                  setStatusMsg(null);
                }}
                title={tr.tooltip_dimensions}
                className={`w-24 px-2.5 py-1.5 text-xs font-mono tabular-nums border rounded-none ${
                  validation.widthInvalid ? (isDark ? 'border-red-400 ' : 'border-red-600 ') : ''
                }${t.inputClass}`}
              />
              <span className="text-xs" aria-hidden="true">
                ×
              </span>
              <label className="text-xs font-bold" htmlFor="settings-max-height">
                H
              </label>
              <input
                id="settings-max-height"
                type="text"
                inputMode="numeric"
                aria-invalid={Boolean(validation.heightInvalid)}
                aria-describedby={!validation.ok ? 'settings-dims-error' : undefined}
                value={draftHeight}
                onChange={(e) => {
                  setDraftHeight(e.target.value);
                  setStatusMsg(null);
                }}
                title={tr.tooltip_dimensions}
                className={`w-24 px-2.5 py-1.5 text-xs font-mono tabular-nums border rounded-none ${
                  validation.heightInvalid ? (isDark ? 'border-red-400 ' : 'border-red-600 ') : ''
                }${t.inputClass}`}
              />
              <span className={`text-xs font-mono ${t.mutedClass}`}>px</span>
            </div>
            {!validation.ok && validationError && (
              <p
                id="settings-dims-error"
                role="alert"
                className={`text-xs font-bold ${isDark ? 'text-red-400' : 'text-red-600'}`}
              >
                {validationError}
              </p>
            )}
          </div>

          {/* 44-Language Picker */}
          <div className={`pt-4 border-t space-y-2 ${t.dividerClass}`}>
            <h3 className="text-sm font-bold flex items-center gap-2">
              <Languages className="w-4 h-4" />
              <span>{tr.settings_lang_heading}</span>
            </h3>
            <p className={`text-xs ${t.mutedClass}`}>{tr.settings_lang_desc}</p>
            <div className="flex flex-wrap items-center gap-2.5 pt-1 relative">
              <span id="settings-lang-label" className="text-xs font-bold whitespace-nowrap">
                {tr.label_app_language}
              </span>
              <div ref={langContainerRef} className="relative">
                <button
                  ref={langBtnRef}
                  type="button"
                  aria-haspopup="listbox"
                  aria-expanded={langMenuOpen}
                  aria-controls="nuframe-lang-listbox"
                  aria-labelledby="settings-lang-label settings-lang-value"
                  title={tr.tooltip_app_language}
                  onClick={() => {
                    setLangMenuOpen((v) => {
                      const next = !v;
                      if (next && langBtnRef.current && typeof window !== 'undefined') {
                        const rect = langBtnRef.current.getBoundingClientRect();
                        setListboxUpward(
                          shouldOpenListboxUpward(rect.bottom, rect.top, window.innerHeight),
                        );
                      }
                      return next;
                    });
                  }}
                  className={`min-w-[230px] max-w-full px-3 py-1.5 text-xs border rounded-none flex items-center justify-between gap-2 cursor-pointer transition-colors ${t.secondaryBtn}`}
                >
                  <span id="settings-lang-value" className="inline-flex items-center gap-2">
                    <FlagIcon code={currentLang.code} />
                    <span>{currentLang.nativeName}</span>
                  </span>
                  <ChevronDown
                    className={`w-3.5 h-3.5 shrink-0 transition-transform duration-100 ${
                      langMenuOpen ? 'rotate-180' : ''
                    }`}
                  />
                </button>
                {langMenuOpen && (
                  <div
                    ref={listboxRef}
                    id="nuframe-lang-listbox"
                    role="listbox"
                    aria-label={tr.label_app_language}
                    aria-activedescendant={`nuframe-lang-opt-${LANGUAGES[highlightedIdx]?.code ?? draftLang}`}
                    onKeyDown={handleListboxKeyDown}
                    className={`absolute left-0 ${
                      listboxUpward ? 'bottom-full mb-1' : 'top-full mt-1'
                    } w-[250px] max-w-[calc(100vw-3rem)] max-h-[min(240px,45vh)] overflow-y-auto border-[1.5px] z-20 ${t.frameClass}`}
                  >
                    {LANGUAGES.map((lang, idx) => {
                      const selected = lang.code === draftLang;
                      const active = idx === highlightedIdx;
                      return (
                        <button
                          key={lang.code}
                          id={`nuframe-lang-opt-${lang.code}`}
                          type="button"
                          role="option"
                          tabIndex={active ? 0 : -1}
                          aria-selected={selected}
                          onMouseEnter={() => setHighlightedIdx(idx)}
                          onClick={() => commitLanguage(lang.code)}
                          className={`w-full px-3 py-1.5 text-xs text-left flex items-center gap-2 cursor-pointer eink-focus ${
                            selected
                              ? isDark
                                ? 'bg-white text-black font-bold'
                                : 'bg-black text-white font-bold'
                              : active
                                ? isDark
                                  ? 'bg-neutral-800 text-white'
                                  : 'bg-neutral-200 text-black'
                                : isDark
                                  ? 'hover:bg-neutral-800 text-white'
                                  : 'hover:bg-neutral-100 text-black'
                          }`}
                        >
                          <FlagIcon code={lang.code} />
                          <span className="flex-1 truncate">{lang.nativeName}</span>
                          <span className="text-[10px] font-mono opacity-75">{lang.code}</span>
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>
          </div>

          {/* 2-Theme E-Ink Selection */}
          <div className={`pt-4 border-t space-y-2.5 ${t.dividerClass}`}>
            <h3 className="text-sm font-bold flex items-center gap-2">
              {isDark ? <Moon className="w-4 h-4" /> : <Sun className="w-4 h-4" />}
              <span>{tr.appearance_heading}</span>
            </h3>
            <p className={`text-xs ${t.mutedClass}`}>{tr.appearance_desc}</p>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1">
              <button
                type="button"
                aria-pressed={draftTheme === 'light'}
                onClick={() => {
                  setDraftTheme('light');
                  setStatusMsg(null);
                }}
                className={`px-3 py-2 text-xs font-bold border rounded-none flex items-center justify-center gap-2 cursor-pointer transition-colors whitespace-nowrap ${
                  draftTheme === 'light' ? t.primaryBtn : t.secondaryBtn
                }`}
              >
                <Sun className="w-3.5 h-3.5" />
                <span>{tr.theme_light_label}</span>
              </button>
              <button
                type="button"
                aria-pressed={draftTheme === 'dark'}
                onClick={() => {
                  setDraftTheme('dark');
                  setStatusMsg(null);
                }}
                className={`px-3 py-2 text-xs font-bold border rounded-none flex items-center justify-center gap-2 cursor-pointer transition-colors whitespace-nowrap ${
                  draftTheme === 'dark' ? t.primaryBtn : t.secondaryBtn
                }`}
              >
                <Moon className="w-3.5 h-3.5" />
                <span>{tr.theme_dark_label}</span>
              </button>
            </div>
          </div>

          <p
            role="status"
            aria-live="polite"
            className={
              statusMsg
                ? `text-xs font-bold ${isDark ? 'text-green-400' : 'text-green-700'}`
                : 'sr-only'
            }
          >
            {statusMsg ?? ''}
          </p>

          <div className={`pt-4 border-t flex flex-wrap items-center justify-between gap-2 ${t.dividerClass}`}>
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={!validation.ok}
                onClick={handleSave}
                className={`px-4 py-1.5 text-xs font-bold border rounded-none cursor-pointer transition-colors whitespace-nowrap disabled:cursor-not-allowed ${t.primaryBtn}`}
              >
                {tr.btn_save_default}
              </button>
              <button
                type="button"
                onClick={handleReset}
                className={`px-4 py-1.5 text-xs border rounded-none cursor-pointer transition-colors whitespace-nowrap ${t.secondaryBtn}`}
              >
                {tr.btn_reset_defaults}
              </button>
            </div>
            <button
              type="button"
              onClick={closeModal}
              className={`px-4 py-1.5 text-xs border rounded-none cursor-pointer transition-colors whitespace-nowrap ${t.secondaryBtn}`}
            >
              {tr.btn_close}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
