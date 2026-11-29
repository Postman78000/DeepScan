// Boîtes de dialogue : message, saisie, options d'export et rapport.
import { open } from "@tauri-apps/plugin-dialog";
import type { ExportKind, ExportOptions, ReportInfo } from "./api";
import { check, field, h, select } from "./dom";
import { num, t } from "./i18n";

/** Affiche une boîte modale ; résout `true` si elle est validée. */
function modal(title: string, body: Node[], withCancel = true): Promise<boolean> {
  return new Promise((resolve) => {
    const dialog = h("dialog", {});
    const accept = h("button", { type: "submit", value: "ok", class: "primary" },
      withCancel ? t("dialog.ok") : t("dialog.close"));
    const cancel = withCancel && h("button", { type: "button", onclick: () => dialog.close("cancel") }, t("dialog.cancel"));
    dialog.append(
      h("form", { method: "dialog" }, h("h2", {}, title), ...body, h("menu", {}, cancel, accept)),
    );
    dialog.addEventListener("close", () => {
      dialog.remove();
      resolve(dialog.returnValue === "ok");
    });
    document.body.append(dialog);
    dialog.showModal();
  });
}

export async function message(title: string, content: string): Promise<void> {
  await modal(title, [h("p", { class: "message" }, content)], false);
}

export async function prompt(title: string, label: string): Promise<string | null> {
  const input = h("input", { type: "text" });
  return (await modal(title, [field(label, input)])) ? input.value : null;
}

export async function exportDialog(): Promise<{ kind: ExportKind; options: ExportOptions } | null> {
  const kinds: ExportKind[] = ["image", "csv", "json", "obj", "stl", "step"];
  const kind = select(kinds.map((k) => [k, t(`export.${k}`)]));
  const ppm = h("input", { type: "number", min: "0.1", max: "100", step: "0.1", value: "4", required: true });
  const style = select([["fr", t("export.csvFr")], ["en", t("export.csvEn")]]);
  const [solidLabel, solid] = check(t("export.solid"));
  const [filledLabel, filled] = check(t("export.filled"));
  const degree = select([["1", t("export.degree1")], ["3", t("export.degree3")]]);
  const sections: [HTMLElement, ExportKind[]][] = [
    [field(t("export.ppm"), ppm), ["image"]],
    [field(t("export.csvStyle"), style), ["csv"]],
    [solidLabel, ["obj", "stl", "step"]],
    [filledLabel, ["obj", "stl", "step"]],
    [field(t("export.degree"), degree), ["step"]],
    [h("p", { class: "note" }, t("export.heights")), ["obj", "stl", "step"]],
  ];
  const update = () => {
    for (const [element, shown] of sections) element.hidden = !shown.includes(kind.value as ExportKind);
    ppm.disabled = kind.value !== "image"; // un champ caché ne doit pas bloquer la validation
  };
  kind.addEventListener("change", update);
  update();
  const accepted = await modal(t("export.title"), [field(t("export.format"), kind), ...sections.map((s) => s[0])]);
  if (!accepted) return null;
  return {
    kind: kind.value as ExportKind,
    options: {
      ppm: Number(ppm.value) || 4,
      csv_style: style.value as "fr" | "en",
      solid: solid.checked,
      filled: filled.checked,
      degree: degree.value === "3" ? 3 : 1,
    },
  };
}

/** Les champs saisis sont conservés dans `info` d'un rapport à l'autre. */
export async function reportDialog(info: ReportInfo): Promise<boolean> {
  const input = (value: string) => h("input", { type: "text", value });
  const texts = {
    title: input(info.title),
    report_number: input(info.report_number),
    operator: input(info.operator),
    client: input(info.client),
    structure: input(info.structure),
    reference: input(info.reference),
  };
  const logo = input(info.logo ?? "");
  const browse = h("button", {
    type: "button",
    onclick: async () => {
      const path = await open({ filters: [{ name: t("filter.logo"), extensions: ["png", "jpg", "jpeg"] }] });
      if (typeof path === "string") logo.value = path;
    },
  }, t("report.browse"));
  const observations = h("textarea", { rows: 3, value: info.observations });
  let annotations = [...info.annotations];
  const zones = h("div", { class: "zones" });
  const drawZones = () => {
    zones.replaceChildren(
      ...(annotations.length === 0 ? [h("p", { class: "note" }, t("report.noZone"))] : []),
      ...annotations.map((a) =>
        h("div", { class: "row" },
          h("span", {}, `Scan ${num(a.rect.scan_min, 1)}–${num(a.rect.scan_max, 1)} · Index ${num(a.rect.index_min, 1)}–${num(a.rect.index_max, 1)} : ${a.comment}`),
          h("button", {
            type: "button",
            onclick: () => {
              annotations = annotations.filter((other) => other !== a);
              drawZones();
            },
          }, t("report.remove")),
        ),
      ),
    );
  };
  drawZones();
  const orientation = select([["landscape", t("report.landscape")], ["portrait", t("report.portrait")]], info.orientation);
  const [include3dLabel, include3d] = check(t("report.include3d"), info.include_3d);
  const division = (value: number | null) =>
    h("input", { type: "number", min: "1", step: "1", value: value ? String(value) : "", placeholder: t("report.auto") });
  const divisions = { div_x: division(info.div_x), div_y: division(info.div_y), div_z: division(info.div_z) };

  const accepted = await modal(t("report.title"), [
    h("div", { class: "columns" },
      field(t("report.heading"), texts.title),
      field(t("report.number"), texts.report_number),
      field(t("report.operator"), texts.operator),
      field(t("report.client"), texts.client),
      field(t("report.structure"), texts.structure),
      field(t("report.reference"), texts.reference),
    ),
    field(t("report.logo"), h("div", { class: "row" }, logo, browse)),
    field(t("report.observations"), observations),
    field(t("report.zones"), zones),
    field(t("report.format"), orientation),
    include3dLabel,
    field(t("report.divX"), divisions.div_x),
    field(t("report.divY"), divisions.div_y),
    field(t("report.divZ"), divisions.div_z),
  ]);
  if (!accepted) return false;
  for (const [key, element] of Object.entries(texts)) {
    info[key as keyof typeof texts] = element.value.trim();
  }
  info.logo = logo.value.trim() || null;
  info.observations = observations.value.trim();
  info.annotations = annotations;
  info.orientation = orientation.value as ReportInfo["orientation"];
  info.include_3d = include3d.checked;
  for (const [key, element] of Object.entries(divisions)) {
    const value = Math.floor(Number(element.value));
    info[key as keyof typeof divisions] = value >= 1 ? value : null;
  }
  return true;
}
