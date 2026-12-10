<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { t } from "../i18n";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { STLLoader } from "three/examples/jsm/loaders/STLLoader.js";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { ComponentDto } from "../api";

const props = defineProps<{
  /** Absolute path of the generated STL. */
  stlPath: string | null;
  /** Board footprint + parts, drawn until an STL exists. */
  footprint: { board: { w: number; d: number }; parts: ComponentDto[] } | null;
}>();

const host = ref<HTMLDivElement | null>(null);
const status = ref<"idle" | "loading" | "ready" | "error">("idle");
const message = ref("");

const renderer = shallowRef<THREE.WebGLRenderer | null>(null);
const scene = shallowRef<THREE.Scene | null>(null);
const camera = shallowRef<THREE.PerspectiveCamera | null>(null);
const controls = shallowRef<OrbitControls | null>(null);
const content = shallowRef<THREE.Group | null>(null);
const gizmoRef = shallowRef<THREE.Group | null>(null);

function disposeGizmo() {
  const g = gizmoRef.value;
  if (!g) return;
  g.traverse((obj) => {
    const mesh = obj as THREE.Mesh;
    if (mesh.geometry) mesh.geometry.dispose();
    const material = mesh.material as THREE.Material | THREE.Material[] | undefined;
    if (Array.isArray(material)) material.forEach((m) => m.dispose());
    else material?.dispose();
  });
  scene.value?.remove(g);
  gizmoRef.value = null;
}
let observer: ResizeObserver | null = null;
let frame = 0;

function disposeContent() {
  const group = content.value;
  if (!group) return;
  group.traverse((obj) => {
    const mesh = obj as THREE.Mesh;
    if (mesh.geometry) mesh.geometry.dispose();
    const material = mesh.material as THREE.Material | THREE.Material[] | undefined;
    if (Array.isArray(material)) material.forEach((m) => m.dispose());
    else material?.dispose();
  });
  scene.value?.remove(group);
  content.value = null;
}

function fitCamera(box: THREE.Box3) {
  const cam = camera.value;
  const ctl = controls.value;
  if (!cam || !ctl) return;
  const size = box.getSize(new THREE.Vector3());
  const center = box.getCenter(new THREE.Vector3());
  const radius = Math.max(size.x, size.y, size.z) * 0.5 || 20;
  const dist = radius / Math.tan((cam.fov * Math.PI) / 360) * 1.9;
  cam.position.set(center.x + dist * 0.62, center.y - dist * 0.78, center.z + dist * 0.72);
  cam.near = Math.max(0.1, dist / 200);
  cam.far = dist * 12;
  cam.updateProjectionMatrix();
  ctl.target.copy(center);
  ctl.update();
}

function addLights(s: THREE.Scene) {
  s.add(new THREE.HemisphereLight(0xcfe6ee, 0x1a2a33, 1.0));
  const key = new THREE.DirectionalLight(0xffffff, 2.1);
  key.position.set(120, -160, 220);
  s.add(key);
  const fill = new THREE.DirectionalLight(0x88c4ff, 0.8);
  fill.position.set(-180, 120, 90);
  s.add(fill);
  const rim = new THREE.DirectionalLight(0x51e0b8, 0.5);
  rim.position.set(0, 200, -60);
  s.add(rim);
}

function buildGrid(size: number) {
  const grid = new THREE.GridHelper(size, Math.max(4, Math.round(size / 10)), 0x2b4149, 0x1d2c33);
  (grid.material as THREE.Material).transparent = true;
  (grid.material as THREE.Material).opacity = 0.65;
  return grid;
}

function showFootprint() {
  const s = scene.value;
  if (!s || !props.footprint) return;
  disposeContent();
  disposeGizmo();
  const group = new THREE.Group();
  const { board, parts } = props.footprint;
  const outline = new THREE.LineSegments(
    new THREE.EdgesGeometry(new THREE.BoxGeometry(board.w, board.d, 0.4)),
    new THREE.LineBasicMaterial({ color: 0x3a5a66 }),
  );
  outline.position.set(0, 0, 0.2);
  group.add(outline);
  const tht = new THREE.MeshBasicMaterial({ color: 0x35c2a0, transparent: true, opacity: 0.55 });
  const smd = new THREE.MeshBasicMaterial({ color: 0xe0a34a, transparent: true, opacity: 0.38 });
  for (const p of parts) {
    const geo = new THREE.BoxGeometry(p.w, p.d, Math.max(0.6, p.h));
    const mesh = new THREE.Mesh(geo, p.tht ? tht : smd);
    mesh.position.set(p.x, p.y, Math.max(0.6, p.h) * 0.5 + 0.4);
    group.add(mesh);
  }
  s.add(group);
  content.value = group;
  fitCamera(new THREE.Box3(new THREE.Vector3(-board.w / 2, -board.d / 2, 0), new THREE.Vector3(board.w / 2, board.d / 2, 6)));
  status.value = "idle";
  message.value = "";
}

function showStl(path: string) {
  const s = scene.value;
  if (!s) return;
  status.value = "loading";
  message.value = t("viewer.loading");
  const url = convertFileSrc(path) + "?t=" + Date.now();
  new STLLoader().load(
    url,
    (geometry) => {
      disposeContent();
      geometry.computeVertexNormals();
      const group = new THREE.Group();
      const mesh = new THREE.Mesh(
        geometry,
        new THREE.MeshStandardMaterial({
          color: 0xbfd6d8,
          metalness: 0.12,
          roughness: 0.62,
          flatShading: true,
        }),
      );
      group.add(mesh);
      geometry.computeBoundingBox();
      const box = geometry.boundingBox ?? new THREE.Box3();
      const size = box.getSize(new THREE.Vector3());
      const center = box.getCenter(new THREE.Vector3());

      // The grid and the axes are scenery: they sit under the part, centred on
      // it, and are kept out of the camera fit so the part fills the view.
      disposeGizmo();
      const gizmo = new THREE.Group();
      const grid = buildGrid(Math.max(size.x, size.y) * 1.35);
      // GridHelper lies in XZ (Y-up); turn it onto the XY plane the part stands on.
      grid.rotation.x = Math.PI / 2;
      grid.position.set(center.x, center.y, box.min.z - 0.02);
      gizmo.add(grid);
      const axes = new THREE.AxesHelper(Math.max(size.x, size.y) * 0.35);
      axes.position.set(box.min.x, box.min.y, box.min.z);
      (axes.material as THREE.Material).transparent = true;
      (axes.material as THREE.Material).opacity = 0.75;
      gizmo.add(axes);
      s.add(gizmo);
      gizmoRef.value = gizmo;

      s.add(group);
      content.value = group;
      fitCamera(box.clone());
      status.value = "ready";
      message.value = "";
    },
    undefined,
    (err) => {
      status.value = "error";
      message.value = t("viewer.loadFailed") + String(err);
    },
  );
}

function resize() {
  const el = host.value;
  const r = renderer.value;
  const cam = camera.value;
  if (!el || !r || !cam) return;
  const w = el.clientWidth || 1;
  const h = el.clientHeight || 1;
  r.setSize(w, h, false);
  cam.aspect = w / h;
  cam.updateProjectionMatrix();
}

function animate() {
  frame = requestAnimationFrame(animate);
  controls.value?.update();
  const r = renderer.value;
  const s = scene.value;
  const cam = camera.value;
  if (r && s && cam) r.render(s, cam);
}

function resetView() {
  const group = content.value;
  if (!group) return;
  fitCamera(new THREE.Box3().setFromObject(group));
}

defineExpose({ resetView });

onMounted(() => {
  const el = host.value;
  if (!el) return;
  const renderer3d = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  renderer3d.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer3d.setClearColor(0x000000, 0);
  el.appendChild(renderer3d.domElement);
  const s = new THREE.Scene();
  const cam = new THREE.PerspectiveCamera(42, 1, 0.5, 8000);
  // STL from the kernel is Z-up: the part stands on the XY plane at z = 0.
  cam.up.set(0, 0, 1);
  cam.position.set(90, -120, 110);
  const ctl = new OrbitControls(cam, renderer3d.domElement);
  ctl.enableDamping = true;
  ctl.dampingFactor = 0.08;
  addLights(s);
  renderer.value = renderer3d;
  scene.value = s;
  camera.value = cam;
  controls.value = ctl;
  observer = new ResizeObserver(resize);
  observer.observe(el);
  resize();
  animate();
  if (props.stlPath) showStl(props.stlPath);
  else if (props.footprint) showFootprint();
});

onBeforeUnmount(() => {
  cancelAnimationFrame(frame);
  observer?.disconnect();
  disposeContent();
  disposeGizmo();
  controls.value?.dispose();
  renderer.value?.dispose();
});

watch(
  () => props.stlPath,
  (path) => {
    if (path) showStl(path);
  },
);

watch(
  () => props.footprint,
  (fp) => {
    if (!props.stlPath && fp) showFootprint();
  },
  { deep: false },
);
</script>

<template>
  <div class="viewer">
    <div ref="host" class="canvas-host"></div>
    <div v-if="status === 'loading'" class="overlay">{{ message }}</div>
    <div v-else-if="status === 'error'" class="overlay error">{{ message }}</div>
    <div v-else-if="!stlPath && !footprint" class="overlay hint">
      <div class="hint-title">先选一个 PCB 3D 模型</div>
      <div class="hint-sub">支持 EasyEDA / 嘉立创导出的 .step / .stp（含元件的整板模型）</div>
    </div>
  </div>
</template>

<style scoped>
.viewer {
  position: relative;
  width: 100%;
  height: 100%;
  overflow: hidden;
  border-radius: 12px;
  background:
    radial-gradient(120% 90% at 50% 0%, #1b2b33 0%, #0e1519 70%);
  border: 1px solid var(--js-line);
}
.canvas-host {
  position: absolute;
  inset: 0;
}
.overlay {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  color: var(--js-dim);
  font-size: 13px;
  pointer-events: none;
  text-align: center;
}
.overlay.error {
  color: var(--js-err);
}
.hint-title {
  font-size: 15px;
  color: var(--js-text);
  letter-spacing: 0.04em;
}
.hint-sub {
  font-size: 12px;
  max-width: 380px;
  line-height: 1.6;
}
</style>


