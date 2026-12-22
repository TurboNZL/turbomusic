/** Release versions are `2026.12.146`: compare part by part as numbers. */
export function isNewer(latest: string, installed: string): boolean {
  const n = (v: string) => v.replace(/^v/, '').split(/[.+-]/).map((x) => Number.parseInt(x, 10) || 0);
  const a = n(latest), b = n(installed);
  for (let i = 0; i < Math.max(a.length, b.length); i++) { const d = (a[i] ?? 0) - (b[i] ?? 0); if (d) return d > 0; }
  return false;
}
