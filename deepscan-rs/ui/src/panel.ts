// Panneau latéral des paramètres.
import { open } from "@tauri-apps/plugin-dialog";
import { api, type Direction, type RangeMode, type ScanInfo, type Threshold, type ViewSettings } from "./api";
import { check, field, h, select } from "./dom";
import { parseNumber, t } from "./i18n";

const COLORS = ["#ff0000", "#ff8c00", "#ff00ff"];

interface ThresholdControls {
  enabled: HTMLInputElement;
  direction: HTMLSelectElement;
  value: HTMLInputElement;
  color: HTMLInputElement;
}

const text = (value: number | null | undefined) =>
  value === null || value === undefined ? "" : String(value).replace(".", ",");

const decimal = (placeholder = "") => h("input", { type: "text", inputMode: "decimal", placeholder });

export class Panel {
  readonly element = h("fieldset", { class: "panel", disabled: true });
  private scan: ScanInfo | null = null;

  private quantity = select([["measured", t("panel.measured")], ["loss", t("panel.loss")]]);
  private palette: HTMLSelectElement;
  private range = select([
    ["auto", t("panel.rangeAuto")],
    ["header", t("panel.rangeHeader")],
    ["manual", t("panel.rangeManual")],
  ]);
  private vmin = decimal();
  private vmax = decimal();
  private vminLabel: HTMLElement;
  private vmaxLabel: HTMLElement;
  private nodata: HTMLInputElement;
  private nodataColor = h("input", { type: "color", value: "#000000" });
  private thresholdTitle = h("legend", {}, "");
  private thresholds: ThresholdControls[] = [];
  private nominal = decimal(t("panel.undefined"));
  private velocity = decimal(t("panel.undefined"));
  private isoShow: HTMLInputElement;
  private isoCount = h("input", { type: "number", min: "1", max: "50", step: "1" });
  private isoValues = decimal(t("panel.isoPlaceholder"));
  private crop: HTMLInputElement;
  private zInverted: HTMLInputElement;
  private exaggeration = h("input", { type: "number", min: "1", max: "50", step: "0.5" });

  onChange: (settings: ViewSettings) => void = () => {};
  onProblem: (message: string) => void = () => {};

  constructor(palettes: string[]) {
    this.palette = select(palettes.map((p) => [p, p]));
    const importButton = h("button", { type: "button", onclick: () => void this.importPalette() }, t("panel.import"));
    const [nodataLabel, nodata] = check(t("panel.nodata"));
    this.nodata = nodata;
    const colors = this.group(t("panel.colors"),
      field(t("panel.show"), this.quantity),
      field(t("panel.palette"), this.palette),
      h("div", { class: "row end" }, importButton),
      field(t("panel.range"), this.range),
      (this.vminLabel = field("", this.vmin)),
      (this.vmaxLabel = field("", this.vmax)),
      h("div", { class: "row" }, nodataLabel, this.nodataColor),
    );
    const rows = COLORS.map((color, i) => {
      const controls: ThresholdControls = {
        enabled: h("input", { type: "checkbox", title: String(i + 1) }),
        direction: select([["below", t("panel.below")], ["above", t("panel.above")]]),
        value: decimal(),
        color: h("input", { type: "color", value: color }),
      };
      this.thresholds.push(controls);
      return h("div", { class: "row threshold" }, controls.enabled, controls.direction, controls.value, controls.color);
    });
    const thresholds = h("fieldset", {}, this.thresholdTitle, ...rows);
    const ultrasound = this.group(t("panel.ultrasound"),
      field(t("panel.nominal"), this.nominal),
      field(t("panel.velocity"), this.velocity, t("panel.velocityHint")),
    );
    const [isoLabel, isoShow] = check(t("panel.isoShow"));
    this.isoShow = isoShow;
    const isolines = this.group(t("panel.isolines"),
      isoLabel,
      field(t("panel.isoCount"), this.isoCount),
      field(t("panel.isoValues"), this.isoValues),
    );
    const [cropLabel, crop] = check(t("panel.crop"));
    const [zLabel, zInverted] = check(t("panel.zInverted"));
    [this.crop, this.zInverted] = [crop, zInverted];
    const view = this.group(t("panel.view"), cropLabel, zLabel, field(t("panel.exaggeration"), this.exaggeration));
    this.element.append(colors, thresholds, ultrasound, isolines, view);
    this.element.addEventListener("change", () => this.collect());
  }

  private group(title: string, ...children: Node[]): HTMLFieldSetElement {
    return h("fieldset", {}, h("legend", {}, title), ...children);
  }

  private selectPalette(name: string): void {
    if (![...this.palette.options].some((o) => o.value === name)) {
      this.palette.append(h("option", { value: name }, name.split(/[\\/]/).pop() ?? name));
    }
    this.palette.value = name;
  }

  private async importPalette(): Promise<void> {
    const path = await open({ filters: [{ name: t("filter.palette"), extensions: ["xml", "pal"] }] });
    if (typeof path !== "string") return;
    try {
      await api.checkPalette(path);
    } catch (error) {
      this.onProblem(String(error));
      return;
    }
    this.selectPalette(path);
    this.collect();
  }

  setScan(scan: ScanInfo, settings: ViewSettings): void {
    this.scan = scan;
    this.element.disabled = false;
    const middle = Math.round(((scan.data_min + scan.data_max) / 2) * 1000) / 1000;
    this.quantity.value = settings.display_loss ? "loss" : "measured";
    this.selectPalette(settings.palette);
    this.range.value = settings.color_range;
    this.vmin.value = text(settings.vmin ?? scan.data_min);
    this.vmax.value = text(settings.vmax ?? scan.data_max);
    this.vminLabel.firstChild!.textContent = t("panel.min", { unit: scan.unit });
    this.vmaxLabel.firstChild!.textContent = t("panel.max", { unit: scan.unit });
    this.nodata.checked = settings.nodata_color !== null;
    this.nodataColor.value = settings.nodata_color ?? "#000000";
    this.thresholdTitle.textContent = t("panel.thresholds", { unit: scan.unit });
    this.thresholds.forEach((controls, i) => {
      const current: Threshold | undefined = settings.thresholds[i];
      controls.enabled.checked = current !== undefined;
      controls.direction.value = current?.direction ?? "below";
      controls.value.value = text(current?.value ?? middle);
      controls.color.value = (current?.color ?? COLORS[i]).toLowerCase();
    });
    this.nominal.value = text(settings.nominal_thickness);
    this.velocity.value = text(settings.sound_velocity);
    this.isoShow.checked = settings.isolines.enabled;
    this.isoCount.value = String(settings.isolines.count);
    this.isoValues.value = (settings.isolines.values ?? []).map(text).join(" ; ");
    this.crop.checked = settings.crop_to_measured;
    this.zInverted.checked = settings.z_inverted;
    this.exaggeration.value = String(settings.z_exaggeration);
    this.updateEnabled();
  }

  private updateEnabled(): void {
    const nominal = parseNumber(this.nominal.value);
    this.quantity.disabled = this.scan?.quantity !== "thickness" || !(nominal && nominal > 0);
    const loss = !this.quantity.disabled && this.quantity.value === "loss";
    this.range.disabled = loss;
    const manual = !loss && this.range.value === "manual";
    this.vmin.disabled = this.vmax.disabled = !manual;
  }

  /** Lit les champs ; le cœur Rust valide ensuite l'ensemble. */
  collect(): void {
    if (!this.scan) return;
    this.updateEnabled();
    const required = (input: HTMLInputElement): number => {
      const value = parseNumber(input.value);
      if (value === null) throw new Error(`« ${input.value} »`);
      return value;
    };
    const optional = (input: HTMLInputElement): number | null =>
      input.value.trim() === "" ? null : required(input);
    try {
      const manual = this.range.value === "manual";
      let levels: number[] | null = null;
      if (this.isoValues.value.trim()) {
        levels = this.isoValues.value.split(";").filter((p) => p.trim()).map((part) => {
          const value = parseNumber(part);
          if (value === null) throw new Error(t("panel.badLevels"));
          return value;
        });
      }
      this.onChange({
        palette: this.palette.value,
        color_range: this.range.value as RangeMode,
        vmin: manual ? optional(this.vmin) : null,
        vmax: manual ? optional(this.vmax) : null,
        thresholds: this.thresholds
          .filter((c) => c.enabled.checked)
          .map((c) => ({ value: required(c.value), direction: c.direction.value as Direction, color: c.color.value })),
        nodata_color: this.nodata.checked ? this.nodataColor.value : null,
        nominal_thickness: optional(this.nominal),
        sound_velocity: optional(this.velocity),
        display_loss: !this.quantity.disabled && this.quantity.value === "loss",
        isolines: { enabled: this.isoShow.checked, count: Math.round(Number(this.isoCount.value)), values: levels },
        crop_to_measured: this.crop.checked,
        z_inverted: this.zInverted.checked,
        z_exaggeration: Number(this.exaggeration.value),
      });
    } catch (error) {
      this.onProblem((error as Error).message);
    }
  }
}
