// Onglet « Vue 3D » : barre de commandes et lien entre ces commandes et la vue.
import { check, h, select } from "../dom";
import { num, t } from "../i18n";
import { SurfaceView, type DisplayMode, type Picked, type Projection, type SectionAxis, type StandardView } from "./surface";

/** Ce qu'il faut savoir du relevé pour parler en valeurs mesurées plutôt qu'en hauteurs. */
export interface HeightScale {
  unit: string;
  inverted: boolean;
  exaggeration: number;
}

export class SurfacePage {
  view: SurfaceView | null = null;
  private scale: HeightScale = { unit: "mm", inverted: false, exaggeration: 1 };

  private container = h("div", { class: "surface" });
  private message = h("span", { class: "warning" });
  private readout = h("span", { class: "note" }, t("surface.hint"));
  private solidCheck: HTMLInputElement;
  private gridCheck: HTMLInputElement;
  private mode = select([
    ["shaded", t("surface.shaded")],
    ["shadedEdges", t("surface.shadedEdges")],
    ["exact", t("surface.exact")],
    ["wireframe", t("surface.wireframe")],
  ]);
  private projection = select([
    ["orthographic", t("surface.orthographic")],
    ["perspective", t("surface.perspective")],
  ]);
  private sectionAxis = select([
    ["", t("surface.noSection")],
    ["scan", t("surface.sectionScan")],
    ["index", t("surface.sectionIndex")],
    ["value", t("surface.sectionValue")],
  ]);
  private sectionSlider = h("input", { type: "range", min: "0", max: "1000", value: "500", disabled: true, title: t("surface.sectionPosition") });
  private flipCheck: HTMLInputElement;
  private sectionLabel = h("span", { class: "section-label" });
  readonly element: HTMLDivElement;

  /** `onSolid` : le maillage doit être redemandé au cœur. */
  constructor(onSolid: () => void, onCapture: () => void) {
    const [solidLabel, solid] = check(t("surface.solid"));
    const [gridLabel, grid] = check(t("surface.grid"), true);
    const [flipLabel, flip] = check(t("surface.flip"));
    [this.solidCheck, this.gridCheck, this.flipCheck] = [solid, grid, flip];
    flip.disabled = true;
    solid.addEventListener("change", () => {
      onSolid();
      this.updateSection();
    });
    grid.addEventListener("change", () => this.view?.setGridVisible(grid.checked));
    this.mode.addEventListener("change", () => this.view?.setDisplayMode(this.mode.value as DisplayMode));
    this.projection.addEventListener("change", () => this.view?.setProjection(this.projection.value as Projection));
    this.sectionAxis.addEventListener("change", () => this.updateSection());
    this.sectionSlider.addEventListener("input", () => this.updateSection());
    flip.addEventListener("change", () => this.updateSection());

    const views = (["top", "bottom", "front", "side", "iso"] as StandardView[]).map((name) =>
      h("button", { type: "button", onclick: () => this.view?.view(name) }, t(`surface.${name}`)));
    this.element = h("div", { class: "page column" },
      h("div", { class: "bar" }, solidLabel, this.mode, this.projection, gridLabel,
        h("span", { class: "separator" }), ...views,
        h("button", { type: "button", onclick: () => this.view?.fit() }, t("surface.fit")),
        h("button", { type: "button", onclick: onCapture }, t("surface.capture"))),
      h("div", { class: "bar" }, this.sectionAxis, this.sectionSlider, flipLabel, this.sectionLabel,
        this.readout, this.message),
      this.container,
    );
  }

  get solid(): boolean {
    return this.solidCheck.checked;
  }

  /** Reçoit un nouveau maillage ; la vue n'est créée qu'au premier affichage de l'onglet. */
  show(buffer: ArrayBuffer, solid: boolean, resetCamera: boolean, scale: HeightScale): void {
    this.scale = scale;
    if (!this.view) {
      this.view = new SurfaceView(this.container);
      this.view.onPick = (point) => this.describe(point);
      this.view.setGridVisible(this.gridCheck.checked);
      this.view.setDisplayMode(this.mode.value as DisplayMode);
      this.view.setProjection(this.projection.value as Projection);
    }
    this.message.textContent = "";
    this.view.setMesh(buffer, solid, resetCamera);
    this.updateSection();
  }

  fail(reason: string): void {
    this.view?.clear();
    this.message.textContent = t("surface.unavailable", { reason });
  }

  /** Nouveau fichier : la coupe et la lecture du fichier précédent sont abandonnées. */
  reset(): void {
    this.sectionAxis.value = "";
    this.sectionSlider.value = "500";
    this.flipCheck.checked = false;
    this.readout.textContent = t("surface.hint");
    this.updateSection();
  }

  /** Pilotage par programme (contrôle automatique). */
  configure(options: { solid?: boolean; mode?: DisplayMode; projection?: Projection; section?: SectionAxis | "" }): void {
    if (options.solid !== undefined) this.solidCheck.checked = options.solid;
    if (options.mode !== undefined) {
      this.mode.value = options.mode;
      this.view?.setDisplayMode(options.mode);
    }
    if (options.projection !== undefined) {
      this.projection.value = options.projection;
      this.view?.setProjection(options.projection);
    }
    if (options.section !== undefined) {
      this.sectionAxis.value = options.section;
      this.updateSection();
    }
  }

  /** Valeur mesurée correspondant à une hauteur de la scène. */
  private value(z: number): number {
    return z / ((this.scale.inverted ? -1 : 1) * this.scale.exaggeration);
  }

  private describe(point: Picked): void {
    this.readout.textContent = t("surface.picked", {
      scan: num(point.scan), index: num(point.index), value: num(this.value(point.z)), unit: this.scale.unit,
    });
  }

  private updateSection(): void {
    const axis = this.sectionAxis.value as SectionAxis | "";
    this.sectionSlider.disabled = this.flipCheck.disabled = !axis;
    this.view?.setSection(axis
      ? { axis, ratio: Number(this.sectionSlider.value) / 1000, flipped: this.flipCheck.checked }
      : null);
    const position = this.view?.sectionPosition() ?? null;
    if (!axis || position === null) {
      this.sectionLabel.textContent = "";
      return;
    }
    const text = axis === "value"
      ? t("surface.atValue", { value: num(this.value(position)), unit: this.scale.unit })
      : t(axis === "scan" ? "surface.atScan" : "surface.atIndex", { position: num(position) });
    this.sectionLabel.textContent = this.solid ? text : `${text} — ${t("surface.openSection")}`;
  }
}
