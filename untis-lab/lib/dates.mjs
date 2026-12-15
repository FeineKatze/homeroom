const pad = (n) => String(n).padStart(2, "0");
/** The Monday of the week that has `date` (a Date), as YYYY-MM-DD. */
export function monday(date) {
  const d = new Date(date.getFullYear(), date.getMonth(), date.getDate() - ((date.getDay() + 6) % 7));
  return iso(d);
}
export const iso = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
export const plusDays = (isoDate, n) => {
  const [y, m, d] = isoDate.split("-").map(Number);
  return iso(new Date(y, m - 1, d + n));
};
export const compact = (isoDate) => isoDate.replaceAll("-", "");
