<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { ElButton, ElInputNumber, ElOption, ElSelect, ElSwitch } from "element-plus";
import { open, save } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import StlViewer from "./components/StlViewer.vue";
import {
  analyzeStep,
  defaultParams,
  generateFixture,
  saveFixture,
  type Analysis,
  type FixtureStats,
  type Params,
} from "./api";

const stepPath = ref<string | null>(null);
const analysis = ref<Analysis | null>(null);
const params = ref<Params>({ ...defaultParams });
const stats = ref<FixtureStats | null>(null);
const stlPath = ref<string | null>(null);
const busy = ref(false);
const error = ref("");
const viewer = ref<InstanceType<typeof StlViewer> | null>(null);

const fileName = computed(() => {
  if (!stepPath.value) return "";
  const parts = stepPath.value.split(/[\\/]/);
  return parts[parts.length - 1];
});

const footprint = computed(() => {
  const a = analysis.value;
  if (!a) return null;
  return { board: { w: a.board.w, d: a.board.d }, parts: a.preview };
});

const notes = computed(() => {
  const list = [...(analysis.value?.notes ?? []), ...(stats.value?.notes ?? [])];
  return [...new Set(list)];
});

const boardLabel = computed(() => {
  const a = analysis.value;
  if (!a) return "";
  return `${a.board.w.toFixed(2)} × ${a.board.d.toFixed(2)} × ${a.board.t.toFixed(2)} mm`;
});

async function loadStep(path: string) {
  error.value = "";
  stats.value = null;
  stlPath.value = null;
  busy.value = true;
  try {
    stepPath.value = path;
    analysis.value = await analyzeStep(path);
  } catch (e) {
    analysis.value = null;
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}

async function pickStep() {
  const selected = await open({
    multiple: false,
    title: "选择 PCB 3D 模型（STEP）",
    filters: [{ name: "STEP 3D 模型", extensions: ["step", "stp", "STEP", "STP"] }],
  });
  if (typeof selected === "string") await loadStep(selected);
}

async function generate() {
  if (!stepPath.value) return;
  busy.value = true;
  error.value = "";
  try {
    const result = await generateFixture(stepPath.value, params.value);
    stats.value = result;
    stlPath.value = result.stl_path;
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}

async function exportStl() {
  if (!stepPath.value || !stats.value) return;
  const base = fileName.value.replace(/\.(step|stp)$/i, "");
  const target = await save({
    title: "导出治具 STL",
    defaultPath: `${base}-jig.stl`,
    filters: [{ name: "STL", extensions: ["stl"] }],
  });
  if (!target) return;
  busy.value = true;
  error.value = "";
  try {
    const result = await saveFixture(stepPath.value, target, params.value);
    stats.value = result;
    stlPath.value = result.stl_path;
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}

function fmt(v: number | undefined, digits = 1) {
  return v === undefined || Number.isNaN(v) ? "—" : v.toFixed(digits);
}

onMounted(async () => {
  try {
    await getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "drop") {
        const path = event.payload.paths?.[0];
        if (path && /\.(step|stp)$/i.test(path)) void loadStep(path);
      }
    });
  } catch {
    /* drag and drop is optional */
  }
});
</script>

<template>
  <div class="app">
    <header class="topbar">
      <img class="logo" src="/logo.svg" alt="JigSmith" />
      <div class="brand">
        <div class="title">JigSmith <span class="zh">治具匠</span></div>
        <div class="sub">从 PCB 3D 模型，一键生成插件焊接治具</div>
      </div>
      <div class="spacer" />
      <div v-if="stats" class="chips">
        <span class="chip">外形 {{ fmt(stats.plate_w, 1) }} × {{ fmt(stats.plate_d, 1) }} × {{ fmt(stats.plate_t, 1) }} mm</span>
        <span class="chip">插件槽 {{ stats.tht_pockets }}</span>
        <span class="chip">贴片合并槽 {{ stats.smd_pockets }}</span>
        <span class="chip">≈ {{ fmt(stats.mass_g, 0) }} g</span>
      </div>
    </header>

    <main class="body">
      <aside class="sidebar">
        <section class="card">
          <div class="card-head"><span class="step">1</span> 源模型</div>
          <ElButton class="wide" type="primary" plain :loading="busy && !analysis" @click="pickStep">
            选择 PCB 3D STEP
          </ElButton>
          <div class="file" :class="{ empty: !stepPath }">
            {{ fileName || "未选择文件（也可直接把 .step 拖进窗口）" }}
          </div>
          <div v-if="analysis" class="stats-grid">
            <div><span class="k">板框</span><span class="v">{{ boardLabel }}</span></div>
            <div><span class="k">实体</span><span class="v">{{ analysis.solids }}</span></div>
            <div><span class="k">元件</span><span class="v">{{ analysis.components }}</span></div>
            <div><span class="k">插件 / 贴片</span><span class="v"><b class="tht">{{ analysis.tht }}</b> / <b class="smd">{{ analysis.smd }}</b></span></div>
            <div><span class="k">板孔</span><span class="v">{{ analysis.holes }}</span></div>
            <div><span class="k">翻转</span><span class="v">{{ analysis.frame_flipped ? "已把元件面朝下" : "元件面本就朝下" }}</span></div>
          </div>
        </section>

        <section class="card">
          <div class="card-head"><span class="step">2</span> 参数</div>
          <div class="group-title">让位</div>
          <div class="row">
            <label>板框让位<span class="hint">板子进槽的间隙</span></label>
            <ElInputNumber v-model="params.wellClearance" :min="0.05" :max="1" :step="0.05" :precision="2" size="small" />
          </div>
          <div class="row">
            <label>插件让位<span class="hint">插件槽单边余量</span></label>
            <ElInputNumber v-model="params.thtClearance" :min="0" :max="1" :step="0.05" :precision="2" size="small" />
          </div>
          <div class="row">
            <label>贴片让位<span class="hint">合并槽单边余量</span></label>
            <ElInputNumber v-model="params.smdClearance" :min="0" :max="1.5" :step="0.05" :precision="2" size="small" />
          </div>
          <div class="row">
            <label>深度余量<span class="hint">槽底到元件</span></label>
            <ElInputNumber v-model="params.depthClearance" :min="0" :max="2" :step="0.1" :precision="2" size="small" />
          </div>
          <div class="row">
            <label>台阶高度<span class="hint">槽底按此步长取整</span></label>
            <ElInputNumber v-model="params.depthStep" :min="0.1" :max="5" :step="0.1" :precision="2" size="small" />
          </div>

          <div class="group-title">贴片合并</div>
          <div class="row">
            <label>贴片单层<span class="hint">所有贴片共用一层槽底</span></label>
            <ElSwitch v-model="params.smdSingleLevel" size="small" />
          </div>
          <div class="row">
            <label>相邻间距<span class="hint">小于该间距就并槽</span></label>
            <ElInputNumber v-model="params.mergeGap" :min="0" :max="6" :step="0.1" :precision="2" size="small" />
          </div>
          <div class="row">
            <label>并槽最大尺寸<span class="hint">0 = 不限</span></label>
            <ElInputNumber v-model="params.mergeExtent" :min="0" :max="60" :step="1" :precision="1" size="small" />
          </div>
          <div class="row">
            <label>同高判定<span class="hint">单层关闭时才会用到</span></label>
            <ElInputNumber v-model="params.heightTol" :min="0.05" :max="2" :step="0.05" :precision="2" size="small" />
          </div>

          <div class="group-title">板材</div>
          <div class="row">
            <label>外框余量</label>
            <ElInputNumber v-model="params.rim" :min="3" :max="40" :step="1" :precision="1" size="small" />
          </div>
          <div class="row">
            <label>底部余厚</label>
            <ElInputNumber v-model="params.floor" :min="1" :max="20" :step="0.5" :precision="1" size="small" />
          </div>
          <div class="row">
            <label>板厚<span class="hint">0 = 按最高元件自动</span></label>
            <ElInputNumber v-model="params.thickness" :min="0" :max="60" :step="1" :precision="1" size="small" />
          </div>
          <div class="row">
            <label>取板缺口</label>
            <ElSwitch v-model="params.notch" size="small" />
          </div>
          <div class="row">
            <label>元件面<span class="hint">自动判定不准时手动指定</span></label>
            <ElSelect v-model="params.componentSide" size="small" style="width: 108px">
              <ElOption label="自动" value="auto" />
              <ElOption label="元件在上" value="top" />
              <ElOption label="元件在下" value="bottom" />
            </ElSelect>
          </div>
        </section>

        <section class="card actions">
          <ElButton class="wide" type="primary" :loading="busy" :disabled="!stepPath" @click="generate">
            {{ stats ? "重新生成" : "生成治具" }}
          </ElButton>
          <ElButton class="wide" :disabled="!stats || busy" @click="exportStl">导出 STL</ElButton>
          <div v-if="error" class="error">{{ error }}</div>
        </section>

        <section v-if="notes.length" class="card notes">
          <div class="card-head"><span class="step">!</span> 提示</div>
          <ul>
            <li v-for="(n, i) in notes" :key="i">{{ n }}</li>
          </ul>
        </section>
      </aside>

      <section class="stage">
        <StlViewer ref="viewer" :stl-path="stlPath" :footprint="footprint" />
        <div class="stage-bar">
          <template v-if="stats">
            <span><b class="tht">{{ stats.tht }}</b> 个插件元件 → <b>{{ stats.tht_pockets }}</b> 个精密槽</span>
            <span class="dot">·</span>
            <span><b class="smd">{{ stats.smd }}</b> 个贴片元件 → <b>{{ stats.smd_pockets }}</b> 个合并槽</span>
            <span class="dot">·</span>
            <span>{{ stats.triangles.toLocaleString() }} 三角面</span>
          </template>
          <template v-else-if="analysis">
            <span class="tht">绿 = 插件（逐个精密开槽）</span>
            <span class="dot">·</span>
            <span class="smd">橙 = 贴片（同高相邻合并）</span>
          </template>
          <template v-else>
            <span>等待载入 STEP 模型</span>
          </template>
          <div class="spacer" />
          <button class="link" @click="viewer?.resetView()">重置视角</button>
        </div>
      </section>
    </main>
  </div>
</template>

<style scoped>
.app {
  height: 100%;
  display: flex;
  flex-direction: column;
}
.topbar {
  height: 62px;
  flex: none;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 18px;
  border-bottom: 1px solid var(--js-line);
  background: rgba(16, 23, 27, 0.7);
  backdrop-filter: blur(8px);
}
.logo {
  width: 34px;
  height: 34px;
}
.brand .title {
  font-size: 16px;
  font-weight: 650;
  letter-spacing: 0.02em;
}
.brand .title .zh {
  color: var(--js-dim);
  font-weight: 400;
  font-size: 14px;
  margin-left: 2px;
}
.brand .sub {
  font-size: 11.5px;
  color: var(--js-dim);
  margin-top: 1px;
}
.spacer {
  flex: 1;
}
.chips {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}
.chip {
  font-size: 11.5px;
  color: var(--js-dim);
  border: 1px solid var(--js-line);
  background: rgba(34, 46, 52, 0.6);
  padding: 4px 9px;
  border-radius: 999px;
  font-variant-numeric: tabular-nums;
}
.body {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 372px minmax(0, 1fr);
  gap: 14px;
  padding: 14px;
}
.sidebar {
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding-right: 4px;
}
.card {
  background: linear-gradient(180deg, rgba(28, 38, 44, 0.92), rgba(21, 29, 34, 0.92));
  border: 1px solid var(--js-line);
  border-radius: 12px;
  padding: 13px 14px;
}
.card-head {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  font-weight: 600;
  margin-bottom: 10px;
}
.step {
  width: 18px;
  height: 18px;
  border-radius: 50%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  color: #0c1518;
  background: var(--js-accent);
}
.wide {
  width: 100%;
}
.file {
  margin-top: 8px;
  font-size: 11.5px;
  color: var(--js-text);
  word-break: break-all;
  line-height: 1.5;
}
.file.empty {
  color: var(--js-dim);
}
.stats-grid {
  margin-top: 10px;
  display: grid;
  gap: 5px;
  font-size: 11.5px;
}
.stats-grid > div {
  display: flex;
  justify-content: space-between;
  gap: 10px;
}
.stats-grid .k {
  color: var(--js-dim);
}
.stats-grid .v {
  color: var(--js-text);
  font-variant-numeric: tabular-nums;
  text-align: right;
}
.tht {
  color: var(--js-accent);
}
.smd {
  color: var(--js-warn);
}
.group-title {
  font-size: 11px;
  color: var(--js-dim);
  letter-spacing: 0.08em;
  margin: 12px 0 4px;
  text-transform: uppercase;
}
.group-title:first-of-type {
  margin-top: 2px;
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 5px 0;
}
.row label {
  font-size: 12px;
  color: var(--js-text);
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.row .hint {
  font-size: 10.5px;
  color: var(--js-dim);
}
.actions {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.error {
  font-size: 11.5px;
  color: var(--js-err);
  line-height: 1.5;
  word-break: break-word;
}
.notes ul {
  margin: 0;
  padding-left: 16px;
  font-size: 11.5px;
  color: var(--js-dim);
  line-height: 1.6;
}
.stage {
  position: relative;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.stage-bar {
  flex: none;
  height: 34px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 4px;
  font-size: 11.5px;
  color: var(--js-dim);
}
.stage-bar b {
  color: var(--js-text);
  font-variant-numeric: tabular-nums;
}
.dot {
  opacity: 0.5;
}
.link {
  background: none;
  border: none;
  color: var(--js-accent-2);
  font-size: 11.5px;
  cursor: pointer;
  padding: 0;
}
.link:hover {
  text-decoration: underline;
}
</style>



