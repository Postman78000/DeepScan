// Textes de l'interface, externalisés pour une traduction future.
import fr from "./locales/fr.json";

export type MessageId = keyof typeof fr;

export function t(id: MessageId, values: Record<string, string | number> = {}): string {
  return fr[id].replace(/\{(\w+)\}/g, (whole, name: string) =>
    name in values ? String(values[name]) : whole,
  );
}

/** Nombre à la française ; tiret si absent. */
export function num(value: number | null | undefined, digits = 2): string {
  if (value === null || value === undefined || Number.isNaN(value)) return "—";
  return value.toFixed(digits).replace(".", ",");
}

/** Écriture courte, sans zéros superflus. */
export function short(value: number): string {
  return String(Number(value.toPrecision(6))).replace(".", ",");
}

export function parseNumber(text: string): number | null {
  const cleaned = text.trim().replace(",", ".");
  if (cleaned === "") return null;
  const value = Number(cleaned);
  return Number.isFinite(value) ? value : null;
}
