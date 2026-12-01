export type SensorValue = boolean | number | string | null;

export interface ApiOk<T> {
  ok: true;
  data: T;
}

export interface ApiErrorBody {
  code: string;
  message: string;
  hint: string;
}

export interface PagerSet<T> {
  PageCount: number;
  PageIndex: number;
  PageSize: number;
  RecordCount: number;
  PageSet: T[];
}

export interface ProjectInfo {
  ProjectID: number;
  Name: string;
  Industry: string | null;
  NetWorkKind: string | null;
  ProjectTag: string | null;
  CreateDate: string | null;
  Remark: string | null;
}

export interface SensorMeta {
  ApiTag: string;
  Name: string;
  Groups: number;
  Protocol: number;
  DataType: number;
  SensorType: string | null;
  DeviceID: number;
  CreateDate: string | null;
  Unit: string | null;
  HttpIp: string | null;
  HttpPort: number | null;
  UserName: string | null;
}

export interface DeviceInfo {
  DeviceID: number;
  Name: string;
  Tag: string | null;
  ProjectID: number;
  Protocol: string | null;
  IsOnline: boolean;
  LastOnlineIP: string | null;
  LastOnlineTime: string | null;
  Sensors: SensorMeta[];
}

export interface SensorLatestValue {
  ApiTag: string;
  Value: SensorValue;
  RecordTime: string | null;
}

export interface DeviceLatestData {
  DeviceID: number;
  Name: string;
  Datas: SensorLatestValue[];
}

export interface CommandReceipt {
  status_code: number;
  message: string;
}

export class ApiClientError extends Error {
  readonly code: string;
  readonly hint: string;

  constructor(body: ApiErrorBody) {
    super(body.message);
    this.code = body.code;
    this.hint = body.hint;
  }
}

async function requestJson<T>(baseUrl: string, path: string, init?: RequestInit): Promise<T> {
  const url = `${baseUrl.replace(/\/$/, "")}${path}`;
  const resp = await fetch(url, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers ?? {}),
    },
  });
  const payload: unknown = await resp.json().catch(() => null);
  if (!resp.ok) {
    const err = payload as Partial<ApiErrorBody> | null;
    throw new ApiClientError({
      code: err?.code ?? `HTTP_${resp.status}`,
      message: err?.message ?? `Request failed (${resp.status})`,
      hint: err?.hint ?? "Check lnle-server status and network connection",
    });
  }
  const wrapped = payload as ApiOk<T>;
  return wrapped.data;
}

export const nleApi = {
  listProjects: (baseUrl: string) =>
    requestJson<PagerSet<ProjectInfo>>(baseUrl, "/api/v1/projects"),

  listDevices: (baseUrl: string) =>
    requestJson<PagerSet<DeviceInfo>>(baseUrl, "/api/v1/devices"),

  getDevice: (baseUrl: string, deviceId: number) =>
    requestJson<DeviceInfo>(baseUrl, `/api/v1/devices/${deviceId}`),

  getDevicesLatest: (baseUrl: string, deviceIds: number[]) =>
    requestJson<DeviceLatestData[]>(
      baseUrl,
      `/api/v1/devices/latest?dev_ids=${encodeURIComponent(deviceIds.join(","))}`,
    ),

  sendCommand: (baseUrl: string, deviceId: number, apiTag: string, value: string) =>
    requestJson<CommandReceipt>(baseUrl, `/api/v1/devices/${deviceId}/cmd`, {
      method: "POST",
      body: JSON.stringify({ api_tag: apiTag, value }),
    }),
};

export function toNumericValue(val: SensorValue): number | null {
  if (typeof val === "number" && Number.isFinite(val)) return val;
  if (typeof val === "string") {
    const trimmed = val.trim();
    if (trimmed === "") return null;
    const parsed = Number(trimmed);
    return Number.isFinite(parsed) ? parsed : null;
  }
  return null;
}
