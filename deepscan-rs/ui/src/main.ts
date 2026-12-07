// Fenêtre principale : assemble le panneau, les vues et les commandes du cœur Rust.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  api, type ExportKind, type Opened, type Rect, type ReportInfo, type ScanInfo,
  type Startup, type Statistics, type ViewData, type ViewSettings,
} from "./api";
import { drawCut, drawHistogram, drawLegend, onResize } from "./charts";
import { exportDialog, message, prompt, reportDialog } from "./dialogs";
import { check, h, select, table } from "./dom";
import { num, short, t } from "./i18n";
import { MapView, type CutAxis, type GridData } from "./map";
import { Panel } from "./panel";
import "./style.css";
import { SurfacePage } from "./view3d/page";

interface Loaded {
  opened: Opened;
  scan: ScanInfo;
  grid: GridData;
}

const errors: string[] = [];

function tabs(names: string[], pages: HTMLElement[], onSelect: (i: number) => void = () => {}) {
  const buttons = names.map((name, i) => h("button", { type: "button", onclick: () => choose(i) }, name));
  const choose = (index: number) => {
    buttons.forEach((b, i) => b.classList.toggle("active", i === index));
    pages.forEach((p, i) => (p.hidden = i !== index));
    onSelect(index);
  };
  const element = h("section", { class: "tabs" }, h("nav", {}, ...buttons), ...pages);
  choose(0);
  return { element, choose, buttons };
}

class Application {
  private loaded: Loaded | null = null;
  private settings: ViewSettings | null = null; // dernier réglage accepté par le cœur
  private viewData: ViewData | null = null;
  private statisticsShown: Statistics | null = null;
  private generation = 0;
  private timer = 0;
  private surfaceDirty = true;
  private surfaceReset = true;
  private surfaceVisible = false;
  private report: ReportInfo = {
    title: t("report.defaultTitle"), report_number: "", operator: "", client: "", structure: "",
    reference: "", logo: null, observations: "", annotations: [], orientation: "landscape",
    include_3d: true, div_x: null, div_y: null, div_z: null,
  };

  private panel: Panel;
  private map: MapView;
  private status = h("span", { class: "status" }, t("app.dropHint"));
  private summary = h("span", { class: "summary" });
  private warning = h("span", { class: "warning" });
  private profile: HTMLSelectElement;
  private needsScan: HTMLButtonElement[] = [];
  private legend = h("canvas", { class: "legend" });
  private regionCheck: HTMLInputElement;
  private annotate: HTMLButtonElement;
  private cutSelect = select([["", t("map.noCut")], ["scan", t("map.cutScan")], ["index", t("map.cutIndex")]]);
  private surfacePage: SurfacePage;
  private statsScope = h("p", { class: "note" }, t("stats.whole"));
  private statsTable = h("div", { class: "scroll" });
  private histogram = h("canvas", { class: "chart" });
  private validation = h("div", { class: "scroll page" });
  private cutLabel = h("p", { class: "note" }, t("cut.hint"));
  private cutCanvas = h("canvas", { class: "chart" });
  private header = h("div", { class: "scroll page" });
  private viewTabs;
  private bottomTabs;

  constructor(private startup: Startup, root: HTMLElement) {
    this.panel = new Panel(startup.palettes);
    this.profile = select([["", t("app.autoProfile")], ...startup.profiles.map((p): [string, string] => [p.id, p.label])]);
    const button = (label: string, action: () => unknown, needsScan = true) => {
      const element = h("button", { type: "button", onclick: () => void this.safely(action), disabled: needsScan }, label);
      if (needsScan) this.needsScan.push(element);
      return element;
    };
    const toolbar = h("header", {},
      button(t("app.open"), () => this.openDialog(), false),
      h("label", { class: "inline" }, t("app.openProfile"), this.profile),
      h("span", { class: "separator" }),
      button(t("app.report"), () => this.makeReport()),
      button(t("app.export"), () => this.makeExport()),
      h("span", { class: "separator" }),
      button(t("app.presetLoad"), () => this.loadPreset()),
      button(t("app.presetSave"), () => this.savePreset()),
      button(t("app.reset"), () => this.reset()),
    );

    // Vue 2D
    const [regionLabel, regionCheck] = check(t("map.region"));
    this.regionCheck = regionCheck;
    this.annotate = h("button", { type: "button", disabled: true, onclick: () => void this.safely(() => this.addAnnotation()) }, t("map.annotate"));
    const mapCanvas = h("canvas", { class: "map" });
    this.map = new MapView(mapCanvas);
    const mapPage = h("div", { class: "page column" },
      h("div", { class: "bar" }, regionLabel, this.annotate, this.cutSelect,
        h("button", { type: "button", onclick: () => this.map.fit() }, t("map.fit")),
        h("span", { class: "note" }, t("map.markerHint")), this.warning),
      h("div", { class: "plot" }, mapCanvas, this.legend),
    );
    regionCheck.addEventListener("change", () => this.map.toggleRegion(regionCheck.checked));
    this.cutSelect.addEventListener("change", () => {
      this.map.setCutAxis((this.cutSelect.value || null) as CutAxis);
      if (this.cutSelect.value) this.bottomTabs.choose(2);
    });

    // Vue 3D
    this.surfacePage = new SurfacePage(
      () => {
        this.surfaceDirty = true;
        void this.safely(() => this.refreshSurface());
      },
      () => void this.safely(() => this.captureSurface()),
    );

    this.viewTabs = tabs([t("tab.map"), t("tab.surface")], [mapPage, this.surfacePage.element], (index) => {
      this.surfaceVisible = index === 1;
      if (index === 1) void this.safely(() => this.refreshSurface());
    });

    const statisticsPage = h("div", { class: "page statistics" },
      h("div", { class: "column" }, this.statsScope, this.statsTable), this.histogram);
    const cutPage = h("div", { class: "page column" }, this.cutLabel, this.cutCanvas);
    this.bottomTabs = tabs(
      [t("tab.statistics"), t("tab.validationEmpty"), t("tab.cut"), t("tab.header")],
      [statisticsPage, this.validation, cutPage, this.header],
      (index) => requestAnimationFrame(() => {
        if (index === 0) drawHistogram(this.histogram, this.statisticsShown);
        if (index === 2) this.showCut();
      }),
    );

    root.append(
      toolbar,
      h("aside", {}, this.panel.element),
      h("main", {}, this.viewTabs.element, this.bottomTabs.element),
      h("footer", {}, this.status, this.summary),
    );

    this.panel.onChange = (settings) => {
      window.clearTimeout(this.timer);
      this.timer = window.setTimeout(() => void this.safely(() => this.apply(settings)), 80);
    };
    this.panel.onProblem = (reason) => this.say(t("app.ignoredSetting", { reason }));
    this.map.onHover = (text) => this.say(text);
    this.map.onRegion = (region) => {
      this.annotate.disabled = !region;
      void this.safely(() => this.updateStatistics(region));
    };
    this.map.onCut = () => this.showCut();
    onResize(root, () => {
      drawHistogram(this.histogram, this.statisticsShown);
      this.showCut();
      this.drawLegend();
    });

    window.addEventListener("keydown", (event) => {
      if (!event.ctrlKey && !event.metaKey) return;
      const key = event.key.toLowerCase();
      if (key === "o") void this.safely(() => this.openDialog());
      else if (key === "r") { if (this.loaded) void this.safely(() => this.makeReport()); }
      else return;
      event.preventDefault();
    });
  }

  private say(text: string): void {
    this.status.textContent = text;
    this.status.title = text;
  }

  /** Toute erreur devient un message : l'interface reste utilisable. */
  private async safely(action: () => unknown): Promise<void> {
    try {
      await action();
    } catch (error) {
      errors.push(String(error));
      if (!this.startup.capture) await message(t("app.errorTitle"), String(error));
    }
  }

  private async busy<T>(task: () => Promise<T>): Promise<T> {
    document.body.classList.add("busy");
    this.say(t("app.loading"));
    try {
      return await task();
    } finally {
      document.body.classList.remove("busy");
      this.say("");
    }
  }

  // --- Fichiers -------------------------------------------------------------

  private async openDialog(): Promise<void> {
    const path = await open({
      filters: [
        { name: t("filter.scans"), extensions: ["txt", "csv"] },
        { name: t("filter.all"), extensions: ["*"] },
      ],
    });
    if (typeof path === "string") await this.openFile(path);
  }

  async openFile(path: string): Promise<boolean> {
    const opened = await this.busy(() => api.openFile(path, this.profile.value || null));
    this.showIssues(opened);
    if (!opened.scan || !opened.settings) {
      this.bottomTabs.choose(1);
      const lines = opened.issues.map((i) => `${i.label} ${i.code} : ${i.message}`).join("\n");
      const kept = this.loaded ? `\n\n${t("app.rejectedKept")}` : "";
      if (!this.startup.capture) {
        await message(t("app.rejectedTitle"), `${opened.file_name}\n\n${lines}${kept}`);
      }
      return false;
    }
    const buffer = await api.grid();
    const cells = opened.scan.scan.length * opened.scan.index.length;
    this.loaded = {
      opened,
      scan: opened.scan,
      grid: {
        values: new Float64Array(buffer, 0, cells),
        saturated: opened.scan.has_saturation ? new Uint8Array(buffer, cells * 8, cells) : null,
      },
    };
    this.settings = opened.settings;
    this.report.annotations = []; // les zones et observations appartiennent au fichier précédent
    this.report.observations = "";
    this.regionCheck.checked = false;
    this.annotate.disabled = true;
    this.cutSelect.value = "";
    this.surfaceReset = true;
    this.surfacePage.reset();
    this.panel.setScan(opened.scan, opened.settings);
    this.needsScan.forEach((b) => (b.disabled = false));
    await getCurrentWindow().setTitle(`DeepScan ${this.startup.version} — ${opened.file_name}`)
      .catch((error) => errors.push(String(error)));
    this.summary.textContent = t("app.scanSummary", {
      profile: opened.scan.profile_label,
      rows: opened.scan.index.length,
      cols: opened.scan.scan.length,
      scanStep: short(opened.scan.scan_step),
      indexStep: short(opened.scan.index_step),
    });
    await this.refresh(opened.settings, true);
    return true;
  }

  private showIssues(opened: Opened): void {
    this.validation.replaceChildren(table(
      [t("table.level"), t("table.code"), t("table.message")],
      opened.issues.map((i) => [i.label, i.code, i.message]),
      opened.issues.map((i) => i.level),
    ));
    this.bottomTabs.buttons[1].textContent = t("tab.validation", { count: opened.issues.length });
    this.header.replaceChildren(table([t("table.key"), t("table.value")], opened.metadata));
  }

  // --- Affichage ------------------------------------------------------------

  private async apply(settings: ViewSettings): Promise<void> {
    try {
      await this.refresh(settings, false);
    } catch (error) {
      // Le cœur refuse le réglage : le dernier réglage valide reste affiché.
      this.say(t("app.ignoredSetting", { reason: String(error) }));
    }
  }

  private async refresh(settings: ViewSettings, newFile: boolean): Promise<void> {
    const loaded = this.loaded;
    if (!loaded) return;
    const generation = ++this.generation;
    const view = await api.view(settings);
    const pixels = await api.pixels(settings);
    if (generation !== this.generation) return; // un réglage plus récent est en cours
    this.settings = settings;
    this.viewData = view;
    this.map.setData(loaded.scan, settings, view, pixels, loaded.grid, newFile);
    this.warning.textContent = view.isolines_too_dense ? t("map.tooDense") : "";
    this.drawLegend();
    await this.updateStatistics(this.map.region);
    this.showCut();
    this.surfaceDirty = true;
    if (this.surfaceVisible) await this.refreshSurface();
  }

  private drawLegend(): void {
    const view = this.viewData, settings = this.settings;
    if (!view || !settings) return;
    const entries: [string, string][] = settings.thresholds.map((th) =>
      [th.color, `${th.direction === "below" ? "<" : ">"} ${num(th.value)}`]);
    if (settings.nodata_color) entries.push([settings.nodata_color, t("map.noData")]);
    drawLegend(this.legend, view.palette, view.low, view.high, `${view.label} (${view.unit})`, entries);
  }

  private async updateStatistics(region: Rect | null): Promise<void> {
    if (!this.settings) return;
    const stats = await api.statistics(this.settings, region);
    this.statisticsShown = stats;
    this.statsScope.textContent = region ? t("stats.region") : t("stats.whole");
    const u = stats.unit;
    const rows: string[][] = [
      [t("stats.measured"), String(stats.measured)],
      [t("stats.missing"), String(stats.missing)],
      [t("stats.area"), `${num(stats.measured_area_mm2, 0)} mm²`],
      [t("stats.min"), `${num(stats.minimum)} ${u}`],
      [t("stats.max"), `${num(stats.maximum)} ${u}`],
      [t("stats.mean"), `${num(stats.mean)} ${u}`],
      [t("stats.median"), `${num(stats.median)} ${u}`],
      [t("stats.std"), `${num(stats.std)} ${u}`],
    ];
    if (stats.saturated_count !== null) {
      rows.push([t("stats.saturated"), `${stats.saturated_count} (${num(stats.saturated_percent, 1)} %)`]);
    }
    if (stats.loss_mean_percent !== null) {
      rows.push([t("stats.lossMean"), `${num(stats.loss_mean_percent, 1)} %`]);
      rows.push([t("stats.lossMax"), `${num(stats.loss_max_percent, 1)} %`]);
    }
    for (const th of stats.thresholds) {
      const value = `${num(th.value)} ${u}`;
      rows.push([t("stats.thresholdBelow", { value }), `${num(th.below_percent, 1)} % (${th.below_count})`]);
      rows.push([t("stats.thresholdAbove", { value }), `${num(th.above_percent, 1)} % (${th.above_count})`]);
      rows.push([t("stats.thresholdArea", { value }), `${num(th.alert_area_mm2, 0)} mm²`]);
    }
    this.statsTable.replaceChildren(table([t("stats.name"), t("stats.value")], rows));
    drawHistogram(this.histogram, stats);
  }

  private showCut(): void {
    const loaded = this.loaded, axis = this.map.cutAxis;
    if (!loaded || !axis) {
      this.cutLabel.textContent = t("cut.hint");
      drawCut(this.cutCanvas, [], [], "", "", false);
      return;
    }
    const { scan, grid } = loaded;
    const across = axis === "scan" ? scan.index : scan.scan;
    let nearest = 0;
    across.forEach((v, i) => {
      if (Math.abs(v - this.map.cutPosition) < Math.abs(across[nearest] - this.map.cutPosition)) nearest = i;
    });
    const positions = axis === "scan" ? scan.scan : scan.index;
    const width = scan.scan.length;
    const values = positions.map((_, i) => grid.values[axis === "scan" ? nearest * width + i : i * width + nearest]);
    const along = axis === "scan" ? "Scan" : "Index";
    this.cutLabel.textContent = t("cut.title", { axis: along, other: axis === "scan" ? "Index" : "Scan", position: num(across[nearest]) });
    drawCut(this.cutCanvas, positions, values, t(axis === "scan" ? "map.axisScan" : "map.axisIndex"),
      t("stats.axisValue", { unit: scan.unit }), scan.quantity === "depth");
  }

  private async refreshSurface(): Promise<void> {
    if (!this.settings || !this.surfaceDirty || !this.surfaceVisible) return;
    this.surfaceDirty = false;
    try {
      const settings = this.settings;
      const solid = this.surfacePage.solid;
      const buffer = await api.mesh(settings, solid);
      this.surfacePage.show(buffer, solid, this.surfaceReset, {
        unit: this.loaded!.scan.unit,
        inverted: settings.z_inverted,
        exaggeration: settings.z_exaggeration,
      });
      this.surfaceReset = false;
    } catch (error) {
      this.surfacePage.fail(String(error));
      if (this.startup.capture) errors.push(String(error));
    }
  }

  private async captureSurface(): Promise<void> {
    const view = this.surfacePage.view;
    if (!view || !this.loaded) return;
    const stem = this.loaded.opened.file_name.replace(/\.[^.]*$/, "");
    const path = await save({ defaultPath: `${stem}_3d.png`, filters: [{ name: "PNG", extensions: ["png"] }] });
    if (path) {
      await api.savePng(path, pngBytes(view.image()));
      this.say(t("app.saved", { path }));
    }
  }

  private async addAnnotation(): Promise<void> {
    const region = this.map.region;
    if (!region) return;
    const comment = await prompt(t("map.annotate"), t("map.annotationPrompt"));
    if (comment !== null) {
      this.report.annotations.push({ rect: { ...region }, comment });
      this.say(t("map.annotationAdded", { count: this.report.annotations.length }));
    }
  }

  // --- Préréglages et exports ------------------------------------------------

  private async applyAll(settings: ViewSettings): Promise<void> {
    await this.refresh(settings, false);
    this.panel.setScan(this.loaded!.scan, settings);
  }

  private async reset(): Promise<void> {
    await this.applyAll(await api.defaultSettings());
  }

  private async loadPreset(): Promise<void> {
    const path = await open({ filters: [{ name: t("filter.preset"), extensions: ["json"] }] });
    if (typeof path === "string") await this.applyAll(await api.loadPreset(path));
  }

  private async savePreset(): Promise<void> {
    const path = await save({ defaultPath: "prereglage.json", filters: [{ name: t("filter.preset"), extensions: ["json"] }] });
    if (path) {
      await api.savePreset(path, this.settings!);
      this.say(t("app.saved", { path }));
    }
  }

  private defaultName(suffix: string, kind = ""): string {
    const source = this.loaded!.opened.path.replace(/\.[^.\\/]*$/, "");
    return `${source}${kind ? `_${kind}` : ""}.${suffix}`;
  }

  private async makeExport(): Promise<void> {
    const choice = await exportDialog();
    if (!choice) return;
    const formats: Record<ExportKind, [string, string, string[]]> = {
      image: ["png", "carte", ["png", "tiff", "jpg"]],
      csv: ["csv", "grille", ["csv"]],
      json: ["json", "rapport", ["json"]],
      obj: ["obj", "", ["obj"]],
      stl: ["stl", "", ["stl"]],
      step: ["step", "", ["step", "stp"]],
    };
    const [suffix, kind, extensions] = formats[choice.kind];
    const path = await save({
      defaultPath: this.defaultName(suffix, kind),
      filters: extensions.map((e) => ({ name: e.toUpperCase(), extensions: [e] })),
    });
    if (!path) return;
    await this.busy(() => api.export(choice.kind, path, this.settings!, choice.options));
    this.say(t("app.saved", { path }));
  }

  private async makeReport(): Promise<void> {
    if (!(await reportDialog(this.report))) return;
    const path = await save({ defaultPath: this.defaultName("pdf", "rapport"), filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!path) return;
    await this.busy(() => api.report(path, this.settings!, this.report));
    this.say(t("app.saved", { path }));
  }

  // --- Contrôle automatique (--capture) --------------------------------------

  /** Photographie la vue 3D dans ses principaux réglages. */
  private async checkSurface(images: [string, number[]][], pause: () => Promise<unknown>): Promise<void> {
    const view = this.surfacePage.view;
    if (!view) {
      errors.push("vue 3D absente");
      return;
    }
    const shoot = async (name: string) => {
      await pause();
      images.push([name, pngBytes(view.image())]);
    };
    await shoot("vue3d.png");
    this.surfacePage.configure({ mode: "shadedEdges", projection: "perspective" });
    await shoot("vue3d_perspective_aretes.png");
    this.surfacePage.configure({ mode: "shaded", section: "scan" });
    await shoot("vue3d_coupe_scan.png");
    this.surfacePage.configure({ projection: "orthographic", section: "value" });
    await shoot("vue3d_coupe_valeur.png");
    this.surfacePage.configure({ mode: "wireframe", section: "" });
    await shoot("vue3d_filaire.png");
    this.surfacePage.configure({ mode: "exact" });
    view.view("top", false);
    await shoot("vue3d_dessus_exact.png");
    this.surfacePage.configure({ mode: "shaded" });
    view.view("iso", false);
  }

  async selfCheck(opened: boolean): Promise<void> {
    const pause = () => new Promise((resolve) => setTimeout(resolve, 700));
    const images: [string, number[]][] = [];
    const lines = [`fichier ouvert : ${opened}`];
    const mapImage = () => pngBytes((document.querySelector("canvas.map") as HTMLCanvasElement).toDataURL());
    try {
      if (opened) {
        await pause();
        images.push(["carte.png", mapImage()]);
        const { data_min: low, data_max: high } = this.loaded!.scan;
        await this.applyAll({
          ...this.settings!,
          thresholds: [{ value: Math.round((low + 0.6 * (high - low)) * 100) / 100, direction: "below", color: "#ff0000" }],
          isolines: { enabled: true, count: 3, values: null },
        });
        this.regionCheck.checked = true;
        this.map.toggleRegion(true);
        this.cutSelect.value = "scan";
        this.map.setCutAxis("scan");
        this.bottomTabs.choose(2);
        await pause();
        images.push(["carte_reglages.png", mapImage()]);
        images.push(["coupe.png", pngBytes(this.cutCanvas.toDataURL())]);
        const [x0, x1, y0, y1] = this.viewData!.extent;
        lines.push(`survol : ${this.map.describe((x0 + x1) / 2, (y0 + y1) / 2)}`);
        lines.push(`statistiques : ${this.statsTable.textContent}`);
        lines.push(`isolignes : ${this.viewData!.isolines.length}`);
        this.viewTabs.choose(1);
        await pause();
        this.surfacePage.configure({ solid: true });
        this.surfaceDirty = true;
        await this.refreshSurface();
        await pause();
        await this.checkSurface(images, pause);
      }
    } catch (error) {
      errors.push(String(error));
    }
    lines.push(`erreurs : ${errors.length ? errors.join(" | ") : "aucune"}`);
    await api.captureDone(images, lines.join("\n"), opened && errors.length === 0);
  }
}

function pngBytes(dataUrl: string): number[] {
  return Array.from(atob(dataUrl.slice(dataUrl.indexOf(",") + 1)), (c) => c.charCodeAt(0));
}

async function start(): Promise<void> {
  const startup = await api.startup();
  const application = new Application(startup, document.getElementById("app")!);
  window.addEventListener("error", (event) => errors.push(event.message));
  window.addEventListener("unhandledrejection", (event) => errors.push(String(event.reason)));
  await getCurrentWebview().onDragDropEvent((event) => {
    if (event.payload.type === "drop" && event.payload.paths.length > 0) {
      application.openFile(event.payload.paths[0]).catch((error) =>
        message(t("app.errorTitle"), String(error)));
    }
  });
  let opened = false;
  if (startup.file) {
    try {
      opened = await application.openFile(startup.file);
    } catch (error) {
      errors.push(String(error));
      if (!startup.capture) await message(t("app.errorTitle"), String(error));
    }
  }
  if (startup.capture) await application.selfCheck(opened);
}

start().catch((error) => {
  document.body.textContent = t("app.unexpected", { reason: String(error) });
});
