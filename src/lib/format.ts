const UNITS = ["Byte", "KB", "MB", "GB", "TB"];

/** A size the way Windows Explorer counts it (steps of 1024), in German:
 *  "512 Byte", "4,2 MB". */
export function formatBytes(bytes: number): string {
  let value = Math.max(0, bytes);
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1;
  const number = value.toLocaleString("de-DE", {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
  // A no-break space: the unit never wraps away from its number.
  return `${number}\u00a0${UNITS[unit]}`;
}

/** An RFC 3339 time as local date and time, "14.12.2026, 09:41"; null when
 *  it does not parse. */
export function formatDateTime(iso: string | null): string | null {
  if (!iso) return null;
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return null;
  return date.toLocaleString("de-DE", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}
