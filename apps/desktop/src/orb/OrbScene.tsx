/**
 * Holographic orb scene (R3F + own GLSL, WebGL2). Loaded lazily by `Orb`.
 * Layers: membrane (noise-displaced, fresnel + flowing bands), two counter-rotating shells,
 * core glow billboard, instanced particles. All uniforms ease toward `ORB_TARGETS[state]`.
 */
import { Canvas, useFrame, useThree } from "@react-three/fiber";
import { useEffect, useMemo, useRef } from "react";
import * as THREE from "three";
import { followsAudio, ORB_TARGETS, orbAudio, orbFrameRate, SILENT, withAudio, type OrbState, type OrbTargets } from "./orbState";

export type OrbQuality = "low" | "medium" | "high";

const PARTICLES: Record<OrbQuality, number> = { low: 500, medium: 1400, high: 2800 };
const DETAIL: Record<OrbQuality, number> = { low: 24, medium: 40, high: 64 };

/** Shared, eased uniform values (one object per canvas). */
interface Live extends OrbTargets {
  time: number;
}

const NOISE = /* glsl */ `
float hash(vec3 p) {
  p = fract(p * 0.3183099 + vec3(0.71, 0.113, 0.419));
  p *= 17.0;
  return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float vnoise(vec3 x) {
  vec3 i = floor(x);
  vec3 f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(hash(i + vec3(0,0,0)), hash(i + vec3(1,0,0)), f.x),
                 mix(hash(i + vec3(0,1,0)), hash(i + vec3(1,1,0)), f.x), f.y),
             mix(mix(hash(i + vec3(0,0,1)), hash(i + vec3(1,0,1)), f.x),
                 mix(hash(i + vec3(0,1,1)), hash(i + vec3(1,1,1)), f.x), f.y), f.z);
}
float fbm(vec3 p) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 4; i++) { v += a * vnoise(p); p *= 2.03; a *= 0.5; }
  return v;
}
`;

const PALETTE = /* glsl */ `
uniform float uViolet;
uniform float uAmber;
vec3 baseColor() {
  vec3 cyan = vec3(0.32, 0.85, 1.0);
  vec3 violet = vec3(0.66, 0.55, 1.0);
  return mix(cyan, violet, uViolet);
}
vec3 rimColor() {
  return mix(vec3(0.55, 0.95, 1.0), vec3(1.0, 0.68, 0.25), uAmber);
}
`;

const membraneVert = /* glsl */ `
uniform float uTime;
uniform float uEnergy;
varying vec3 vNormal;
varying vec3 vView;
varying float vDisp;
${NOISE}
void main() {
  vec3 p = position;
  float n = fbm(normal * 2.2 + vec3(0.0, uTime * 0.35, uTime * 0.2));
  float disp = (n - 0.5) * 0.22 * uEnergy;
  p += normal * disp;
  vDisp = n;
  vec4 mv = modelViewMatrix * vec4(p, 1.0);
  vNormal = normalize(normalMatrix * normal);
  vView = normalize(-mv.xyz);
  gl_Position = projectionMatrix * mv;
}
`;

const membraneFrag = /* glsl */ `
uniform float uTime;
uniform float uGlow;
varying vec3 vNormal;
varying vec3 vView;
varying float vDisp;
${PALETTE}
void main() {
  float fres = pow(1.0 - max(dot(vNormal, vView), 0.0), 2.4);
  float bands = 0.5 + 0.5 * sin(vDisp * 26.0 - uTime * 2.2);
  bands = smoothstep(0.75, 1.0, bands);
  vec3 col = baseColor() * (0.25 + bands * 0.9) + rimColor() * fres * 1.2;
  float alpha = clamp(fres * 0.85 + bands * 0.22, 0.0, 1.0) * uGlow;
  gl_FragColor = vec4(col * uGlow, alpha);
}
`;

const shellFrag = /* glsl */ `
uniform float uGlow;
varying vec3 vNormal;
varying vec3 vView;
${PALETTE}
void main() {
  float fres = pow(1.0 - max(dot(vNormal, vView), 0.0), 3.0);
  gl_FragColor = vec4(mix(baseColor(), rimColor(), 0.5) * fres * uGlow, fres * 0.55 * uGlow);
}
`;

const shellVert = /* glsl */ `
varying vec3 vNormal;
varying vec3 vView;
void main() {
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vNormal = normalize(normalMatrix * normal);
  vView = normalize(-mv.xyz);
  gl_Position = projectionMatrix * mv;
}
`;

const coreVert = /* glsl */ `
varying vec2 vUv;
void main() {
  vUv = uv;
  // Billboard: keep the quad facing the camera.
  vec4 mv = modelViewMatrix * vec4(0.0, 0.0, 0.0, 1.0);
  mv.xy += position.xy;
  gl_Position = projectionMatrix * mv;
}
`;

const coreFrag = /* glsl */ `
uniform float uGlow;
uniform float uPulse;
uniform float uTime;
varying vec2 vUv;
${PALETTE}
void main() {
  float d = length(vUv - 0.5) * 2.0;
  float pulse = uPulse > 0.0 ? 0.85 + 0.15 * sin(uTime * uPulse * 6.2831) : 1.0;
  float hot = exp(-d * d * 18.0) * 1.6;
  float halo = exp(-d * 3.2) * 0.55;
  vec3 col = vec3(1.0) * hot + baseColor() * halo;
  gl_FragColor = vec4(col * uGlow * pulse, (hot + halo) * uGlow);
}
`;

const particleVert = /* glsl */ `
uniform float uTime;
uniform float uSpeed;
uniform float uEnergy;
uniform float uPixelRatio;
attribute float aSeed;
varying float vFade;
void main() {
  vec3 p = position;
  float a = uTime * uSpeed * (0.15 + aSeed * 0.35);
  float c = cos(a), s = sin(a);
  p.xz = mat2(c, -s, s, c) * p.xz;
  p *= 1.0 + 0.06 * uEnergy * sin(uTime * 1.3 + aSeed * 40.0);
  vec4 mv = modelViewMatrix * vec4(p, 1.0);
  gl_PointSize = (1.2 + aSeed * 2.2) * uPixelRatio * (3.0 / -mv.z);
  vFade = 0.35 + 0.65 * fract(aSeed * 13.7 + uTime * 0.05);
  gl_Position = projectionMatrix * mv;
}
`;

const particleFrag = /* glsl */ `
uniform float uGlow;
varying float vFade;
${PALETTE}
void main() {
  float d = length(gl_PointCoord - 0.5);
  if (d > 0.5) discard;
  float a = smoothstep(0.5, 0.0, d) * vFade * uGlow;
  gl_FragColor = vec4(baseColor() * 1.2, a);
}
`;

function uniformSet(names: string[]): Record<string, THREE.IUniform<number>> {
  return Object.fromEntries(names.map((n) => [n, { value: 0 }]));
}

const ALL = ["uTime", "uEnergy", "uSpeed", "uGlow", "uViolet", "uAmber", "uPulse", "uPixelRatio"];

function apply(mat: THREE.ShaderMaterial | null, live: Live, pixelRatio: number) {
  if (!mat) return;
  const u = mat.uniforms;
  if (u.uTime) u.uTime.value = live.time;
  if (u.uEnergy) u.uEnergy.value = live.energy;
  if (u.uSpeed) u.uSpeed.value = live.speed;
  if (u.uGlow) u.uGlow.value = live.glow;
  if (u.uViolet) u.uViolet.value = live.violet;
  if (u.uAmber) u.uAmber.value = live.amber;
  if (u.uPulse) u.uPulse.value = live.pulse;
  if (u.uPixelRatio) u.uPixelRatio.value = pixelRatio;
}

function particlesGeometry(count: number): THREE.BufferGeometry {
  const pos = new Float32Array(count * 3);
  const seed = new Float32Array(count);
  // Deterministic layout (no Math.random) so renders are reproducible.
  for (let i = 0; i < count; i++) {
    const t = (i + 0.5) / count;
    const phi = Math.acos(1 - 2 * t);
    const theta = Math.PI * (1 + Math.sqrt(5)) * i;
    const r = 1.12 + 0.3 * ((Math.sin(i * 12.9898) * 43758.5453) % 1 + 1) % 1;
    pos[i * 3] = r * Math.sin(phi) * Math.cos(theta);
    pos[i * 3 + 1] = r * Math.cos(phi);
    pos[i * 3 + 2] = r * Math.sin(phi) * Math.sin(theta);
    seed[i] = ((Math.sin(i * 78.233) * 12345.678) % 1 + 1) % 1;
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.setAttribute("aSeed", new THREE.BufferAttribute(seed, 1));
  return g;
}

function OrbBody({ state, quality }: { state: OrbState; quality: OrbQuality }) {
  const live = useRef<Live>({ ...ORB_TARGETS[state], time: 0 });
  const group = useRef<THREE.Group>(null);
  const shellA = useRef<THREE.Mesh>(null);
  const shellB = useRef<THREE.Mesh>(null);
  const mats = useRef<(THREE.ShaderMaterial | null)[]>([]);
  const pixelRatio = useThree((s) => s.viewport.dpr);
  const particles = useMemo(() => particlesGeometry(PARTICLES[quality]), [quality]);
  const u = useMemo(
    () => ({ membrane: uniformSet(ALL), shellA: uniformSet(ALL), shellB: uniformSet(ALL), core: uniformSet(ALL), dust: uniformSet(ALL) }),
    [],
  );
  useEffect(() => () => particles.dispose(), [particles]);

  useFrame((_, rawDelta) => {
    const dt = Math.min(rawDelta, 0.1);
    const l = live.current;
    const target = withAudio(ORB_TARGETS[state], followsAudio(state) ? orbAudio.current : SILENT);
    // Audio-driven states react fast (~100 ms); state changes settle in ~400 ms.
    const k = 1 - Math.exp(-dt * (followsAudio(state) ? 20 : 6));
    l.energy += (target.energy - l.energy) * k;
    l.speed += (target.speed - l.speed) * k;
    l.glow += (target.glow - l.glow) * k;
    l.scale += (target.scale - l.scale) * k;
    l.violet += (target.violet - l.violet) * k;
    l.amber += (target.amber - l.amber) * k;
    l.pulse = target.pulse;
    l.time += dt * (0.4 + l.speed);
    const breathe = 1 + l.scale + Math.sin(l.time * 0.9) * 0.015;
    group.current?.scale.setScalar(breathe);
    if (shellA.current) shellA.current.rotation.y += dt * 0.12 * l.speed;
    if (shellB.current) shellB.current.rotation.x -= dt * 0.09 * l.speed;
    for (const m of mats.current) apply(m, l, pixelRatio);
  });

  const setMat = (i: number) => (m: THREE.ShaderMaterial | null) => {
    mats.current[i] = m;
  };
  const additive = { transparent: true, depthWrite: false, blending: THREE.AdditiveBlending } as const;

  return (
    <group ref={group}>
      <mesh>
        <icosahedronGeometry args={[1, DETAIL[quality]]} />
        <shaderMaterial ref={setMat(0)} uniforms={u.membrane} vertexShader={membraneVert} fragmentShader={membraneFrag} {...additive} />
      </mesh>
      <mesh ref={shellA} scale={0.72}>
        <icosahedronGeometry args={[1, 6]} />
        <shaderMaterial ref={setMat(1)} uniforms={u.shellA} vertexShader={shellVert} fragmentShader={shellFrag} wireframe {...additive} />
      </mesh>
      <mesh ref={shellB} scale={0.5}>
        <icosahedronGeometry args={[1, 3]} />
        <shaderMaterial ref={setMat(2)} uniforms={u.shellB} vertexShader={shellVert} fragmentShader={shellFrag} wireframe {...additive} />
      </mesh>
      <mesh>
        <planeGeometry args={[1.3, 1.3]} />
        <shaderMaterial ref={setMat(3)} uniforms={u.core} vertexShader={coreVert} fragmentShader={coreFrag} {...additive} />
      </mesh>
      <points geometry={particles}>
        <shaderMaterial ref={setMat(4)} uniforms={u.dust} vertexShader={particleVert} fragmentShader={particleFrag} {...additive} />
      </points>
    </group>
  );
}

/** Drives calm states at a low frame rate and stops rendering while the window is hidden. */
function FramePacer({ state }: { state: OrbState }) {
  const invalidate = useThree((s) => s.invalidate);
  const setFrameloop = useThree((s) => s.setFrameloop);
  useEffect(() => {
    const rate = orbFrameRate(state);
    let timer: ReturnType<typeof setInterval> | null = null;
    const start = () => {
      if (document.hidden) {
        setFrameloop("never");
        return;
      }
      if (rate === "full") {
        setFrameloop("always");
      } else {
        setFrameloop("demand");
        timer = setInterval(() => invalidate(), 1000 / rate);
      }
    };
    const stop = () => {
      if (timer) clearInterval(timer);
      timer = null;
    };
    const onVisibility = () => {
      stop();
      start();
    };
    start();
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      stop();
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [state, invalidate, setFrameloop]);
  return null;
}

export default function OrbScene({ state, quality }: { state: OrbState; quality: OrbQuality }) {
  return (
    <Canvas
      frameloop="demand"
      dpr={[1, 1.5]}
      camera={{ position: [0, 0, 4.4], fov: 40 }}
      gl={{ antialias: true, alpha: true, powerPreference: "low-power" }}
    >
      <FramePacer state={state} />
      <OrbBody state={state} quality={quality} />
    </Canvas>
  );
}
