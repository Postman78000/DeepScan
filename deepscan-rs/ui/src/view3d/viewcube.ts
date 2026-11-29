// Cube de navigation (repris de Forma.3D, ici en SVG sans React et avec l'axe Z vertical).
// Les éléments sont créés une fois puis seulement repositionnés : le survol et le clavier tiennent.
import * as THREE from "three";
import { t, type MessageId } from "../i18n";

const SVG = "http://www.w3.org/2000/svg";
/** Demi-côté du cube dans le repère SVG (viewBox 125 × 125). */
const SCALE = 19;
/** Un côté du cube vaut 40 unités pour le texte d'une face. */
const TEXT_UNITS = 20;

const vector = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z);

const FACES: { label: MessageId; normal: THREE.Vector3; up: THREE.Vector3 }[] = [
  { label: "cube.top", normal: vector(0, 0, 1), up: vector(0, 1, 0) },
  { label: "cube.bottom", normal: vector(0, 0, -1), up: vector(0, -1, 0) },
  { label: "cube.front", normal: vector(0, -1, 0), up: vector(0, 0, 1) },
  { label: "cube.back", normal: vector(0, 1, 0), up: vector(0, 0, 1) },
  { label: "cube.right", normal: vector(1, 0, 0), up: vector(0, 0, 1) },
  { label: "cube.left", normal: vector(-1, 0, 0), up: vector(0, 0, 1) },
];

const AXES = [
  { label: "Scan", direction: vector(1, 0, 0), color: "#e0362a" },
  { label: "Index", direction: vector(0, 1, 0), color: "#0f9d33" },
  { label: "Z", direction: vector(0, 0, 1), color: "#2f62ff" },
];

/** Les axes partent de l'angle arrière-gauche-bas : le cube occupe leur partie positive. */
const AXIS_ORIGIN = vector(-1, -1, -1);

const CORNERS = [-1, 1].flatMap((x) => [-1, 1].flatMap((y) => [-1, 1].map((z) => vector(x, y, z))));
const EDGES = CORNERS.flatMap((start, i) =>
  CORNERS.slice(i + 1).filter((end) => start.distanceTo(end) === 2).map((end) => ({ start, end })));

function node<K extends keyof SVGElementTagNameMap>(
  tag: K, attributes: Record<string, string> = {}, parent?: SVGElement,
): SVGElementTagNameMap[K] {
  const element = document.createElementNS(SVG, tag);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  parent?.append(element);
  return element;
}

function activate(element: SVGElement, label: string, action: () => void): void {
  element.setAttribute("role", "button");
  element.setAttribute("tabindex", "0");
  element.setAttribute("aria-label", label);
  node("title", {}, element).textContent = label;
  element.addEventListener("click", action);
  element.addEventListener("keydown", (event) => {
    const key = (event as KeyboardEvent).key;
    if (key === "Enter" || key === " ") {
      event.preventDefault();
      action();
    }
  });
}

export class ViewCube {
  readonly element = node("svg", { class: "view-cube", viewBox: "-12.5 -12.5 125 125" });
  private faces;
  private edges;
  private corners;
  private axes;

  /** `onSelect` reçoit la direction du centre vers l'œil à adopter. */
  constructor(onSelect: (direction: THREE.Vector3) => void) {
    const behind = node("g", {}, this.element);
    this.faces = FACES.map((face) => {
      const group = node("g", { class: "cube-face" }, this.element);
      const polygon = node("polygon", {}, group);
      const text = node("text", { "text-anchor": "middle", "dominant-baseline": "central" }, group);
      text.textContent = t(face.label);
      activate(group, t("cube.viewFrom", { face: t(face.label) }), () => onSelect(face.normal.clone()));
      return { ...face, group, polygon, text };
    });
    this.edges = EDGES.map(({ start, end }) => {
      const line = node("line", { class: "cube-edge" }, this.element);
      const hit = node("line", { class: "cube-edge-hit" }, this.element);
      // Vue « arête » : à mi-chemin entre les deux faces voisines.
      const middle = start.clone().add(end).multiplyScalar(0.5);
      activate(hit, t("cube.edge"), () => onSelect(middle.clone()));
      return { start, end, middle, line, hit };
    });
    const front = node("g", {}, this.element);
    this.axes = AXES.map((axis) => {
      const group = node("g", { class: "cube-axis" }, behind);
      const line = node("line", { stroke: axis.color }, group);
      const text = node("text", { fill: axis.color, "text-anchor": "middle", "dominant-baseline": "central" }, group);
      text.textContent = axis.label;
      return { ...axis, group, line, text, behind, front };
    });
    this.corners = CORNERS.map((point) => {
      const circle = node("circle", { class: "cube-corner", r: "3.2" }, this.element);
      activate(circle, t("cube.corner"), () => onSelect(point.clone()));
      return { point, circle };
    });
  }

  update(camera: THREE.Camera): void {
    const inverse = camera.quaternion.clone().invert();
    const toEye = vector(0, 0, 1).applyQuaternion(camera.quaternion);
    const project = (point: THREE.Vector3): [number, number] => {
      const p = point.clone().applyQuaternion(inverse);
      return [50 + p.x * SCALE, 50 - p.y * SCALE];
    };
    const visible = (normal: THREE.Vector3) => normal.dot(toEye) > 0.02;
    const show = (element: SVGElement, shown: boolean) => element.setAttribute("display", shown ? "inline" : "none");
    const segment = (line: SVGLineElement, from: [number, number], to: [number, number]) => {
      line.setAttribute("x1", from[0].toFixed(2));
      line.setAttribute("y1", from[1].toFixed(2));
      line.setAttribute("x2", to[0].toFixed(2));
      line.setAttribute("y2", to[1].toFixed(2));
    };

    for (const face of this.faces) {
      const shown = visible(face.normal);
      show(face.group, shown);
      if (!shown) continue;
      const right = face.up.clone().cross(face.normal);
      const at = (u: number, v: number) =>
        project(face.normal.clone().addScaledVector(right, u).addScaledVector(face.up, v));
      face.polygon.setAttribute("points",
        [at(-1, -1), at(1, -1), at(1, 1), at(-1, 1)].map((p) => p.join(",")).join(" "));
      // Transformation affine : le texte est couché sur la face et tourne avec elle.
      const [cx, cy] = at(0, 0), [rx, ry] = at(1, 0), [dx, dy] = at(0, -1);
      face.text.setAttribute("transform", `matrix(${(rx - cx) / TEXT_UNITS} ${(ry - cy) / TEXT_UNITS} ${
        (dx - cx) / TEXT_UNITS} ${(dy - cy) / TEXT_UNITS} ${cx} ${cy})`);
    }
    for (const edge of this.edges) {
      // L'arête est visible si l'une de ses deux faces l'est.
      const shown = [0, 1, 2].some((i) => {
        const value = edge.middle.getComponent(i);
        return value !== 0 && value * toEye.getComponent(i) > 0.02;
      });
      for (const line of [edge.line, edge.hit]) {
        show(line, shown);
        if (shown) segment(line, project(edge.start), project(edge.end));
      }
    }
    for (const { point, circle } of this.corners) {
      show(circle, [0, 1, 2].some((i) => point.getComponent(i) * toEye.getComponent(i) > 0.02));
      const [x, y] = project(point);
      circle.setAttribute("cx", x.toFixed(2));
      circle.setAttribute("cy", y.toFixed(2));
    }
    this.axes.forEach((axis, index) => {
      const from = project(AXIS_ORIGIN);
      // L'axe vertical dépasse davantage : sa lettre ne doit pas mordre sur la face du dessus.
      const to = project(AXIS_ORIGIN.clone().addScaledVector(axis.direction, index === 2 ? 3.7 : 3.1));
      const length = Math.max(Math.hypot(to[0] - from[0], to[1] - from[1]), 1e-6);
      show(axis.group, length > 4);
      segment(axis.line, from, to);
      axis.text.setAttribute("x", String(to[0] + ((to[0] - from[0]) / length) * 9));
      axis.text.setAttribute("y", String(to[1] + ((to[1] - from[1]) / length) * 6));
      // Devant le cube seulement si l'arête suivie appartient à une face visible.
      const inFront = [0, 1, 2].some((i) => i !== index && AXIS_ORIGIN.getComponent(i) * toEye.getComponent(i) > 0.02);
      const layer = inFront ? axis.front : axis.behind;
      if (axis.group.parentNode !== layer) layer.append(axis.group);
    });
  }
}
