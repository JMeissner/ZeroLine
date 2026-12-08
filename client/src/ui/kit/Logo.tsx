/** ZeroLine's mark: two slanted ridges with a lower peak between them, in the current color. */
export function Logo({ height = 16 }: { height?: number }) {
  return (
    <svg className="logo" width={Math.round((height * 53) / 34)} height={height} viewBox="0 0 53 34" fill="currentColor" aria-hidden="true">
      <path d="M18.5 0 L24 8 L10 34 L0 34 Z M34 0 L53 34 L43.5 34 L29 8 Z M26.5 15 L38 34 L16 34 Z" />
    </svg>
  );
}
