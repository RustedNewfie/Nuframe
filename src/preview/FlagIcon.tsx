export function FlagIcon({ code }: { code: string }) {
  return (
    <span
      aria-hidden="true"
      className="inline-flex items-center justify-center w-6 h-4 border border-current text-[9px] font-mono font-bold leading-none shrink-0"
    >
      {code.toUpperCase()}
    </span>
  );
}
