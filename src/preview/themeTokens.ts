export interface EInkTokens {
  isDark: boolean;
  frameClass: string;
  panelBorder: string;
  dividerClass: string;
  dropZoneBorder: string;
  mutedClass: string;
  inputClass: string;
  secondaryBtn: string;
  primaryBtn: string;
  hoverRow: string;
}

/** Shared monochrome E-Ink Tailwind tokens matching Nuflow and Nufolio src/app/theme.rs. */
export function getEInkTokens(isDark: boolean): EInkTokens {
  return {
    isDark,
    frameClass: isDark
      ? 'bg-black text-white border-white'
      : 'bg-white text-black border-black',
    panelBorder: isDark ? 'border-white' : 'border-black',
    dividerClass: isDark ? 'border-white/25' : 'border-black/20',
    dropZoneBorder: isDark ? 'border-white/55' : 'border-black/55',
    mutedClass: isDark ? 'text-neutral-300' : 'text-neutral-600',
    inputClass: isDark
      ? 'bg-black text-white border-white eink-focus'
      : 'bg-white text-black border-black eink-focus',
    secondaryBtn: isDark
      ? 'bg-black text-white border-white hover:bg-[#262626] active:translate-y-px active:opacity-85 disabled:active:translate-y-0 disabled:active:opacity-100 disabled:text-neutral-400 disabled:border-neutral-600 eink-focus'
      : 'bg-white text-black border-black hover:bg-[#e8e8e8] active:translate-y-px active:opacity-85 disabled:active:translate-y-0 disabled:active:opacity-100 disabled:text-neutral-600 disabled:border-neutral-400 eink-focus',
    primaryBtn: isDark
      ? 'bg-white text-black border-white hover:bg-neutral-200 active:translate-y-px active:opacity-85 disabled:active:translate-y-0 disabled:active:opacity-100 disabled:bg-neutral-800 disabled:text-neutral-300 disabled:border-neutral-600 eink-focus'
      : 'bg-black text-white border-black hover:bg-neutral-800 active:translate-y-px active:opacity-85 disabled:active:translate-y-0 disabled:active:opacity-100 disabled:bg-neutral-200 disabled:text-neutral-600 disabled:border-neutral-400 eink-focus',
    hoverRow: isDark ? 'hover:bg-[#1a1a1a]' : 'hover:bg-[#f2f2f2]',
  };
}
