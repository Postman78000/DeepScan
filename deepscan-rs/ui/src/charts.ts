// Petits graphiques sur canvas : légende, histogramme et coupe.
import type { Statistics } from "./api";
import { num, short, t } from "./i18n";

/** Observe la taille d'un élément. Le redessin attend l'image suivante : le faire pendant la
 *  notification modifierait la mise en page en cours (« ResizeObserver loop »). */
export function onResize(element: Element, redraw: () => void): void {
  let pending = 0;
  new ResizeObserver(() => {
    cancelAnimationFrame(pending);
    pending = requestAnimationFrame(redraw);
  }).observe(element);
}

/** Prépare un canvas à la densité de l'écran ; retourne sa taille en pixels CSS. */
export function prepare(canvas: HTMLCanvasElement): [CanvasRenderingContext2D, number, number] {
  const ratio = window.devicePixelRatio || 1;
  const width = Math.max(canvas.clientWidth, 1);
  const height = Math.max(canvas.clientHeight, 1);
  canvas.width = Math.round(width * ratio);
  canvas.height = Math.round(height * ratio);
  const context = canvas.getContext("2d")!;
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.fillStyle = "#fff";
  context.fillRect(0, 0, width, height);
  context.font = "11px system-ui, sans-serif";
  context.fillStyle = context.strokeStyle = "#000";
  context.lineWidth = 1;
  return [context, width, height];
}

export function niceTicks(low: number, high: number, target: number): number[] {
  if (!(high > low)) return [low];
  const raw = (high - low) / Math.max(target, 1);
  const magnitude = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * magnitude).find((s) => s >= raw)!;
  const ticks: number[] = [];
  for (let k = Math.ceil(low / step - 1e-9); k * step <= high + step * 1e-9; k++) {
    ticks.push(k * step + 0);
  }
  return ticks;
}

export function drawLegend(
  canvas: HTMLCanvasElement,
  palette: [number, number, number][],
  low: number,
  high: number,
  title: string,
  entries: [string, string][],
): void {
  const [context, width, height] = prepare(canvas);
  context.font = "bold 11px system-ui, sans-serif";
  const words = title.split(" ");
  const lines: string[] = [""];
  for (const word of words) {
    const candidate = `${lines[lines.length - 1]} ${word}`.trim();
    if (context.measureText(candidate).width > width - 10 && lines[lines.length - 1]) lines.push(word);
    else lines[lines.length - 1] = candidate;
  }
  lines.forEach((line, i) => context.fillText(line, 6, 14 + 13 * i));
  context.font = "11px system-ui, sans-serif";
  const top = 22 + 13 * lines.length;
  const bar = Math.max(height - top - 14 - 18 * entries.length, 20);
  const step = bar / 256;
  palette.forEach(([r, g, b], i) => {
    context.fillStyle = `rgb(${r},${g},${b})`;
    context.fillRect(8, top + bar - (i + 1) * step, 18, step + 0.6);
  });
  context.strokeRect(8, top, 18, bar);
  context.fillStyle = "#000";
  for (let i = 0; i <= 6; i++) {
    const y = top + bar * (1 - i / 6);
    context.fillRect(26, y, 4, 1);
    context.fillText(num(low + ((high - low) * i) / 6), 34, y + 4);
  }
  entries.forEach(([color, text], i) => {
    const y = top + bar + 12 + 18 * i;
    context.fillStyle = color;
    context.fillRect(8, y, 12, 12);
    context.strokeRect(8, y, 12, 12);
    context.fillStyle = "#000";
    context.fillText(text, 26, y + 10);
  });
}

interface Frame {
  x: (value: number) => number;
  y: (value: number) => number;
}

function axes(
  context: CanvasRenderingContext2D,
  width: number,
  height: number,
  [x0, x1]: [number, number],
  [y0, y1]: [number, number],
  xLabel: string,
  yLabel: string,
  invertY = false,
): Frame {
  const left = 62, right = 12, top = 10, bottom = 36;
  const w = width - left - right, h = height - top - bottom;
  const x = (v: number) => left + ((v - x0) / (x1 - x0)) * w;
  const y = (v: number) => {
    const f = (v - y0) / (y1 - y0);
    return top + (invertY ? f : 1 - f) * h;
  };
  context.beginPath();
  context.moveTo(left, top);
  context.lineTo(left, top + h);
  context.lineTo(left + w, top + h);
  context.stroke();
  context.textAlign = "center";
  for (const v of niceTicks(x0, x1, Math.max(2, w / 80))) {
    context.fillRect(x(v), top + h, 1, 4);
    context.fillText(short(v), x(v), top + h + 15);
  }
  context.fillText(xLabel, left + w / 2, height - 5);
  context.textAlign = "right";
  for (const v of niceTicks(y0, y1, Math.max(2, h / 30))) {
    context.fillRect(left - 4, y(v), 4, 1);
    context.fillText(short(v), left - 7, y(v) + 4);
  }
  context.save();
  context.translate(11, top + h / 2);
  context.rotate(-Math.PI / 2);
  context.textAlign = "center";
  context.fillText(yLabel, 0, 0);
  context.restore();
  context.textAlign = "left";
  return { x, y };
}

export function drawHistogram(canvas: HTMLCanvasElement, stats: Statistics | null): void {
  const [context, width, height] = prepare(canvas);
  if (!stats || stats.histogram_counts.length === 0) return;
  const edges = stats.histogram_edges;
  const peak = Math.max(...stats.histogram_counts, 1);
  const frame = axes(context, width, height, [edges[0], edges[edges.length - 1]], [0, peak],
    t("stats.axisValue", { unit: stats.unit }), t("stats.cells"));
  context.fillStyle = "#4a78b5";
  stats.histogram_counts.forEach((count, i) => {
    const x = frame.x(edges[i]);
    context.fillRect(x, frame.y(count), Math.max(frame.x(edges[i + 1]) - x - 1, 1), frame.y(0) - frame.y(count));
  });
  context.setLineDash([5, 3]);
  context.lineWidth = 2;
  for (const threshold of stats.thresholds) {
    if (threshold.value < edges[0] || threshold.value > edges[edges.length - 1]) continue;
    context.strokeStyle = threshold.color;
    context.beginPath();
    context.moveTo(frame.x(threshold.value), frame.y(0));
    context.lineTo(frame.x(threshold.value), frame.y(peak));
    context.stroke();
  }
  context.setLineDash([]);
}

export function drawCut(
  canvas: HTMLCanvasElement,
  positions: number[],
  values: number[],
  xLabel: string,
  yLabel: string,
  invert: boolean,
): void {
  const [context, width, height] = prepare(canvas);
  const finite = values.filter(Number.isFinite);
  if (finite.length === 0) return;
  let low = finite.reduce((a, b) => Math.min(a, b));
  let high = finite.reduce((a, b) => Math.max(a, b));
  if (low === high) [low, high] = [low - 0.5, high + 0.5];
  const end = positions.length > 1 ? positions[positions.length - 1] : positions[0] + 1;
  const frame = axes(context, width, height, [positions[0], end], [low, high], xLabel, yLabel, invert);
  context.strokeStyle = "#1f4e8c";
  context.lineWidth = 1.5;
  context.beginPath();
  let drawing = false;
  values.forEach((value, i) => {
    if (!Number.isFinite(value)) {
      drawing = false;
      return;
    }
    if (drawing) context.lineTo(frame.x(positions[i]), frame.y(value));
    else context.moveTo(frame.x(positions[i]), frame.y(value));
    drawing = true;
  });
  context.stroke();
}
