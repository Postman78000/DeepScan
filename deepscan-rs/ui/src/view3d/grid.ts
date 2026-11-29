// Grille adaptative reprise de Forma.3D, ici horizontale (plan Scan × Index).
// Petits carreaux et grands carreaux dix fois plus grands ; le pas suit le zoom par puissances
// de 10 (en mm). Les traits restent calés sur l'origine Scan = 0, Index = 0.
import * as THREE from "three";

/** Taille visée d'un petit carreau : entre le dixième de cette valeur et elle (pixels). */
const TARGET_PIXELS = 60;

const vertexShader = /* glsl */ `
varying vec3 vWorld;
void main() {
  vec4 world = modelMatrix * vec4(position, 1.0);
  vWorld = world.xyz;
  gl_Position = projectionMatrix * viewMatrix * world;
}`;

const fragmentShader = /* glsl */ `
uniform float uStep;
uniform float uFade;
uniform vec3 uCenter;
uniform float uRadius;
uniform float uPixelRatio;
varying vec3 vWorld;

// Couverture (0..1) d'une famille de traits d'espacement s, de largeur 'width' pixels.
float lineCoverage(vec2 coord, float s, float width) {
  vec2 g = coord / s;
  vec2 w = max(fwidth(g), vec2(1e-6));
  vec2 d = abs(fract(g - 0.5) - 0.5) / w;
  float l = min(d.x, d.y);
  // Traits trop serrés à l'écran (vue rasante) : effacés pour éviter le moiré.
  float density = 1.0 - smoothstep(0.1, 0.32, max(w.x, w.y));
  return (1.0 - smoothstep(width * 0.5, width * 0.5 + 1.0, l)) * density;
}

void main() {
  float t = smoothstep(0.5, 0.9, uFade);
  float fine = lineCoverage(vWorld.xy, uStep, uPixelRatio) * (1.0 - t) * 0.22;
  float middle = lineCoverage(vWorld.xy, uStep * 10.0, mix(2.0, 1.0, t) * uPixelRatio) * mix(0.5, 0.22, t);
  float coarse = lineCoverage(vWorld.xy, uStep * 100.0, 2.0 * uPixelRatio) * 0.5;
  float alpha = max(fine, max(middle, coarse));
  alpha *= 1.0 - smoothstep(uRadius * 0.7, uRadius, distance(vWorld, uCenter));
  if (alpha < 0.003) discard;
  gl_FragColor = vec4(0.38, 0.41, 0.45, alpha);
}`;

export class AdaptiveGrid {
  private material = new THREE.ShaderMaterial({
    vertexShader,
    fragmentShader,
    transparent: true,
    depthWrite: false,
    side: THREE.DoubleSide,
    uniforms: {
      uStep: { value: 1 },
      uFade: { value: 0 },
      uCenter: { value: new THREE.Vector3() },
      uRadius: { value: 1 },
      uPixelRatio: { value: 1 },
    },
  });
  readonly mesh = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), this.material);

  constructor() {
    this.mesh.frustumCulled = false;
  }

  /** Disque de grille sous la pièce, centré sur elle, à la hauteur `z`. */
  place(center: THREE.Vector3, radius: number, z: number): void {
    this.mesh.position.set(center.x, center.y, z);
    this.mesh.scale.set(radius * 2, radius * 2, 1);
    (this.material.uniforms.uCenter.value as THREE.Vector3).set(center.x, center.y, z);
    this.material.uniforms.uRadius.value = radius;
  }

  /** `worldPerPixel` : taille d'un pixel écran à la distance du point visé (mm). */
  update(worldPerPixel: number, pixelRatio: number): void {
    const exponent = Math.log10(Math.max(worldPerPixel, 1e-9) * TARGET_PIXELS);
    const base = Math.floor(exponent + 1e-9);
    this.material.uniforms.uStep.value = 10 ** base;
    this.material.uniforms.uFade.value = THREE.MathUtils.clamp(exponent - base, 0, 1);
    this.material.uniforms.uPixelRatio.value = pixelRatio;
  }
}
