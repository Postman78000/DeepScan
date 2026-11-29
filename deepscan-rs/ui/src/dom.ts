// Construction d'éléments sans innerHTML : aucun texte de fichier n'est interprété.
type Child = Node | string | null | undefined | false;

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  properties: Partial<Record<string, unknown>> = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  for (const [key, value] of Object.entries(properties)) {
    if (value === undefined) continue;
    if (key === "class") element.className = String(value);
    else (element as unknown as Record<string, unknown>)[key] = value;
  }
  element.append(...children.filter((c): c is Node | string => !!c));
  return element;
}

export function select(options: [string, string][], value?: string): HTMLSelectElement {
  const element = h("select", {}, ...options.map(([v, label]) => h("option", { value: v }, label)));
  if (value !== undefined) element.value = value;
  return element;
}

export function field(label: string, control: Node, title?: string): HTMLLabelElement {
  return h("label", { class: "field", title }, h("span", {}, label), control);
}

export function check(label: string, checked = false): [HTMLLabelElement, HTMLInputElement] {
  const input = h("input", { type: "checkbox", checked });
  return [h("label", { class: "check" }, input, h("span", {}, label)), input];
}

export function table(headers: string[], rows: string[][], classes: string[] = []): HTMLTableElement {
  return h(
    "table",
    {},
    h("thead", {}, h("tr", {}, ...headers.map((text) => h("th", {}, text)))),
    h(
      "tbody",
      {},
      ...rows.map((row, i) =>
        h("tr", { class: classes[i] }, ...row.map((text) => h("td", {}, text))),
      ),
    ),
  );
}
