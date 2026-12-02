import { toNumericValue, type DeviceInfo, type DeviceLatestData } from "../api/client";

export type WidgetKind = "kpi" | "gauge" | "line" | "bar" | "control" | "status";
export type WidgetSpan = 1 | 2 | 3;

export interface WidgetConfig {
  id: string;
  kind: WidgetKind;
  title: string;
  span: WidgetSpan;
  deviceId: number;
  apiTag: string;
  extraTags?: string[];
  unit?: string;
  min?: number;
  max?: number;
  warnThreshold?: number;
  onValue?: string;
  offValue?: string;
}

export interface DashboardView {
  id: string;
  name: string;
  widgets: WidgetConfig[];
}

export interface StudioWorkspace {
  version: 1;
  activeViewId: string;
  views: DashboardView[];
}

const STORAGE_KEY = "lilyco-iot-studio-v1";

export function makeId(prefix: string): string {
  return `${prefix}_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`;
}

export function createEmptyWorkspace(defaultViewName: string): StudioWorkspace {
  const id = makeId("view");
  return {
    version: 1,
    activeViewId: id,
    views: [{ id, name: defaultViewName, widgets: [] }],
  };
}

export function loadStudioWorkspace(defaultViewName: string): StudioWorkspace {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return createEmptyWorkspace(defaultViewName);
    const parsed = parseStudioJson(raw);
    return parsed ?? createEmptyWorkspace(defaultViewName);
  } catch {
    return createEmptyWorkspace(defaultViewName);
  }
}

export function saveStudioWorkspace(ws: StudioWorkspace): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(ws));
  } catch {
    // Ignore storage quota errors in restricted environments
  }
}

const VALID_KINDS: ReadonlySet<string> = new Set([
  "kpi",
  "gauge",
  "line",
  "bar",
  "control",
  "status",
]);

function isWidgetConfig(val: unknown): val is WidgetConfig {
  if (typeof val !== "object" || val === null) return false;
  const obj = val as Record<string, unknown>;
  return (
    typeof obj.id === "string" &&
    typeof obj.kind === "string" &&
    VALID_KINDS.has(obj.kind) &&
    typeof obj.title === "string" &&
    (obj.span === 1 || obj.span === 2 || obj.span === 3) &&
    typeof obj.deviceId === "number" &&
    typeof obj.apiTag === "string"
  );
}

export function parseStudioJson(raw: string): StudioWorkspace | null {
  try {
    const data: unknown = JSON.parse(raw);
    if (typeof data !== "object" || data === null) return null;
    const obj = data as Record<string, unknown>;
    if (obj.version !== 1 || !Array.isArray(obj.views) || obj.views.length === 0) {
      return null;
    }
    const views: DashboardView[] = [];
    for (const v of obj.views) {
      if (typeof v !== "object" || v === null) return null;
      const vObj = v as Record<string, unknown>;
      if (typeof vObj.id !== "string" || typeof vObj.name !== "string" || !Array.isArray(vObj.widgets)) {
        return null;
      }
      const widgets = vObj.widgets.filter(isWidgetConfig);
      views.push({ id: vObj.id, name: vObj.name, widgets });
    }
    const activeViewId =
      typeof obj.activeViewId === "string" && views.some((v) => v.id === obj.activeViewId)
        ? obj.activeViewId
        : views[0].id;
    return { version: 1, activeViewId, views };
  } catch {
    return null;
  }
}

/**
 * 根据实时云端设备与传感器数据，一键智能生成一套开箱即用的组态大屏组件。
 */
export function generateSmartWidgets(
  devices: DeviceInfo[],
  latestMap: Record<number, DeviceLatestData>,
): WidgetConfig[] {
  const widgets: WidgetConfig[] = [];
  if (devices.length === 0) return widgets;

  // Prefer a device that actually has latest sensor readings
  const primaryDevice =
    devices.find((d) => (latestMap[d.DeviceID]?.Datas.length ?? 0) > 0) ?? devices[0];
  const datas = latestMap[primaryDevice.DeviceID]?.Datas ?? [];

  const numericSensors = datas.filter((s) => toNumericValue(s.Value) !== null);
  const nonNumericSensors = datas.filter((s) => toNumericValue(s.Value) === null);

  // 1. Up to 2 KPI cards
  for (const sensor of numericSensors.slice(0, 2)) {
    widgets.push({
      id: makeId("w"),
      kind: "kpi",
      title: sensor.ApiTag,
      span: 1,
      deviceId: primaryDevice.DeviceID,
      apiTag: sensor.ApiTag,
    });
  }

  // 2. One Radial Gauge for the first numeric sensor
  if (numericSensors.length > 0) {
    const first = numericSensors[0];
    const numVal = toNumericValue(first.Value) ?? 50;
    const maxBound = Math.max(100, Math.ceil(Math.abs(numVal) * 1.5));
    widgets.push({
      id: makeId("w"),
      kind: "gauge",
      title: `${first.ApiTag} 仪表盘`,
      span: 1,
      deviceId: primaryDevice.DeviceID,
      apiTag: first.ApiTag,
      min: 0,
      max: maxBound,
      warnThreshold: Math.round(maxBound * 0.8),
    });
  }

  // 3. One Multi-Sensor Line Chart (span 2)
  if (numericSensors.length > 0) {
    widgets.push({
      id: makeId("w"),
      kind: "line",
      title: `${primaryDevice.Name} · 实时趋势`,
      span: 2,
      deviceId: primaryDevice.DeviceID,
      apiTag: numericSensors[0].ApiTag,
      extraTags: numericSensors.slice(1, 4).map((s) => s.ApiTag),
    });
  }

  // 4. One Actuator Control Panel (span 1)
  const ctrlSensor = nonNumericSensors[0] ?? datas[0];
  if (ctrlSensor) {
    widgets.push({
      id: makeId("w"),
      kind: "control",
      title: `${ctrlSensor.ApiTag} 远程控制`,
      span: 1,
      deviceId: primaryDevice.DeviceID,
      apiTag: ctrlSensor.ApiTag,
      onValue: "1",
      offValue: "0",
    });
  }

  // 5. One Bar Comparison Chart if >= 2 numeric sensors
  if (numericSensors.length >= 2) {
    widgets.push({
      id: makeId("w"),
      kind: "bar",
      title: `${primaryDevice.Name} · 多传感实时对比`,
      span: 2,
      deviceId: primaryDevice.DeviceID,
      apiTag: numericSensors[0].ApiTag,
      extraTags: numericSensors.slice(1, 6).map((s) => s.ApiTag),
    });
  }

  // 6. One Status Indicator Card
  if (datas.length > 0) {
    widgets.push({
      id: makeId("w"),
      kind: "status",
      title: `${primaryDevice.Name} · 运行状态`,
      span: 1,
      deviceId: primaryDevice.DeviceID,
      apiTag: datas[0].ApiTag,
    });
  }

  return widgets;
}
