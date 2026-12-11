import { invoke } from "@tauri-apps/api/core";

export interface BoardDto {
  w: number;
  d: number;
  t: number;
}

export interface ComponentDto {
  x: number;
  y: number;
  w: number;
  d: number;
  h: number;
  tht: boolean;
}

export interface Analysis {
  board: BoardDto;
  solids: number;
  components: number;
  tht: number;
  smd: number;
  holes: number;
  frame_flipped: boolean;
  notes: string[];
  preview: ComponentDto[];
}

export interface Params {
  wellClearance: number;
  smdClearance: number;
  thtClearance: number;
  depthClearance: number;
  depthStep: number;
  mergeGap: number;
  mergeExtent: number;
  smdSingleLevel: boolean;
  heightTol: number;
  rim: number;
  floor: number;
  thickness: number;
  cornerRadius: number;
  notch: boolean;
  componentSide: 'auto' | 'top' | 'bottom';
}

export interface FixtureStats {
  plate_w: number;
  plate_d: number;
  plate_t: number;
  board_w: number;
  board_d: number;
  board_t: number;
  components: number;
  tht: number;
  smd: number;
  smd_pockets: number;
  tht_pockets: number;
  holes: number;
  triangles: number;
  volume_mm3: number;
  mass_g: number;
  stl_path: string;
  saved_path?: string;
  notes: string[];
}

export const defaultParams: Params = {
  wellClearance: 0.25,
  smdClearance: 0.35,
  thtClearance: 0.15,
  depthClearance: 0.4,
  depthStep: 0.5,
  mergeGap: 1.0,
  mergeExtent: 12,
  smdSingleLevel: true,
  heightTol: 0.2,
  rim: 12,
  floor: 4,
  thickness: 0,
  cornerRadius: 3,
  notch: true,
  componentSide: 'auto',
};

export function analyzeStep(path: string): Promise<Analysis> {
  return invoke<Analysis>("analyze_step", { path });
}

export function generateFixture(path: string, params: Params): Promise<FixtureStats> {
  return invoke<FixtureStats>("generate_fixture", { path, params });
}

export function saveFixture(path: string, target: string, params: Params): Promise<FixtureStats> {
  return invoke<FixtureStats>("save_fixture", { path, target, params });
}




