// Vue 3D (three.js), inspirée de la vue de Forma.3D. L'axe Z est toujours vertical.
// Le rendu n'est recalculé que lorsque quelque chose change.
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { onResize } from "../charts";
import { AdaptiveGrid } from "./grid";
import { SectionCap } from "./section";
import { ViewCube } from "./viewcube";

export type StandardView = "top" | "bottom" | "front" | "side" | "iso";
export type DisplayMode = "shaded" | "shadedEdges" | "exact" | "wireframe";
export type Projection = "orthographic" | "perspective";
export type SectionAxis = "scan" | "index" | "value";

/** Coupe : `ratio` situe le plan dans l'étendue de la pièce (0 à 1). */
export interface Section {
  axis: SectionAxis;
  ratio: number;
  flipped: boolean;
}

/** Point désigné sur la pièce : coordonnées Scan et Index en mm, hauteur Z de la scène. */
export interface Picked {
  scan: number;
  index: number;
  z: number;
}

/** Direction du centre vers l'œil. */
const VIEWS: Record<StandardView, [number, number, number]> = {
  top: [0, 0, 1],
  bottom: [0, 0, -1],
  front: [0, -1, 0],
  side: [1, 0, 0],
  iso: [-0.6, -1, 0.9],
};

/**
 * Lumière attachée à l'œil (réglages de Forma.3D). Sans correction des tons ni conversion
 * colorimétrique, une face vue de front garde à peu près la couleur de la légende.
 */
const HEADLIGHT = { ambient: 0.8, intensity: 2.5, back: 0.87, up: 0.4, right: -0.28 };
const FOV = 38;
const ANIMATION_MS = 320;
const AXIS_INDEX: Record<SectionAxis, number> = { scan: 0, index: 1, value: 2 };

type SurfaceMaterial = THREE.MeshBasicMaterial | THREE.MeshLambertMaterial;

export class SurfaceView {
  private renderer: THREE.WebGLRenderer;
  private scene = new THREE.Scene();
  private orthographic = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 1e6);
  private perspective = new THREE.PerspectiveCamera(FOV, 1, 0.1, 1e6);
  private camera: THREE.OrthographicCamera | THREE.PerspectiveCamera = this.orthographic;
  private controls: OrbitControls;
  private ambient = new THREE.AmbientLight(0xffffff, HEADLIGHT.ambient);
  private headlight = new THREE.DirectionalLight(0xffffff, HEADLIGHT.intensity);
  private grid = new AdaptiveGrid();
  private clip = [new THREE.Plane()];
  private cap = new SectionCap(this.clip);
  private cube: ViewCube;
  private mesh: THREE.Mesh<THREE.BufferGeometry, SurfaceMaterial> | null = null;
  private edges: THREE.LineSegments | null = null;
  private bounds = new THREE.Box3();
  private solid = false;
  private mode: DisplayMode = "shaded";
  private section: Section | null = null;
  private halfHeight = 1;
  /** Vrai tant que l'utilisateur n'a ni zoomé ni déplacé la vue depuis le dernier cadrage. */
  private framed = true;
  private animation = 0;
  private frame = 0;

  onPick: (point: Picked) => void = () => {};

  constructor(private container: HTMLElement) {
    // Les couleurs reçues sont celles de la carte : aucune conversion d'espace colorimétrique.
    THREE.ColorManagement.enabled = false;
    this.renderer = new THREE.WebGLRenderer({ antialias: true, stencil: true, preserveDrawingBuffer: true });
    this.renderer.outputColorSpace = THREE.LinearSRGBColorSpace;
    this.renderer.localClippingEnabled = true;
    this.renderer.setClearColor(0xffffff);
    this.orthographic.up.set(0, 0, 1);
    this.perspective.up.set(0, 0, 1);
    this.cube = new ViewCube((direction) => this.lookFrom(direction));
    container.append(this.renderer.domElement, this.cube.element);

    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.zoomToCursor = true;
    // Glisser gauche : tourner ; molette enfoncée ou glisser droit : déplacer (avec Maj : tourner).
    this.controls.mouseButtons = { LEFT: THREE.MOUSE.ROTATE, MIDDLE: THREE.MOUSE.PAN, RIGHT: THREE.MOUSE.PAN };
    this.controls.addEventListener("change", () => this.requestRender());
    this.controls.addEventListener("start", () => {
      this.stopAnimation();
      this.framed = false;
    });
    const canvas = this.renderer.domElement;
    // Empêche le défilement automatique du navigateur au clic molette.
    canvas.addEventListener("mousedown", (event) => event.button === 1 && event.preventDefault());
    canvas.addEventListener("dblclick", (event) => this.pick(event));

    this.scene.add(this.ambient, this.headlight, this.headlight.target, this.grid.mesh, this.cap.group);
    onResize(container, () => this.resize());
  }

  // --- Pièce ------------------------------------------------------------------------------

  /** Tampon : u32 sommets, u32 triangles, positions f32, couleurs RGBA, indices u32. */
  setMesh(buffer: ArrayBuffer, solid: boolean, resetCamera: boolean): void {
    this.removeMesh();
    const [vertices, faces] = new Uint32Array(buffer, 0, 2);
    let offset = 8;
    const positions = new Float32Array(buffer, offset, vertices * 3);
    offset += vertices * 12;
    const colors = new Uint8Array(buffer, offset, vertices * 4);
    offset += vertices * 4;
    const indices = new Uint32Array(buffer, offset, faces * 3);
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    geometry.setAttribute("color", new THREE.BufferAttribute(colors, 4, true));
    geometry.setIndex(new THREE.BufferAttribute(indices, 1));
    geometry.computeBoundingBox();
    this.solid = solid;
    this.bounds.copy(geometry.boundingBox!);
    this.mesh = new THREE.Mesh(geometry, this.material());
    this.scene.add(this.mesh);
    this.cap.setSolid(solid ? geometry : null);
    this.updateEdges();

    const size = this.bounds.getSize(new THREE.Vector3());
    const reach = Math.max(size.x, size.y, 1);
    // Un peu sous la pièce, pour que la grille ne scintille pas contre la base d'un solide.
    this.grid.place(this.bounds.getCenter(new THREE.Vector3()), reach * 1.4, this.bounds.min.z - reach * 0.002);
    this.applySection();
    if (resetCamera) this.view("iso", false);
    else this.requestRender();
  }

  clear(): void {
    this.removeMesh();
    this.requestRender();
  }

  private removeMesh(): void {
    this.cap.setSolid(null);
    this.removeEdges();
    if (this.mesh) {
      this.scene.remove(this.mesh);
      this.mesh.geometry.dispose();
      this.mesh.material.dispose();
      this.mesh = null;
    }
  }

  // --- Affichage --------------------------------------------------------------------------

  private material(): SurfaceMaterial {
    const lit = this.mode === "shaded" || this.mode === "shadedEdges";
    const options = {
      vertexColors: true,
      side: THREE.DoubleSide,
      clippingPlanes: this.section ? this.clip : null,
      // Le maillage recule d'un cheveu : les contours dessinés dessus restent nets.
      polygonOffset: true,
      polygonOffsetFactor: 1,
      polygonOffsetUnits: 1,
    };
    return lit
      ? new THREE.MeshLambertMaterial({ ...options, flatShading: true })
      : new THREE.MeshBasicMaterial({ ...options, wireframe: this.mode === "wireframe" });
  }

  setDisplayMode(mode: DisplayMode): void {
    this.mode = mode;
    this.replaceMaterial();
    this.updateEdges();
    this.requestRender();
  }

  private replaceMaterial(): void {
    if (!this.mesh) return;
    this.mesh.material.dispose();
    this.mesh.material = this.material();
  }

  setGridVisible(visible: boolean): void {
    this.grid.mesh.visible = visible;
    this.requestRender();
  }

  /**
   * Contours de la surface mesurée (bord extérieur et trous), et de la base d'un solide. Les arêtes
   * « vives » d'un relevé bruité couvriraient toute la surface : elles ne sont pas tracées.
   */
  private updateEdges(): void {
    this.removeEdges();
    if (this.mode !== "shadedEdges" || !this.mesh) return;
    const geometry = this.mesh.geometry;
    const index = geometry.getIndex()!.array;
    const position = geometry.getAttribute("position");
    // Dans un solide, la première moitié des sommets est la surface, la seconde la base.
    const top = this.solid ? position.count / 2 : position.count;
    const directed = new Set<number>();
    for (let i = 0; i < index.length; i += 3) {
      if (index[i] >= top || index[i + 1] >= top || index[i + 2] >= top) continue;
      for (let k = 0; k < 3; k++) directed.add(index[i + k] * top + index[i + ((k + 1) % 3)]);
    }
    const points: number[] = [];
    const push = (v: number) => points.push(position.getX(v), position.getY(v), position.getZ(v));
    const corners = new Set<number>();
    for (const key of directed) {
      const start = Math.floor(key / top), end = key % top;
      if (directed.has(end * top + start)) continue;
      push(start);
      push(end);
      if (this.solid) {
        push(start + top);
        push(end + top);
        corners.add(start);
      }
    }
    if (this.solid) {
      // Arêtes verticales aux quatre coins de la grille quand ils sont mesurés.
      const { min, max } = this.bounds;
      for (const v of corners) {
        const x = position.getX(v), y = position.getY(v);
        if ((x === min.x || x === max.x) && (y === min.y || y === max.y)) {
          push(v);
          push(v + top);
        }
      }
    }
    const lines = new THREE.BufferGeometry();
    lines.setAttribute("position", new THREE.Float32BufferAttribute(points, 3));
    this.edges = new THREE.LineSegments(lines,
      new THREE.LineBasicMaterial({ color: 0x1a1a1a, clippingPlanes: this.section ? this.clip : null }));
    this.scene.add(this.edges);
  }

  private removeEdges(): void {
    if (!this.edges) return;
    this.scene.remove(this.edges);
    this.edges.geometry.dispose();
    (this.edges.material as THREE.Material).dispose();
    this.edges = null;
  }

  // --- Coupe ------------------------------------------------------------------------------

  /** Effet d'affichage seulement : la grille, les statistiques et les exports restent entiers. */
  setSection(section: Section | null): void {
    const toggled = (section === null) !== (this.section === null);
    this.section = section;
    this.applySection();
    if (toggled) {
      this.replaceMaterial();
      this.updateEdges();
    }
    this.requestRender();
  }

  /** Position du plan de coupe dans la scène (mm pour Scan et Index, hauteur Z sinon). */
  sectionPosition(): number | null {
    if (!this.section || !this.mesh) return null;
    const axis = AXIS_INDEX[this.section.axis];
    const low = this.bounds.min.getComponent(axis), high = this.bounds.max.getComponent(axis);
    return low + (high - low) * this.section.ratio;
  }

  private applySection(): void {
    const position = this.sectionPosition();
    if (position === null) return;
    const axis = AXIS_INDEX[this.section!.axis];
    // Par défaut le côté des grandes coordonnées est masqué.
    const side = this.section!.flipped ? 1 : -1;
    const normal = new THREE.Vector3().setComponent(axis, side);
    this.clip[0].set(normal, -side * position);
  }

  // --- Caméra -----------------------------------------------------------------------------

  setProjection(projection: Projection): void {
    const next = projection === "perspective" ? this.perspective : this.orthographic;
    if (next === this.camera) return;
    this.stopAnimation();
    const target = this.controls.target;
    const offset = this.camera.position.clone().sub(target);
    const tangent = Math.tan(THREE.MathUtils.degToRad(FOV / 2));
    // La pièce garde la même taille apparente d'une projection à l'autre.
    if (next === this.perspective) {
      offset.setLength(this.halfHeight / this.orthographic.zoom / tangent);
      this.perspective.zoom = 1;
    } else {
      this.halfHeight = (offset.length() * tangent) / this.perspective.zoom;
      this.orthographic.zoom = 1;
      offset.setLength(this.radius() * 4);
    }
    next.position.copy(target).add(offset);
    next.lookAt(target);
    this.camera = next;
    this.controls.object = next;
    this.controls.update();
    this.resize();
    // Vue encore cadrée : la pièce est recadrée, la perspective agrandissant les parties proches.
    if (this.framed) this.fit();
  }

  view(name: StandardView, animated = true): void {
    const direction = new THREE.Vector3(...VIEWS[name]);
    if (animated) this.lookFrom(direction);
    else this.frameView(this.orientation(direction));
  }

  /** Recadre la pièce sans changer la direction du regard. */
  fit(): void {
    this.stopAnimation();
    this.frameView(this.camera.position.clone().sub(this.controls.target).normalize());
  }

  /**
   * Direction utilisable avec un axe Z toujours vertical : une vue exactement verticale est
   * inclinée d'un angle invisible, avec Scan vers la droite.
   */
  private orientation(direction: THREE.Vector3): THREE.Vector3 {
    const unit = direction.clone().normalize();
    if (Math.hypot(unit.x, unit.y) < 1e-4) unit.set(0, -1e-4, Math.sign(unit.z)).normalize();
    return unit;
  }

  /** Transition animée vers une direction, en tournant autour de l'axe vertical. */
  private lookFrom(direction: THREE.Vector3): void {
    if (!this.mesh) return;
    this.stopAnimation();
    const goal = this.orientation(direction);
    const offset = this.camera.position.clone().sub(this.controls.target);
    const distance = offset.length();
    const angles = (v: THREE.Vector3) => ({ azimuth: Math.atan2(v.y, v.x), polar: Math.acos(THREE.MathUtils.clamp(v.z, -1, 1)) });
    const from = angles(offset.clone().normalize());
    const to = angles(goal);
    // Chemin le plus court autour de l'axe vertical.
    const turn = Math.atan2(Math.sin(to.azimuth - from.azimuth), Math.cos(to.azimuth - from.azimuth));
    const started = performance.now();
    const step = (time: number) => {
      const progress = THREE.MathUtils.clamp((time - started) / ANIMATION_MS, 0, 1);
      const eased = 1 - (1 - progress) ** 3;
      const azimuth = from.azimuth + turn * eased;
      const polar = from.polar + (to.polar - from.polar) * eased;
      this.camera.position.set(Math.sin(polar) * Math.cos(azimuth), Math.sin(polar) * Math.sin(azimuth), Math.cos(polar))
        .multiplyScalar(distance).add(this.controls.target);
      this.camera.lookAt(this.controls.target);
      this.controls.update();
      this.requestRender();
      this.animation = progress < 1 ? requestAnimationFrame(step) : 0;
      // La transition terminée, la pièce est recadrée dans la nouvelle vue.
      if (progress >= 1) this.frameView(goal);
    };
    this.animation = requestAnimationFrame(step);
  }

  private stopAnimation(): void {
    cancelAnimationFrame(this.animation);
    this.animation = 0;
  }

  private radius(): number {
    return Math.max(this.bounds.getSize(new THREE.Vector3()).length() / 2, 1);
  }

  private frameView(direction: THREE.Vector3): void {
    if (!this.mesh) return;
    const center = this.bounds.getCenter(new THREE.Vector3());
    const radius = this.radius();
    this.controls.target.copy(center);
    this.camera.position.copy(center).addScaledVector(direction, radius * 4);
    this.camera.lookAt(center);
    this.camera.updateMatrixWorld();
    // Cadrage sur les coins de la boîte, exprimés dans le repère de l'écran.
    const rotation = this.camera.quaternion.clone().invert();
    const corners = Array.from({ length: 8 }, (_, i) => new THREE.Vector3(
      i & 1 ? this.bounds.max.x : this.bounds.min.x,
      i & 2 ? this.bounds.max.y : this.bounds.min.y,
      i & 4 ? this.bounds.max.z : this.bounds.min.z,
    ).sub(center).applyQuaternion(rotation));
    const aspect = this.aspect();
    if (this.camera === this.perspective) {
      const tangent = Math.tan(THREE.MathUtils.degToRad(FOV / 2));
      // Distance à laquelle chaque coin tient dans le champ, en hauteur et en largeur.
      const distance = Math.max(...corners.map((c) =>
        c.z + Math.max(Math.abs(c.y), Math.abs(c.x) / aspect) / tangent));
      this.camera.position.copy(center).addScaledVector(direction, Math.max(1.08 * distance, radius * 0.1));
    } else {
      this.halfHeight = 1.08 * Math.max(...corners.map((c) => Math.max(Math.abs(c.y), Math.abs(c.x) / aspect)), 1e-3);
    }
    this.camera.zoom = 1;
    this.controls.update();
    this.framed = true;
    this.resize();
  }

  /** Double-clic : le point touché devient le centre de rotation et sa mesure est annoncée. */
  private pick(event: MouseEvent): void {
    if (!this.mesh) return;
    const rect = this.renderer.domElement.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((event.clientX - rect.left) / rect.width) * 2 - 1,
      -((event.clientY - rect.top) / rect.height) * 2 + 1,
    );
    this.camera.updateMatrixWorld();
    const raycaster = new THREE.Raycaster();
    raycaster.setFromCamera(pointer, this.camera);
    // La partie masquée par la coupe n'existe pas pour la souris.
    const hit = raycaster.intersectObject(this.mesh, false)
      .find((h) => !this.section || this.clip[0].distanceToPoint(h.point) >= -1e-4);
    if (!hit?.face) return;
    this.stopAnimation();
    const shift = hit.point.clone().sub(this.controls.target);
    this.camera.position.add(shift);
    this.controls.target.add(shift);
    this.controls.update();
    this.requestRender();
    // Le sommet le plus proche porte la valeur mesurée ; le point touché est interpolé.
    const position = this.mesh.geometry.getAttribute("position");
    const at = (v: number) => new THREE.Vector3().fromBufferAttribute(position, v);
    const closest = [hit.face.a, hit.face.b, hit.face.c]
      .sort((a, b) => at(a).distanceToSquared(hit.point) - at(b).distanceToSquared(hit.point))[0];
    // Sur la face plane d'un solide, la mesure est celle du point de la surface à l'aplomb.
    const half = position.count / 2;
    const measured = at(this.solid && closest >= half ? closest - half : closest);
    this.onPick({ scan: measured.x, index: measured.y, z: measured.z });
  }

  // --- Rendu ------------------------------------------------------------------------------

  private aspect(): number {
    return Math.max(this.container.clientWidth, 1) / Math.max(this.container.clientHeight, 1);
  }

  private resize(): void {
    if (this.container.clientWidth === 0) return;
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    this.renderer.setSize(this.container.clientWidth, this.container.clientHeight);
    const halfWidth = this.halfHeight * this.aspect();
    Object.assign(this.orthographic, { left: -halfWidth, right: halfWidth, top: this.halfHeight, bottom: -this.halfHeight });
    this.perspective.aspect = this.aspect();
    this.orthographic.updateProjectionMatrix();
    this.perspective.updateProjectionMatrix();
    this.requestRender();
  }

  private requestRender(): void {
    this.frame ||= requestAnimationFrame(() => this.render());
  }

  private render(): void {
    cancelAnimationFrame(this.frame);
    this.frame = 0;
    if (this.container.clientWidth === 0) return;
    const camera = this.camera;
    const distance = camera.position.distanceTo(this.controls.target);
    // Plans proche et lointain suivant la distance : précision de profondeur à tous les zooms.
    const reach = distance + this.radius() * 4;
    camera.near = camera === this.perspective ? Math.max(distance - this.radius() * 3, reach * 1e-4) : 0.1;
    camera.far = reach + this.radius() * 4;
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();

    const screen = (column: number) => new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, column);
    this.headlight.position.copy(this.controls.target)
      .addScaledVector(screen(2), distance * HEADLIGHT.back)
      .addScaledVector(screen(1), distance * HEADLIGHT.up)
      .addScaledVector(screen(0), distance * HEADLIGHT.right);
    this.headlight.target.position.copy(this.controls.target);
    this.headlight.target.updateMatrixWorld();

    const visibleHeight = camera instanceof THREE.OrthographicCamera
      ? (camera.top - camera.bottom) / camera.zoom
      : (2 * distance * Math.tan(THREE.MathUtils.degToRad(FOV / 2))) / camera.zoom;
    const worldPerPixel = visibleHeight / Math.max(this.container.clientHeight, 1);
    this.grid.update(worldPerPixel, this.renderer.getPixelRatio());
    this.cap.update(this.section && this.mesh ? this.clip[0] : null, this.bounds, worldPerPixel);
    this.renderer.render(this.scene, camera);
    this.cube.update(camera);
  }

  image(): string {
    this.render();
    return this.renderer.domElement.toDataURL("image/png");
  }
}
