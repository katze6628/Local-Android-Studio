export function bytes(n: number): string {
  if (!n) return "0 B";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  let v = n;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(v >= 10 || i === 0 ? 0 : 1)} ${u[i]}`;
}

export function duration(ms: number): string {
  if (!ms) return "—";
  const s = Math.round(ms / 1000);
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  return `${m} min ${s % 60} s`;
}

export function when(iso?: string | null): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (isNaN(d.getTime())) return iso;
  const diff = (Date.now() - d.getTime()) / 1000;
  if (diff < 60) return "just now";
  if (diff < 3600) return `${Math.floor(diff / 60)} min ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} h ago`;
  return d.toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
}

export const ANDROID_VERSIONS: [number, string][] = [
  [21, "5.0 Lollipop"], [23, "6.0 Marshmallow"], [24, "7.0 Nougat"], [26, "8.0 Oreo"], [28, "9 Pie"],
  [29, "10"], [30, "11"], [31, "12"], [33, "13"], [34, "14"], [35, "15"],
];

export function androidName(api: number): string {
  const f = ANDROID_VERSIONS.find(([a]) => a === api);
  return f ? `Android ${f[1]} (API ${api})` : `API ${api}`;
}

export function slugPackage(name: string): string {
  const id = name.toLowerCase().replace(/[^a-z0-9]+/g, "").replace(/^[0-9]+/, "") || "myapp";
  return `com.example.${id}`;
}
