<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { ElButton, ElInputNumber, ElOption, ElSelect, ElSwitch } from "element-plus";
import { open, save } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import StlViewer from "./components/StlViewer.vue";
import { locale, localizeNote, setLocale, t } from "./i18n";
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
  return [...new Set(list)].map(localizeNote);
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
    title: t("dialog.pickTitle"),
    filters: [{ name: t("dialog.pickFilter"), extensions: ["step", "stp", "STEP", "STP"] }],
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
    title: t("dialog.saveTitle"),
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

function onLocale(next: string) {
  setLocale(next === "en" ? "en" : "zh");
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
        <div class="sub">{{ t("app.subtitle") }}</div>
      </div>
      <div class="spacer" />
      <div v-if="stats" class="chips">
        <span class="chip">{{ t("chip.size") }} {{ fmt(stats.plate_w, 1) }} × {{ fmt(stats.plate_d, 1) }} × {{ fmt(stats.plate_t, 1) }} mm</span>
        <span class="chip">{{ t("chip.tht") }} {{ stats.tht_pockets }}</span>
        <span class="chip">{{ t("chip.smd") }} {{ stats.smd_pockets }}</span>
        <span class="chip">{{ t("chip.mass", { v: fmt(stats.mass_g, 0) }) }}</span>
      </div>
      <ElSelect :model-value="locale" size="small" class="lang" style="width: 118px; flex: none" :aria-label="t('lang.label')" @change="onLocale">
        <ElOption label="简体中文" value="zh" />
        <ElOption label="English" value="en" />
      </ElSelect>
    </header>

    <main class="body">
      <aside class="sidebar">
        <section class="card">
          <div class="card-head"><span class="step">1</span> {{ t("card.source") }}</div>
          <ElButton class="wide" type="primary" plain :loading="busy && !analysis" @click="pickStep">
            {{ t("btn.pick") }}
          </ElButton>
          <div class="file" :class="{ empty: !stepPath }">
            {{ fileName || t("file.none") }}
          </div>
          <div v-if="analysis" class="stats-grid">
            <div><span class="k">{{ t("stat.board") }}</span><span class="v">{{ boardLabel }}</span></div>
            <div><span class="k">{{ t("stat.solids") }}</span><span class="v">{{ analysis.solids }}</span></div>
            <div><span class="k">{{ t("stat.components") }}</span><span class="v">{{ analysis.components }}</span></div>
            <div><span class="k">{{ t("stat.thtSmd") }}</span><span class="v"><b class="tht">{{ analysis.tht }}</b> / <b class="smd">{{ analysis.smd }}</b></span></div>
            <div><span class="k">{{ t("stat.holes") }}</span><span class="v">{{ analysis.holes }}</span></div>
            <div><span class="k">{{ t("stat.flip") }}</span><span class="v">{{ analysis.frame_flipped ? t("stat.flipYes") : t("stat.flipNo") }}</span></div>
          </div>
        </section>

        <section class="card">
          <div class="card-head"><span class="step">2</span> {{ t("card.params") }}</div>
          <div class="group-title">{{ t("group.clearance") }}</div>
          <div class="row">
            <label>{{ t("param.well") }}<span class="hint">{{ t("param.wellHint") }}</span></label>
            <ElInputNumber v-model="params.wellClearance" :min="0.05" :max="1" :step="0.05" :precision="2" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.tht") }}<span class="hint">{{ t("param.thtHint") }}</span></label>
            <ElInputNumber v-model="params.thtClearance" :min="0" :max="1" :step="0.05" :precision="2" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.smd") }}<span class="hint">{{ t("param.smdHint") }}</span></label>
            <ElInputNumber v-model="params.smdClearance" :min="0" :max="1.5" :step="0.05" :precision="2" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.depth") }}<span class="hint">{{ t("param.depthHint") }}</span></label>
            <ElInputNumber v-model="params.depthClearance" :min="0" :max="2" :step="0.1" :precision="2" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.step") }}<span class="hint">{{ t("param.stepHint") }}</span></label>
            <ElInputNumber v-model="params.depthStep" :min="0.1" :max="5" :step="0.1" :precision="2" size="small" />
          </div>

          <div class="group-title">{{ t("group.merge") }}</div>
          <div class="row">
            <label>{{ t("param.single") }}<span class="hint">{{ t("param.singleHint") }}</span></label>
            <ElSwitch v-model="params.smdSingleLevel" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.gap") }}<span class="hint">{{ t("param.gapHint") }}</span></label>
            <ElInputNumber v-model="params.mergeGap" :min="0" :max="6" :step="0.1" :precision="2" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.extent") }}<span class="hint">{{ t("param.extentHint") }}</span></label>
            <ElInputNumber v-model="params.mergeExtent" :min="0" :max="60" :step="1" :precision="1" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.heightTol") }}<span class="hint">{{ t("param.heightTolHint") }}</span></label>
            <ElInputNumber v-model="params.heightTol" :min="0.05" :max="2" :step="0.05" :precision="2" size="small" />
          </div>

          <div class="group-title">{{ t("group.plate") }}</div>
          <div class="row">
            <label>{{ t("param.rim") }}</label>
            <ElInputNumber v-model="params.rim" :min="3" :max="40" :step="1" :precision="1" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.floor") }}</label>
            <ElInputNumber v-model="params.floor" :min="1" :max="20" :step="0.5" :precision="1" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.corner") }}<span class="hint">{{ t("param.cornerHint") }}</span></label>
            <ElInputNumber v-model="params.cornerRadius" :min="0" :max="30" :step="1" :precision="1" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.thickness") }}<span class="hint">{{ t("param.thicknessHint") }}</span></label>
            <ElInputNumber v-model="params.thickness" :min="0" :max="60" :step="1" :precision="1" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.notch") }}</label>
            <ElSwitch v-model="params.notch" size="small" />
          </div>
          <div class="row">
            <label>{{ t("param.side") }}<span class="hint">{{ t("param.sideHint") }}</span></label>
            <ElSelect v-model="params.componentSide" size="small" style="width: 118px">
              <ElOption :label="t('side.auto')" value="auto" />
              <ElOption :label="t('side.top')" value="top" />
              <ElOption :label="t('side.bottom')" value="bottom" />
            </ElSelect>
          </div>
        </section>

        <section class="card actions">
          <ElButton class="wide" type="primary" :loading="busy" :disabled="!stepPath" @click="generate">
            {{ stats ? t("btn.regenerate") : t("btn.generate") }}
          </ElButton>
          <ElButton class="wide" :disabled="!stats || busy" @click="exportStl">{{ t("btn.export") }}</ElButton>
          <div v-if="error" class="error">{{ error }}</div>
        </section>

        <section v-if="notes.length" class="card notes">
          <div class="card-head"><span class="step">!</span> {{ t("card.notes") }}</div>
          <ul>
            <li v-for="(n, i) in notes" :key="i">{{ n }}</li>
          </ul>
        </section>
      </aside>

      <section class="stage">
        <StlViewer ref="viewer" :stl-path="stlPath" :footprint="footprint" />
        <div class="stage-bar">
          <template v-if="stats">
            <span><b class="tht">{{ stats.tht }}</b> {{ t("stage.thtParts") }} <b>{{ stats.tht_pockets }}</b> {{ t("stage.thtPockets") }}</span>
            <span class="dot">·</span>
            <span><b class="smd">{{ stats.smd }}</b> {{ t("stage.smdParts") }} <b>{{ stats.smd_pockets }}</b> {{ t("stage.smdPockets") }}</span>
            <span class="dot">·</span>
            <span>{{ stats.triangles.toLocaleString(locale === "zh" ? "zh-CN" : "en-US") }} {{ t("stage.triangles") }}</span>
          </template>
          <template v-else-if="analysis">
            <span class="tht">{{ t("stage.legendTht") }}</span>
            <span class="dot">·</span>
            <span class="smd">{{ t("stage.legendSmd") }}</span>
          </template>
          <template v-else>
            <span>{{ t("stage.waiting") }}</span>
          </template>
          <div class="spacer" />
          <button class="link" @click="viewer?.resetView()">{{ t("stage.reset") }}</button>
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



