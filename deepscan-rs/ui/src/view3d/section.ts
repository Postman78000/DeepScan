// Surface de coupe hachurée, d'après Forma.3D (sectionCaps.ts). Le volume fermé est dessiné dans
// le seul tampon de stencil, découpé par le plan : faces arrière +1, faces avant −1. Là où le
// compte n'est pas nul, le plan traverse la matière et une surface hachurée ferme la section.
// Hachures grises : des couleurs vives se confondraient avec celles de la palette.
import * as THREE from "three";

const vertexShader = /* glsl */ `
varying vec3 vWorld;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  gl_Position = projectionMatrix * viewMatrix * world;
}`;

const fragmentShader = /* glsl */ `
uniform vec3 uU;
uniform vec3 uV;
uniform float uWidth;
varying vec3 vWorld;
void main() {
  // Bandes à 45° dans le plan de coupe, motif ancré dans la scène.
  float s = (dot(vWorld, uU) + dot(vWorld, uV)) * 0.7071 / (2.0 * uWidth);
  float wave = abs(fract(s) - 0.5) * 2.0;
  float edge = max(fwidth(wave), 1e-4);
  float dark = smoothstep(0.5 - edge, 0.5 + edge, wave);
  gl_FragColor = vec4(mix(vec3(0.80), vec3(0.34), dark), 1.0);
}`;

export class SectionCap {
  readonly group = new THREE.Group();
  private stencils: THREE.Mesh[] = [];
  private stencilMaterials: THREE.MeshBasicMaterial[];
  private material = new THREE.ShaderMaterial({
    vertexShader,
    fragmentShader,
    uniforms: {
      uU: { value: new THREE.Vector3(1, 0, 0) },
      uV: { value: new THREE.Vector3(0, 1, 0) },
      uWidth: { value: 1 },
    },
    side: THREE.DoubleSide,
    stencilWrite: true,
    stencilRef: 0,
    stencilFunc: THREE.NotEqualStencilFunc,
    stencilFail: THREE.ReplaceStencilOp,
    stencilZFail: THREE.ReplaceStencilOp,
    stencilZPass: THREE.ReplaceStencilOp,
  });
  private cap = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), this.material);

  /** `clip` : tableau des plans de découpe partagé avec le maillage (mis à jour sur place). */
  constructor(clip: THREE.Plane[]) {
    const material = (side: THREE.Side, operation: THREE.StencilOp) => new THREE.MeshBasicMaterial({
      side, colorWrite: false, depthWrite: false, depthTest: false, clippingPlanes: clip,
      stencilWrite: true, stencilFunc: THREE.AlwaysStencilFunc,
      stencilFail: operation, stencilZFail: operation, stencilZPass: operation,
    });
    this.stencilMaterials = [
      material(THREE.BackSide, THREE.IncrementWrapStencilOp),
      material(THREE.FrontSide, THREE.DecrementWrapStencilOp),
    ];
    this.cap.renderOrder = 2;
    this.group.add(this.cap);
    this.group.visible = false;
  }

  /** `null` : pas de volume fermé, la coupe reste ouverte. La géométrie reste la propriété du maillage. */
  setSolid(geometry: THREE.BufferGeometry | null): void {
    this.stencils.forEach((mesh) => this.group.remove(mesh));
    this.stencils = geometry
      ? this.stencilMaterials.map((material) => {
          const mesh = new THREE.Mesh(geometry, material);
          mesh.renderOrder = 1;
          this.group.add(mesh);
          return mesh;
        })
      : [];
  }

  update(plane: THREE.Plane | null, bounds: THREE.Box3, worldPerPixel: number): void {
    this.group.visible = plane !== null && this.stencils.length > 0;
    if (!plane || !this.group.visible) return;
    const normal = plane.normal.clone().normalize();
    const helper = Math.abs(normal.z) < 0.9 ? new THREE.Vector3(0, 0, 1) : new THREE.Vector3(1, 0, 0);
    const u = helper.cross(normal).normalize();
    const v = normal.clone().cross(u).normalize();
    const size = Math.max(bounds.getSize(new THREE.Vector3()).length() * 1.2, 1);
    this.cap.position.copy(plane.projectPoint(bounds.getCenter(new THREE.Vector3()), new THREE.Vector3()));
    this.cap.quaternion.setFromRotationMatrix(new THREE.Matrix4().makeBasis(u, v, normal));
    this.cap.scale.set(size, size, 1);
    this.material.uniforms.uU.value.copy(u);
    this.material.uniforms.uV.value.copy(v);
    // Environ 9 pixels par bande, par paliers de puissances de 2 pour que le motif reste stable.
    this.material.uniforms.uWidth.value = 2 ** Math.round(Math.log2(9 * Math.max(worldPerPixel, 1e-6)));
  }
}
