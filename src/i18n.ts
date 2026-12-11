import { computed, ref } from "vue";

export type Locale = "zh" | "en";

type Dict = Record<string, string>;

const zh: Dict = {
  "app.subtitle": "从 PCB 3D 模型，一键生成插件焊接治具",
  "lang.label": "语言",

  "chip.size": "外形",
  "chip.tht": "插件槽",
  "chip.smd": "贴片合并槽",
  "chip.mass": "≈ {v} g",

  "card.source": "源模型",
  "card.params": "参数",
  "card.notes": "提示",

  "btn.pick": "选择 PCB 3D STEP",
  "btn.generate": "生成治具",
  "btn.regenerate": "重新生成",
  "btn.export": "导出 STL",

  "file.none": "未选择文件（也可直接把 .step 拖进窗口）",

  "stat.board": "板框",
  "stat.solids": "实体",
  "stat.components": "元件",
  "stat.thtSmd": "插件 / 贴片",
  "stat.holes": "板孔",
  "stat.flip": "翻转",
  "stat.flipYes": "已把元件面朝下",
  "stat.flipNo": "元件面本就朝下",

  "group.clearance": "让位",
  "group.merge": "贴片合并",
  "group.plate": "板材",

  "param.well": "板框让位",
  "param.wellHint": "板子进槽的间隙",
  "param.tht": "插件让位",
  "param.thtHint": "插件槽单边余量",
  "param.smd": "贴片让位",
  "param.smdHint": "合并槽单边余量",
  "param.depth": "深度余量",
  "param.depthHint": "槽底到元件",
  "param.step": "台阶高度",
  "param.stepHint": "槽底按此步长取整",

  "param.single": "贴片单层",
  "param.singleHint": "所有贴片共用一层槽底",
  "param.gap": "相邻间距",
  "param.gapHint": "小于该间距就并槽",
  "param.extent": "并槽最大尺寸",
  "param.extentHint": "0 = 不限",
  "param.heightTol": "同高判定",
  "param.heightTolHint": "单层关闭时才会用到",

  "param.rim": "外框余量",
  "param.floor": "底部余厚",
  "param.thickness": "板厚",
  "param.thicknessHint": "0 = 按最高元件自动",
  "param.corner": "外框圆角",
  "param.cornerHint": "0 = 直角",
  "param.notch": "取板缺口",
  "param.side": "元件面",
  "param.sideHint": "自动判定不准时手动指定",

  "side.auto": "自动",
  "side.top": "元件在上",
  "side.bottom": "元件在下",

  "stage.waiting": "等待载入 STEP 模型",
  "stage.legendTht": "绿 = 插件（逐个精密开槽）",
  "stage.legendSmd": "橙 = 贴片（同高相邻合并）",
  "stage.reset": "重置视角",
  "stage.thtParts": "个插件元件 →",
  "stage.thtPockets": "个精密槽",
  "stage.smdParts": "个贴片元件 →",
  "stage.smdPockets": "个合并槽",
  "stage.triangles": "三角面",

  "dialog.pickTitle": "选择 PCB 3D 模型（STEP）",
  "dialog.pickFilter": "STEP 3D 模型",
  "dialog.saveTitle": "导出治具 STL",

  "viewer.loading": "正在载入模型…",
  "viewer.loadFailed": "模型载入失败：",

  "note.assembly": "装配：{n} 个放置",
  "note.assemblyEn": "assembly: {n} placements",
};

const en: Dict = {
  "app.subtitle": "Generate through-hole soldering fixtures from a PCB 3D model",
  "lang.label": "Language",

  "chip.size": "Size",
  "chip.tht": "THT pockets",
  "chip.smd": "Merged SMD",
  "chip.mass": "≈ {v} g",

  "card.source": "Source model",
  "card.params": "Parameters",
  "card.notes": "Notes",

  "btn.pick": "Choose a PCB 3D STEP",
  "btn.generate": "Generate fixture",
  "btn.regenerate": "Regenerate",
  "btn.export": "Export STL",

  "file.none": "No file selected (you can also drop a .step onto the window)",

  "stat.board": "Board",
  "stat.solids": "Solids",
  "stat.components": "Parts",
  "stat.thtSmd": "THT / SMD",
  "stat.holes": "Board holes",
  "stat.flip": "Flip",
  "stat.flipYes": "components turned down",
  "stat.flipNo": "components already down",

  "group.clearance": "Clearance",
  "group.merge": "SMD merging",
  "group.plate": "Plate",

  "param.well": "Board pocket",
  "param.wellHint": "gap between board and pocket",
  "param.tht": "THT clearance",
  "param.thtHint": "per-side margin of THT pockets",
  "param.smd": "SMD clearance",
  "param.smdHint": "per-side margin of merged pockets",
  "param.depth": "Depth clearance",
  "param.depthHint": "pocket floor to part",
  "param.step": "Step height",
  "param.stepHint": "pocket floors snap to this step",

  "param.single": "Single SMD level",
  "param.singleHint": "all SMD parts share one pocket floor",
  "param.gap": "Merge gap",
  "param.gapHint": "merge pockets closer than this",
  "param.extent": "Merge cap",
  "param.extentHint": "0 = no cap",
  "param.heightTol": "Height tolerance",
  "param.heightTolHint": "only used when single level is off",

  "param.rim": "Rim",
  "param.floor": "Floor thickness",
  "param.thickness": "Plate thickness",
  "param.thicknessHint": "0 = from the tallest part",
  "param.corner": "Corner radius",
  "param.cornerHint": "0 = square corners",
  "param.notch": "Board notches",
  "param.side": "Component side",
  "param.sideHint": "override the automatic guess",

  "side.auto": "Auto",
  "side.top": "Components on top",
  "side.bottom": "Components on bottom",

  "stage.waiting": "Waiting for a STEP model",
  "stage.legendTht": "Green = THT (one tight pocket each)",
  "stage.legendSmd": "Orange = SMD (same height, merged)",
  "stage.reset": "Reset view",
  "stage.thtParts": "THT parts →",
  "stage.thtPockets": "tight pockets",
  "stage.smdParts": "SMD parts →",
  "stage.smdPockets": "merged pockets",
  "stage.triangles": "triangles",

  "dialog.pickTitle": "Choose a PCB 3D model (STEP)",
  "dialog.pickFilter": "STEP 3D model",
  "dialog.saveTitle": "Export the fixture STL",

  "viewer.loading": "Loading model…",
  "viewer.loadFailed": "Failed to load the model: ",

  "note.assembly": "装配：{n} 个放置",
  "note.assemblyEn": "assembly: {n} placements",
};

const dictionaries: Record<Locale, Dict> = { zh, en };

function detect(): Locale {
  try {
    const stored = localStorage.getItem("jigsmith.locale");
    if (stored === "zh" || stored === "en") return stored;
  } catch {
    /* localStorage can be unavailable in a webview */
  }
  const nav = typeof navigator !== "undefined" ? navigator.language?.toLowerCase() ?? "" : "";
  return nav.startsWith("zh") ? "zh" : "en";
}

export const locale = ref<Locale>(detect());

export function setLocale(next: Locale) {
  locale.value = next;
  try {
    localStorage.setItem("jigsmith.locale", next);
  } catch {
    /* ignore */
  }
}

/** Translate a UI key; unknown keys fall back to Chinese, then to the key. */
export function t(key: string, vars?: Record<string, string | number>): string {
  const dict = dictionaries[locale.value];
  let text = dict[key] ?? dictionaries.zh[key] ?? key;
  if (vars) {
    for (const [name, value] of Object.entries(vars)) {
      text = text.replaceAll(`{${name}}`, String(value));
    }
  }
  return text;
}

/** Reactive helper for computed labels. */
export function useT() {
  return computed(() => t);
}

/**
 * The Rust side reports in Chinese. Translate the few notes that reach the UI;
 * anything unknown is shown as-is so nothing is silently hidden.
 */
export function localizeNote(note: string): string {
  if (locale.value === "zh") return note;
  const patterns: Array<[RegExp, (m: RegExpMatchArray) => string]> = [
    [/^装配：(\d+) 个放置$/, (m) => `assembly: ${m[1]} placements`],
    [/^(\d+) 个槽被跳过（越界或退化）$/, (m) => `${m[1]} pockets skipped (out of bounds or degenerate)`],
    [/^已保存为 STL（JigSmith 目前只导出 STL）$/, () => "saved as STL (the only export format)"],
    [/^没有找到装配放置，改用平板实体$/, () => "no assembly placements found, using flat solids"],
    [/^文件未声明 ISO-10303-21，仍按 STEP 解析$/, () => "file does not announce ISO-10303-21, parsing anyway"],
    [
      /^有 (\d+) 个又薄又大的实体，按面积把第 (\d+) 大的当成了板体；如果选错了，请先裁掉干扰实体再导入$/,
      (m) => `${m[1]} thin board-sized solids found, using the ${m[2]}nd largest as the board; trim interfering solids if that is wrong`,
    ],
    [/^元件位于板子底面：治具没有翻转，槽开在当前朝下的一面$/, () => "components sit on the board's underside; pockets follow the downward face"],
    [/^装配有 (\d+) 个顶层产品，全部展开$/, (m) => `assembly has ${m[1]} top-level products, all expanded`],
    [/^装配节点超过 200 万，已停止遍历$/, () => "assembly walk stopped after 2M nodes"],
    [/^装配超过 64 层，已停止$/, () => "assembly walk stopped at depth 64"],
  ];
  for (const [re, render] of patterns) {
    const match = note.match(re);
    if (match) return render(match);
  }
  return note;
}
