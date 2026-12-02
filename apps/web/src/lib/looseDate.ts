const MONTHS = ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'];
const pad = (n: number) => String(n).padStart(2, '0');

/**
 * Reads a date typed or pasted in almost any common form and returns it as YYYY-MM-DD (or YYYY-MM / YYYY when that is all it says):
 * "February 14, 2012", "14 Feb 2012", "14th of February 2012", "2012-02-14", "2012/2/14", "14.02.2012", "Feb 2012", "2012".
 * A numeric day/month pair like 03/04/2012 is read month-first only when the day cannot be the month (13+ means day-first); otherwise
 * it is ambiguous and null comes back rather than a guess. Pure; tested.
 */
export function parseLooseDate(text: string): string | null {
  const t = text.trim().toLowerCase().replace(/(\d)(st|nd|rd|th)\b/g, '$1').replace(/\bof\b/g, ' ').replace(/[,]/g, ' ').replace(/\s+/g, ' ');
  if (!t) return null;
  const valid = (y: number, m: number, d: number) => y >= 1000 && y <= 2999 && m >= 1 && m <= 12 && d >= 1 && d <= new Date(Date.UTC(y, m, 0)).getUTCDate();
  let m: RegExpMatchArray | null;
  if ((m = t.match(/^(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})$/))) return valid(+m[1], +m[2], +m[3]) ? `${m[1]}-${pad(+m[2])}-${pad(+m[3])}` : null;
  if ((m = t.match(/^(\d{4})[-/.](\d{1,2})$/))) return +m[2] >= 1 && +m[2] <= 12 ? `${m[1]}-${pad(+m[2])}` : null;
  if ((m = t.match(/^(\d{4})$/))) return m[1];
  const mon = (s: string) => MONTHS.indexOf(s.slice(0, 3));
  if ((m = t.match(/^([a-z]{3,9})\.? (\d{1,2}) (\d{4})$/)) && mon(m[1]) >= 0) return valid(+m[3], mon(m[1]) + 1, +m[2]) ? `${m[3]}-${pad(mon(m[1]) + 1)}-${pad(+m[2])}` : null;
  if ((m = t.match(/^(\d{1,2}) ([a-z]{3,9})\.? (\d{4})$/)) && mon(m[2]) >= 0) return valid(+m[3], mon(m[2]) + 1, +m[1]) ? `${m[3]}-${pad(mon(m[2]) + 1)}-${pad(+m[1])}` : null;
  if ((m = t.match(/^([a-z]{3,9})\.? (\d{4})$/)) && mon(m[1]) >= 0) return `${m[2]}-${pad(mon(m[1]) + 1)}`;
  if ((m = t.match(/^(\d{1,2})[/.-](\d{1,2})[/.-](\d{4})$/))) {
    const a = +m[1], b = +m[2], y = +m[3];
    if (a > 12 && valid(y, b, a)) return `${y}-${pad(b)}-${pad(a)}`;
    if (b > 12 && valid(y, a, b)) return `${y}-${pad(a)}-${pad(b)}`;
    if (a === b && valid(y, a, b)) return `${y}-${pad(a)}-${pad(b)}`;
    return null;
  }
  return null;
}
