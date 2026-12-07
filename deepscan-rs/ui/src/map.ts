// Carte 2D à l'échelle réelle : zoom, déplacement, isolignes, zone de statistiques et coupe.
import type { Extent, Rect, ScanInfo, ViewData, ViewSettings } from "./api";
import { niceTicks, onResize, prepare } from "./charts";
import { num, short, t } from "./i18n";

const MARGIN = { left: 62, right: 12, top: 10, bottom: 40 };
const HANDLE = 8;
const DOUBLE_CLICK = { ms: 500, px: 6 };

export type CutAxis = "scan" | "index" | null;

export interface GridData {
  values: Float64Array;
  saturated: Uint8Array | null;
}

type Drag =
  | { kind: "pan"; x: number; y: number }
  | { kind: "cut" }
  | { kind: "move"; scan: number; index: number; start: Rect }
  | { kind: "resize"; anchorScan: number; anchorIndex: number };

export class MapView {
  private scan: ScanInfo | null = null;
  private settings: ViewSettings | null = null;
  private data: ViewData | null = null;
  private grid: GridData | null = null;
  private bitmap = document.createElement("canvas");
  private center = { scan: 0, index: 0 };
  private scale = 1; // pixels CSS par mm, identique sur les deux axes
  private drag: Drag | null = null;
  /** Cellule désignée par double-clic, dont la position et la mesure restent affichées. */
  private marker: [number, number] | null = null;
  private rightClick = { time: -Infinity, x: 0, y: 0 };

  region: Rect | null = null;
  cutAxis: CutAxis = null;
  cutPosition = 0;

  onHover: (text: string) => void = () => {};
  onRegion: (region: Rect | null) => void = () => {};
  onCut: () => void = () => {};

  constructor(private canvas: HTMLCanvasElement) {
    canvas.addEventListener("wheel", (event) => this.wheel(event), { passive: false });
    canvas.addEventListener("pointerdown", (event) => this.pointerDown(event));
    canvas.addEventListener("pointermove", (event) => this.pointerMove(event));
    canvas.addEventListener("pointerup", () => this.pointerUp());
    canvas.addEventListener("pointercancel", () => this.pointerUp());
    // Le bouton droit n'émet pas « dblclick » : il est reconnu dans pointerDown.
    canvas.addEventListener("dblclick", (event) => this.mark(event));
    canvas.addEventListener("contextmenu", (event) => event.preventDefault());
    window.addEventListener("keydown", (event) => {
      if (event.key !== "Escape" || !this.marker) return;
      this.marker = null;
      this.draw();
    });
    onResize(canvas, () => this.draw());
  }

  setData(
    scan: ScanInfo,
    settings: ViewSettings,
    data: ViewData,
    pixels: ArrayBuffer,
    grid: GridData,
    newFile: boolean,
  ): void {
    const cropChanged = this.settings?.crop_to_measured !== settings.crop_to_measured;
    [this.scan, this.settings, this.data, this.grid] = [scan, settings, data, grid];
    this.bitmap.width = scan.scan.length;
    this.bitmap.height = scan.index.length;
    const image = new ImageData(new Uint8ClampedArray(pixels), scan.scan.length, scan.index.length);
    this.bitmap.getContext("2d")!.putImageData(image, 0, 0);
    if (newFile) {
      this.region = null;
      this.cutAxis = null;
      this.marker = null;
    }
    if (newFile || cropChanged) this.fit();
    else this.draw();
  }

  private extent(): Extent {
    const s = this.scan!;
    return [
      s.scan[0] - s.scan_step / 2,
      s.scan[s.scan.length - 1] + s.scan_step / 2,
      s.index[0] - s.index_step / 2,
      s.index[s.index.length - 1] + s.index_step / 2,
    ];
  }

  private plot() {
    return {
      width: Math.max(this.canvas.clientWidth - MARGIN.left - MARGIN.right, 10),
      height: Math.max(this.canvas.clientHeight - MARGIN.top - MARGIN.bottom, 10),
    };
  }

  private toScreen(scan: number, index: number): [number, number] {
    const { width, height } = this.plot();
    return [
      MARGIN.left + width / 2 + (scan - this.center.scan) * this.scale,
      MARGIN.top + height / 2 - (index - this.center.index) * this.scale,
    ];
  }

  private toData(x: number, y: number): [number, number] {
    const { width, height } = this.plot();
    return [
      this.center.scan + (x - MARGIN.left - width / 2) / this.scale,
      this.center.index - (y - MARGIN.top - height / 2) / this.scale,
    ];
  }

  fit(): void {
    if (!this.data) return;
    const [x0, x1, y0, y1] = this.data.extent;
    const { width, height } = this.plot();
    this.scale = 0.96 * Math.min(width / (x1 - x0), height / (y1 - y0));
    this.center = { scan: (x0 + x1) / 2, index: (y0 + y1) / 2 };
    this.draw();
  }

  toggleRegion(enabled: boolean): void {
    if (enabled && this.scan) {
      const [x0, x1, y0, y1] = this.extent();
      const w = (x1 - x0) / 3, v = (y1 - y0) / 3;
      this.region = { scan_min: x0 + w, scan_max: x1 - w, index_min: y0 + v, index_max: y1 - v };
    } else {
      this.region = null;
    }
    this.draw();
    this.onRegion(this.region);
  }

  setCutAxis(axis: CutAxis): void {
    this.cutAxis = axis;
    if (axis && this.scan) {
      const [x0, x1, y0, y1] = this.extent();
      this.cutPosition = axis === "scan" ? (y0 + y1) / 2 : (x0 + x1) / 2;
    }
    this.draw();
    this.onCut();
  }

  draw(): void {
    if (this.canvas.clientWidth === 0) return;
    const [context, , fullHeight] = prepare(this.canvas);
    if (!this.data || !this.scan) return;
    const { width, height } = this.plot();
    const [x0, x1, y0, y1] = this.extent();
    context.save();
    context.beginPath();
    context.rect(MARGIN.left, MARGIN.top, width, height);
    context.clip();

    // La ligne 0 de l'image (Index le plus bas) est dessinée en bas.
    const [left, top] = this.toScreen(x0, y1);
    context.imageSmoothingEnabled = false;
    context.save();
    context.translate(left, top + (y1 - y0) * this.scale);
    context.scale(1, -1);
    context.drawImage(this.bitmap, 0, 0, (x1 - x0) * this.scale, (y1 - y0) * this.scale);
    context.restore();

    context.lineWidth = 1;
    context.strokeStyle = "#000";
    for (const isoline of this.data.isolines) {
      context.beginPath();
      for (const path of isoline.paths) {
        path.forEach(([x, y], i) => {
          const [sx, sy] = this.toScreen(x, y);
          if (i === 0) context.moveTo(sx, sy);
          else context.lineTo(sx, sy);
        });
      }
      context.stroke();
    }
    context.textAlign = "center";
    for (const isoline of this.data.isolines) {
      const longest = isoline.paths.reduce((a, b) => (b.length > a.length ? b : a));
      const [x, y] = this.toScreen(...longest[Math.floor(longest.length / 2)]);
      const text = num(isoline.level);
      const half = context.measureText(text).width / 2 + 3;
      context.fillStyle = "rgba(255,255,255,0.85)";
      context.fillRect(x - half, y - 8, 2 * half, 15);
      context.fillStyle = "#000";
      context.fillText(text, x, y + 4);
    }

    if (this.cutAxis) {
      context.lineWidth = 2;
      context.beginPath();
      if (this.cutAxis === "scan") {
        const y = this.toScreen(0, this.cutPosition)[1];
        context.moveTo(MARGIN.left, y);
        context.lineTo(MARGIN.left + width, y);
      } else {
        const x = this.toScreen(this.cutPosition, 0)[0];
        context.moveTo(x, MARGIN.top);
        context.lineTo(x, MARGIN.top + height);
      }
      context.stroke();
    }
    if (this.region) {
      const [ax, ay] = this.toScreen(this.region.scan_min, this.region.index_max);
      const [bx, by] = this.toScreen(this.region.scan_max, this.region.index_min);
      context.lineWidth = 2;
      context.setLineDash([6, 4]);
      context.strokeRect(ax, ay, bx - ax, by - ay);
      context.setLineDash([]);
      for (const [x, y] of [[ax, ay], [bx, ay], [ax, by], [bx, by]]) {
        context.fillStyle = "#fff";
        context.fillRect(x - 4, y - 4, 8, 8);
        context.strokeRect(x - 4, y - 4, 8, 8);
      }
    }
    this.drawCrosshair(context);
    context.restore();

    context.strokeStyle = context.fillStyle = "#000";
    context.lineWidth = 1;
    context.strokeRect(MARGIN.left, MARGIN.top, width, height);
    const [low, high] = this.toData(MARGIN.left, MARGIN.top + height);
    const [right, upper] = this.toData(MARGIN.left + width, MARGIN.top);
    context.textAlign = "center";
    for (const value of niceTicks(low, right, width / 80)) {
      const x = this.toScreen(value, 0)[0];
      context.fillRect(x, MARGIN.top + height, 1, 4);
      context.fillText(short(value), x, MARGIN.top + height + 16);
    }
    context.fillText(t("map.axisScan"), MARGIN.left + width / 2, fullHeight - 7);
    context.textAlign = "right";
    for (const value of niceTicks(high, upper, height / 50)) {
      const y = this.toScreen(0, value)[1];
      context.fillRect(MARGIN.left - 4, y, 4, 1);
      context.fillText(short(value), MARGIN.left - 7, y + 4);
    }
    context.save();
    context.translate(12, MARGIN.top + height / 2);
    context.rotate(-Math.PI / 2);
    context.textAlign = "center";
    context.fillText(t("map.axisIndex"), 0, 0);
    context.restore();
    this.drawMarkerPositions(context);
  }

  /** Position à l'écran du centre de la cellule désignée. */
  private markerPoint(): [number, number] | null {
    if (!this.marker || !this.scan) return null;
    const [row, col] = this.marker;
    return this.toScreen(this.scan.scan[col], this.scan.index[row]);
  }

  /** Réticule en pointillés et mesure de la cellule désignée. */
  private drawCrosshair(context: CanvasRenderingContext2D): void {
    const point = this.markerPoint();
    if (!point) return;
    const [x, y] = point;
    const { width, height } = this.plot();
    const [row, col] = this.marker!;
    const value = this.grid!.values[row * this.scan!.scan.length + col];
    const depth = this.scan!.quantity === "depth" || this.scan!.quantity === "thickness";
    const text = Number.isFinite(value)
      ? t(depth ? "map.markerDepth" : "map.markerValue", { value: num(value), unit: this.scan!.unit })
      : t("map.noData");
    context.save();
    context.strokeStyle = "#000";
    context.lineWidth = 1;
    context.setLineDash([3, 3]);
    context.beginPath();
    context.moveTo(MARGIN.left, y);
    context.lineTo(MARGIN.left + width, y);
    context.moveTo(x, MARGIN.top);
    context.lineTo(x, MARGIN.top + height);
    context.stroke();
    context.setLineDash([]);
    context.lineWidth = 3;
    context.beginPath();
    context.moveTo(x - 8, y);
    context.lineTo(x + 8, y);
    context.moveTo(x, y - 8);
    context.lineTo(x, y + 8);
    context.stroke();
    // L'étiquette passe de l'autre côté du réticule près du bord droit ou du bord haut.
    context.font = "bold 13px sans-serif";
    const box = context.measureText(text).width + 8;
    const left = x + 8 + box > MARGIN.left + width ? x - 8 - box : x + 8;
    const top = y - 28 < MARGIN.top ? y + 8 : y - 28;
    this.tag(context, text, left, top, box);
    context.restore();
  }

  /** Positions Scan et Index de la cellule désignée, reportées sur les axes. */
  private drawMarkerPositions(context: CanvasRenderingContext2D): void {
    const point = this.markerPoint();
    if (!point) return;
    const [x, y] = point;
    const { width, height } = this.plot();
    const [row, col] = this.marker!;
    context.save();
    context.font = "bold 12px sans-serif";
    if (x >= MARGIN.left && x <= MARGIN.left + width) {
      const text = `${num(this.scan!.scan[col])} mm`;
      const box = context.measureText(text).width + 8;
      this.tag(context, text, x - box / 2, MARGIN.top + height + 3, box);
    }
    if (y >= MARGIN.top && y <= MARGIN.top + height) {
      const text = `${num(this.scan!.index[row])} mm`;
      const box = context.measureText(text).width + 8;
      this.tag(context, text, Math.max(MARGIN.left - 3 - box, 0), y - 10, box);
    }
    context.restore();
  }

  private tag(context: CanvasRenderingContext2D, text: string, left: number, top: number, width: number): void {
    context.fillStyle = "#fff";
    context.fillRect(left, top, width, 20);
    context.lineWidth = 1;
    context.strokeStyle = context.fillStyle = "#000";
    context.strokeRect(left, top, width, 20);
    context.textAlign = "center";
    context.textBaseline = "middle";
    context.fillText(text, left + width / 2, top + 10);
  }

  /** Désigne la cellule sous la souris ; hors de la carte, efface le repère. */
  private mark(event: MouseEvent): void {
    if (!this.data) return;
    const { width, height } = this.plot();
    const { offsetX: x, offsetY: y } = event;
    const inPlot = x >= MARGIN.left && x <= MARGIN.left + width && y >= MARGIN.top && y <= MARGIN.top + height;
    this.marker = inPlot ? this.cell(...this.toData(x, y)) : null;
    this.draw();
  }

  /** Cellule (ligne, colonne) contenant le point, ou null hors carte. */
  cell(scanMm: number, indexMm: number): [number, number] | null {
    const s = this.scan;
    if (!s) return null;
    const [x0, x1, y0, y1] = this.extent();
    if (scanMm < x0 || scanMm > x1 || indexMm < y0 || indexMm > y1) return null;
    const clamp = (v: number, n: number) => Math.min(Math.max(Math.floor(v), 0), n - 1);
    return [clamp((indexMm - y0) / s.index_step, s.index.length), clamp((scanMm - x0) / s.scan_step, s.scan.length)];
  }

  /** Lecture au survol : position, valeur et état de la cellule. */
  describe(scanMm: number, indexMm: number): string {
    const found = this.cell(scanMm, indexMm);
    const { scan, settings, grid, data } = this;
    if (!found || !scan || !settings || !grid || !data) return "";
    const [row, col] = found;
    const at = row * scan.scan.length + col;
    const value = grid.values[at];
    let text = t("map.hover", { scan: num(scan.scan[col]), index: num(scan.index[row]) });
    if (!Number.isFinite(value)) return text + t("map.noData");
    text += `${num(value)} ${scan.unit}`;
    if (data.is_loss && settings.nominal_thickness) {
      const loss = ((settings.nominal_thickness - value) / settings.nominal_thickness) * 100;
      text += t("map.lossValue", { value: num(loss, 1) });
    }
    const states: string[] = [];
    if (grid.saturated?.[at]) states.push(t("map.saturated"));
    // Même règle que le cœur : le seuil le plus sévère l'emporte, « au-dessus » d'abord.
    const above = settings.thresholds.filter((th) => th.direction === "above" && value > th.value);
    const below = settings.thresholds.filter((th) => th.direction === "below" && value < th.value);
    if (above.length) {
      states.push(t("map.aboveState", { value: num(Math.max(...above.map((th) => th.value))) }));
    } else if (below.length) {
      states.push(t("map.belowState", { value: num(Math.min(...below.map((th) => th.value))) }));
    }
    return `${text} · ${states.join(", ") || t("map.measuredState")}`;
  }

  private wheel(event: WheelEvent): void {
    event.preventDefault();
    if (!this.data) return;
    const before = this.toData(event.offsetX, event.offsetY);
    this.scale = Math.min(Math.max(this.scale * Math.exp(-event.deltaY * 0.0015), 0.01), 2000);
    const after = this.toData(event.offsetX, event.offsetY);
    this.center.scan += before[0] - after[0];
    this.center.index += before[1] - after[1];
    this.draw();
  }

  private pointerDown(event: PointerEvent): void {
    if (!this.data) return;
    if (event.button === 2) {
      const last = this.rightClick;
      const double = event.timeStamp - last.time <= DOUBLE_CLICK.ms
        && Math.hypot(event.offsetX - last.x, event.offsetY - last.y) <= DOUBLE_CLICK.px;
      this.rightClick = { time: double ? -Infinity : event.timeStamp, x: event.offsetX, y: event.offsetY };
      if (double) this.mark(event);
    }
    if (event.button !== 0) return;
    this.canvas.setPointerCapture(event.pointerId);
    const { offsetX: x, offsetY: y } = event;
    const [scan, index] = this.toData(x, y);
    const r = this.region;
    if (r) {
      for (const [cs, ci, as, ai] of [
        [r.scan_min, r.index_min, r.scan_max, r.index_max],
        [r.scan_max, r.index_min, r.scan_min, r.index_max],
        [r.scan_min, r.index_max, r.scan_max, r.index_min],
        [r.scan_max, r.index_max, r.scan_min, r.index_min],
      ]) {
        const [sx, sy] = this.toScreen(cs, ci);
        if (Math.hypot(x - sx, y - sy) <= HANDLE) {
          this.drag = { kind: "resize", anchorScan: as, anchorIndex: ai };
          return;
        }
      }
    }
    if (this.cutAxis) {
      const [sx, sy] = this.toScreen(this.cutPosition, this.cutPosition);
      if (Math.abs(this.cutAxis === "scan" ? y - sy : x - sx) <= HANDLE) {
        this.drag = { kind: "cut" };
        return;
      }
    }
    if (r && scan >= r.scan_min && scan <= r.scan_max && index >= r.index_min && index <= r.index_max) {
      this.drag = { kind: "move", scan, index, start: { ...r } };
      return;
    }
    this.drag = { kind: "pan", x, y };
  }

  private pointerMove(event: PointerEvent): void {
    if (!this.data) return;
    const [scan, index] = this.toData(event.offsetX, event.offsetY);
    this.onHover(this.describe(scan, index));
    const drag = this.drag;
    if (!drag) return;
    if (drag.kind === "pan") {
      this.center.scan -= (event.offsetX - drag.x) / this.scale;
      this.center.index += (event.offsetY - drag.y) / this.scale;
      this.drag = { kind: "pan", x: event.offsetX, y: event.offsetY };
    } else if (drag.kind === "cut") {
      this.cutPosition = this.cutAxis === "scan" ? index : scan;
      this.onCut();
    } else if (drag.kind === "move") {
      const ds = scan - drag.scan, di = index - drag.index;
      this.region = {
        scan_min: drag.start.scan_min + ds,
        scan_max: drag.start.scan_max + ds,
        index_min: drag.start.index_min + di,
        index_max: drag.start.index_max + di,
      };
    } else {
      this.region = {
        scan_min: Math.min(scan, drag.anchorScan),
        scan_max: Math.max(scan, drag.anchorScan),
        index_min: Math.min(index, drag.anchorIndex),
        index_max: Math.max(index, drag.anchorIndex),
      };
    }
    this.draw();
  }

  private pointerUp(): void {
    if (this.drag?.kind === "move" || this.drag?.kind === "resize") this.onRegion(this.region);
    this.drag = null;
  }
}
