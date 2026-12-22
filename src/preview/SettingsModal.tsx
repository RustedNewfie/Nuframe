import { useState } from 'react';
import { ChevronDown, Image as ImageIcon, Languages, Moon, Sun, X } from 'lucide-react';
import { FlagIcon } from './FlagIcon';
import { LANGUAGES, getTranslations } from './i18n';
import { DEFAULT_PREFS, type NuframePrefs, validateDimensions } from './nuframeEngine';
import { getEInkTokens } from './themeTokens';

interface SettingsModalProps {
  open: boolean;
  prefs: NuframePrefs;
  onSave: (next: NuframePrefs) => void;
  onClose: () => void;
}

export function SettingsModal({ open, prefs, onSave, onClose }: SettingsModalProps) {
  const [draftWidth, setDraftWidth] = useState(String(prefs.maxWidth));
  const [draftHeight, setDraftHeight] = useState(String(prefs.maxHeight));
  const [draftLang, setDraftLang] = useState(prefs.language);
  const [draftTheme, setDraftTheme] = useState(prefs.theme);
  const [langMenuOpen, setLangMenuOpen] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  if (!open) return null;

  const isDark = draftTheme === 'dark';
  const t = getEInkTokens(isDark);
  const tr = getTranslations(draftLang);
  const validation = validateDimensions(draftWidth, draftHeight);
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
    setStatusMsg('Default settings saved persistently.');
  };

  const handleReset = () => {
    setDraftWidth(String(DEFAULT_PREFS.maxWidth));
    setDraftHeight(String(DEFAULT_PREFS.maxHeight));
    setDraftLang(DEFAULT_PREFS.language);
    setDraftTheme(DEFAULT_PREFS.theme);
    setStatusMsg('Defaults restored. Click Save defaults to persist.');
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/50 flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="nuframe-settings-title"
      onClick={() => {
        setLangMenuOpen(false);
        onClose();
      }}
    >
      <div
        className={`border-[1.5px] max-w-lg w-full rounded-none font-eink ${t.frameClass}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className={`px-5 py-3.5 border-b flex items-center justify-between ${t.dividerClass}`}>
          <h2 id="nuframe-settings-title" className="text-sm font-bold tracking-tight">
            {tr.settings_title}
          </h2>
          <button
            type="button"
            onClick={() => {
              setLangMenuOpen(false);
              onClose();
            }}
            aria-label={tr.btn_close}
            className={`p-1 border rounded-none cursor-pointer transition-colors ${t.secondaryBtn}`}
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
                value={draftWidth}
                onChange={(e) => {
                  setDraftWidth(e.target.value);
                  setStatusMsg(null);
                }}
                title={tr.tooltip_dimensions}
                className={`w-24 px-2.5 py-1.5 text-xs font-mono tabular-nums border rounded-none ${t.inputClass}`}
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
                value={draftHeight}
                onChange={(e) => {
                  setDraftHeight(e.target.value);
                  setStatusMsg(null);
                }}
                title={tr.tooltip_dimensions}
                className={`w-24 px-2.5 py-1.5 text-xs font-mono tabular-nums border rounded-none ${t.inputClass}`}
              />
              <span className={`text-xs font-mono ${t.mutedClass}`}>px</span>
            </div>
            {!validation.ok && (
              <p
                role="alert"
                className={`text-xs font-bold ${isDark ? 'text-red-400' : 'text-red-600'}`}
              >
                {validation.error}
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
              <span className="text-xs font-bold whitespace-nowrap">{tr.label_app_language}</span>
              <div className="relative">
                <button
                  type="button"
                  title={tr.tooltip_app_language}
                  onClick={() => setLangMenuOpen((v) => !v)}
                  className={`min-w-[230px] px-3 py-1.5 text-xs border rounded-none flex items-center justify-between gap-2 cursor-pointer transition-colors ${t.secondaryBtn}`}
                >
                  <span className="inline-flex items-center gap-2">
                    <FlagIcon code={currentLang.code} />
                    <span>{currentLang.nativeName}</span>
                  </span>
                  <ChevronDown className="w-3.5 h-3.5 shrink-0" />
                </button>
                {langMenuOpen && (
                  <div
                    role="listbox"
                    aria-label={tr.label_app_language}
                    className={`absolute left-0 top-full mt-1 w-[250px] max-h-[240px] overflow-y-auto border-[1.5px] z-20 ${t.frameClass}`}
                  >
                    {LANGUAGES.map((lang) => {
                      const selected = lang.code === draftLang;
                      return (
                        <button
                          key={lang.code}
                          type="button"
                          role="option"
                          aria-selected={selected}
                          onClick={() => {
                            setDraftLang(lang.code);
                            setLangMenuOpen(false);
                            setStatusMsg(null);
                          }}
                          className={`w-full px-3 py-1.5 text-xs text-left flex items-center gap-2 cursor-pointer transition-colors ${
                            selected
                              ? isDark
                                ? 'bg-white text-black font-bold'
                                : 'bg-black text-white font-bold'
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

          {statusMsg && (
            <p className={`text-xs font-bold ${isDark ? 'text-green-400' : 'text-green-700'}`}>
              {statusMsg}
            </p>
          )}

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
              onClick={() => {
                setLangMenuOpen(false);
                onClose();
              }}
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
