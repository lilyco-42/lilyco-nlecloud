import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Activity,
  Camera,
  Cpu,
  ExternalLink,
  Globe,
  LayoutGrid,
  Pause,
  Play,
  RefreshCw,
  Search,
  Send,
  Wifi,
  WifiOff,
} from "lucide-react";
import { Toaster, toast } from "sonner";
import { Button } from "./components/ui/button";
import { SensorChart, type TrendSample } from "./components/SensorChart";
import { StudioCanvas } from "./studio/StudioCanvas";
import {
  nleApi,
  toNumericValue,
  type DeviceInfo,
  type DeviceLatestData,
  type ProjectInfo,
  type SensorLatestValue,
} from "./api/client";

type Locale = "zh" | "en";

const COPY = {
  zh: {
    title: "Lilyco IoT Studio",
    subtitle: "OpenAPI 3.1 零 UI 后端 + 自由组合 shadcn/ui 物联网实时监控大屏",
    refresh: "立即刷新",
    autoOn: "自动刷新中 (5s)",
    autoOff: "自动刷新已暂停",
    openapi: "OpenAPI 3.1",
    devices: "设备列表",
    noDevices: "暂无设备，请确认 lnle-server 已启动且配置了账号",
    online: "在线",
    offline: "离线",
    trendTitle: "传感器实时折线图",
    trendHint: "点击下方数值传感器卡片可切换加入/移出折线图（最多 5 条曲线）",
    trendEmpty: "等待采集数值传感器数据点…",
    cameraTitle: "网络摄像机接入信息",
    sensorsTitle: "传感器与执行器",
    searchPlaceholder: "搜索 ApiTag 或传感器值…",
    sendOn: "开 (1)",
    sendOff: "关 (0)",
    sendCustom: "下发",
    cmdOk: "指令已下发",
    cmdFail: "指令下发失败",
    loadFail: "拉取云平台数据失败",
  },
  en: {
    title: "Lilyco IoT Studio",
    subtitle: "Headless OpenAPI 3.1 Backend + Composable shadcn/ui IoT Dashboard",
    refresh: "Refresh",
    autoOn: "Auto-poll (5s)",
    autoOff: "Auto-poll Paused",
    openapi: "OpenAPI 3.1",
    devices: "Devices",
    noDevices: "No devices loaded. Verify lnle-server is running.",
    online: "Online",
    offline: "Offline",
    trendTitle: "Real-Time Sensor Trends",
    trendHint: "Click any numeric sensor card below to toggle its curve (up to 5)",
    trendEmpty: "Waiting for numeric sensor samples…",
    cameraTitle: "Network Camera Metadata",
    sensorsTitle: "Sensors & Actuators",
    searchPlaceholder: "Filter by ApiTag or value…",
    sendOn: "ON (1)",
    sendOff: "OFF (0)",
    sendCustom: "Send",
    cmdOk: "Command dispatched",
    cmdFail: "Command failed",
    loadFail: "Failed to load NLECloud data",
  },
} as const;

const DEFAULT_API_BASE =
  (import.meta.env.VITE_API_BASE as string | undefined) ?? "http://127.0.0.1:4810";

export function App() {
  const [mode, setMode] = useState<"studio" | "explorer">("studio");
  const [locale, setLocale] = useState<Locale>("zh");
  const [apiBase, setApiBase] = useState(DEFAULT_API_BASE);
  const [projects, setProjects] = useState<ProjectInfo[]>([]);
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [selectedDeviceId, setSelectedDeviceId] = useState<number | null>(null);
  const [deviceDetail, setDeviceDetail] = useState<DeviceInfo | null>(null);
  const [latestMap, setLatestMap] = useState<Record<number, DeviceLatestData>>({});
  const [samplesByDevice, setSamplesByDevice] = useState<Record<number, TrendSample[]>>({});
  const [samples, setSamples] = useState<TrendSample[]>([]);
  const [pinnedTags, setPinnedTags] = useState<string[]>([]);
  const [search, setSearch] = useState("");
  const [customValues, setCustomValues] = useState<Record<string, string>>({});
  const [autoPoll, setAutoPoll] = useState(true);
  const [loading, setLoading] = useState(false);

  const t = COPY[locale];

  const loadOverview = useCallback(async () => {
    setLoading(true);
    try {
      const [projPager, devPager] = await Promise.all([
        nleApi.listProjects(apiBase),
        nleApi.listDevices(apiBase),
      ]);
      setProjects(projPager.PageSet);
      setDevices(devPager.PageSet);
      const devIds = devPager.PageSet.map((d) => d.DeviceID);
      if (devIds.length > 0) {
        setSelectedDeviceId((prev) => prev ?? devIds[devIds.length - 1]);
        const latestList = await nleApi.getDevicesLatest(apiBase, devIds);
        const nextMap: Record<number, DeviceLatestData> = {};
        const nowLabel = new Date().toLocaleTimeString([], { hour12: false });
        const nextPoints: Record<number, TrendSample> = {};
        for (const item of latestList) {
          nextMap[item.DeviceID] = item;
          const pt: TrendSample = { time: nowLabel };
          for (const s of item.Datas) {
            const num = toNumericValue(s.Value);
            if (num !== null) pt[s.ApiTag] = num;
          }
          nextPoints[item.DeviceID] = pt;
        }
        setLatestMap(nextMap);
        setSamplesByDevice((prev) => {
          const updated: Record<number, TrendSample[]> = { ...prev };
          for (const [devIdStr, pt] of Object.entries(nextPoints)) {
            const id = Number(devIdStr);
            updated[id] = [...(prev[id] ?? []).slice(-19), pt];
          }
          return updated;
        });
      }
    } catch (err) {
      toast.error(t.loadFail, {
        description: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setLoading(false);
    }
  }, [apiBase, t.loadFail]);

  const pollSelected = useCallback(async () => {
    if (!selectedDeviceId) return;
    try {
      const [detail, latestList] = await Promise.all([
        nleApi.getDevice(apiBase, selectedDeviceId),
        nleApi.getDevicesLatest(apiBase, [selectedDeviceId]),
      ]);
      setDeviceDetail(detail);
      const current = latestList[0];
      if (!current) return;
      setLatestMap((prev) => ({ ...prev, [selectedDeviceId]: current }));

      const numericTags: string[] = [];
      const point: TrendSample = {
        time: new Date().toLocaleTimeString([], { hour12: false }),
      };
      for (const s of current.Datas) {
        const num = toNumericValue(s.Value);
        if (num !== null) {
          point[s.ApiTag] = num;
          numericTags.push(s.ApiTag);
        }
      }
      setPinnedTags((prev) =>
        prev.length > 0 ? prev : numericTags.slice(0, 3),
      );
      setSamples((prev) => [...prev.slice(-19), point]);
    } catch (err) {
      toast.error(t.loadFail, {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }, [apiBase, selectedDeviceId, t.loadFail]);

  useEffect(() => {
    void loadOverview();
  }, [loadOverview]);

  useEffect(() => {
    setSamples([]);
    setPinnedTags([]);
    void pollSelected();
  }, [selectedDeviceId, pollSelected]);

  useEffect(() => {
    if (!autoPoll) return;
    const id = window.setInterval(() => {
      if (mode === "studio") {
        void loadOverview();
      } else if (selectedDeviceId) {
        void pollSelected();
      }
    }, 5000);
    return () => window.clearInterval(id);
  }, [autoPoll, mode, selectedDeviceId, loadOverview, pollSelected]);

  const activeSensors: SensorLatestValue[] = useMemo(() => {
    if (!selectedDeviceId) return [];
    const list = latestMap[selectedDeviceId]?.Datas ?? [];
    const kw = search.trim().toLowerCase();
    if (!kw) return list;
    return list.filter(
      (s) =>
        s.ApiTag.toLowerCase().includes(kw) ||
        String(s.Value ?? "").toLowerCase().includes(kw),
    );
  }, [latestMap, search, selectedDeviceId]);

  const cameras = useMemo(
    () => (deviceDetail?.Sensors ?? []).filter((s) => s.Groups === 3),
    [deviceDetail],
  );

  function toggleTag(tag: string) {
    setPinnedTags((prev) => {
      if (prev.includes(tag)) return prev.filter((x) => x !== tag);
      if (prev.length >= 5) return [...prev.slice(1), tag];
      return [...prev, tag];
    });
  }

  async function dispatchDeviceCommand(deviceId: number, apiTag: string, value: string) {
    try {
      const receipt = await nleApi.sendCommand(apiBase, deviceId, apiTag, value);
      toast.success(`${t.cmdOk}: ${apiTag} = ${value}`, {
        description: receipt.message,
      });
      void loadOverview();
      if (deviceId === selectedDeviceId) void pollSelected();
    } catch (err) {
      toast.error(t.cmdFail, {
        description: err instanceof Error ? err.message : String(err),
      });
    }
  }

  async function dispatchCommand(apiTag: string, value: string) {
    if (!selectedDeviceId) return;
    await dispatchDeviceCommand(selectedDeviceId, apiTag, value);
  }

  return (
    <div className="min-h-screen bg-background text-foreground">
      <Toaster richColors position="top-right" />
      <header className="border-b bg-card/80 backdrop-blur">
        <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <Activity className="size-5 text-primary" />
              <h1 className="text-lg font-semibold tracking-tight">{t.title}</h1>
              {projects[0] && (
                <span className="rounded-full bg-secondary px-2.5 py-0.5 text-xs font-medium text-secondary-foreground">
                  {projects[0].Name} (#{projects[0].ProjectID})
                </span>
              )}
            </div>
            <p className="text-xs text-muted-foreground">{t.subtitle}</p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <input
              type="url"
              value={apiBase}
              onChange={(e) => setApiBase(e.target.value)}
              aria-label="OpenAPI Server URL"
              className="min-h-11 rounded-md border bg-background px-3 text-base sm:w-52 sm:text-xs"
            />
            <Button
              type="button"
              variant="outline"
              className="min-h-11"
              onClick={() => setAutoPoll((v) => !v)}
            >
              {autoPoll ? <Pause className="size-4" /> : <Play className="size-4" />}
              {autoPoll ? t.autoOn : t.autoOff}
            </Button>
            <Button
              type="button"
              variant="default"
              className="min-h-11"
              disabled={loading}
              onClick={() => {
                void loadOverview();
                void pollSelected();
              }}
            >
              <RefreshCw className={loading ? "size-4 animate-spin" : "size-4"} />
              {t.refresh}
            </Button>
            <a
              href={`${apiBase.replace(/\/$/, "")}/openapi.json`}
              target="_blank"
              rel="noreferrer"
              className="inline-flex min-h-11 items-center gap-1.5 rounded-md border px-3 text-xs font-medium hover:bg-accent"
            >
              {t.openapi}
              <ExternalLink className="size-3.5" />
            </a>
            <Button
              type="button"
              variant="ghost"
              className="min-h-11"
              onClick={() => setLocale((l) => (l === "zh" ? "en" : "zh"))}
            >
              <Globe className="size-4" />
              {locale === "zh" ? "EN" : "中文"}
            </Button>
          </div>
        </div>
      </header>

      <main className="mx-auto grid max-w-7xl min-w-0 gap-5 px-4 py-5 pb-[max(2rem,env(safe-area-inset-bottom))] sm:px-6">
        {/* Workspace Mode Switcher */}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="inline-flex rounded-xl border border-slate-200 bg-white p-1 shadow-xs">
            <button
              type="button"
              onClick={() => setMode("studio")}
              className={`flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-xs font-semibold transition ${
                mode === "studio"
                  ? "bg-slate-900 text-white"
                  : "text-slate-600 hover:bg-slate-100"
              }`}
            >
              <LayoutGrid className="size-3.5" />
              {locale === "zh" ? "零代码自由组态视图" : "No-Code Visual Studio"}
            </button>
            <button
              type="button"
              onClick={() => setMode("explorer")}
              className={`flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-xs font-semibold transition ${
                mode === "explorer"
                  ? "bg-slate-900 text-white"
                  : "text-slate-600 hover:bg-slate-100"
              }`}
            >
              <Cpu className="size-3.5" />
              {locale === "zh" ? `设备与传感器浏览器 (${devices.length})` : `Device Explorer (${devices.length})`}
            </button>
          </div>
        </div>

        {mode === "studio" ? (
          <StudioCanvas
            devices={devices}
            latestMap={latestMap}
            samplesByDevice={samplesByDevice}
            onSendCommand={dispatchDeviceCommand}
          />
        ) : (
          <>
        {/* Device selector bar — wrapping grid, zero horizontal overflow */}
        <section className="rounded-xl border bg-card p-4">
          <div className="mb-3 flex items-center gap-2 text-sm font-semibold">
            <Cpu className="size-4 text-primary" />
            <span>{t.devices} ({devices.length})</span>
          </div>
          {devices.length === 0 ? (
            <p className="text-sm text-muted-foreground">{t.noDevices}</p>
          ) : (
            <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
              {devices.map((dev) => {
                const active = dev.DeviceID === selectedDeviceId;
                return (
                  <button
                    key={dev.DeviceID}
                    type="button"
                    onClick={() => setSelectedDeviceId(dev.DeviceID)}
                    className={`flex min-h-11 flex-col items-start gap-1 rounded-lg border p-3 text-left transition ${
                      active
                        ? "border-primary bg-primary/5 ring-1 ring-primary"
                        : "hover:bg-accent/50"
                    }`}
                  >
                    <div className="flex w-full items-center justify-between gap-2">
                      <span className="font-medium">{dev.Name}</span>
                      <span
                        className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs ${
                          dev.IsOnline
                            ? "bg-emerald-500/15 text-emerald-600"
                            : "bg-muted text-muted-foreground"
                        }`}
                      >
                        {dev.IsOnline ? <Wifi className="size-3" /> : <WifiOff className="size-3" />}
                        {dev.IsOnline ? t.online : t.offline}
                      </span>
                    </div>
                    <div className="text-xs text-muted-foreground">
                      ID: {dev.DeviceID} · {dev.Protocol ?? "TCP"} · {dev.Tag ?? "—"}
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </section>

        {/* Camera metadata card (when device has camera sensors) */}
        {cameras.length > 0 && (
          <section className="rounded-xl border bg-card p-4">
            <div className="mb-3 flex items-center gap-2 text-sm font-semibold">
              <Camera className="size-4 text-primary" />
              <span>{t.cameraTitle}</span>
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              {cameras.map((cam) => (
                <div key={cam.ApiTag} className="rounded-lg border bg-muted/30 p-3 text-sm">
                  <div className="font-medium">{cam.Name} ({cam.ApiTag})</div>
                  <div className="mt-1 font-mono text-xs text-muted-foreground">
                    {cam.HttpIp ?? "—"}:{cam.HttpPort ?? 80} · {cam.SensorType ?? "camera"} · user: {cam.UserName ?? "—"}
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}

        {/* Real-time sensor line chart */}
        <section className="rounded-xl border bg-card p-4">
          <div className="mb-1 flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-sm font-semibold">{t.trendTitle}</h2>
            <span className="text-xs text-muted-foreground">{t.trendHint}</span>
          </div>
          <div className="mt-3">
            <SensorChart samples={samples} tags={pinnedTags} emptyLabel={t.trendEmpty} />
          </div>
        </section>

        {/* Sensor & actuator grid */}
        <section className="rounded-xl border bg-card p-4">
          <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
            <h2 className="text-sm font-semibold">
              {t.sensorsTitle} ({activeSensors.length})
            </h2>
            <div className="relative w-full sm:w-64">
              <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
              <input
                type="search"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={t.searchPlaceholder}
                className="min-h-11 w-full rounded-md border bg-background pr-3 pl-9 text-base sm:text-sm"
              />
            </div>
          </div>

          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {activeSensors.map((sensor) => {
              const numeric = toNumericValue(sensor.Value) !== null;
              const pinned = pinnedTags.includes(sensor.ApiTag);
              const customVal = customValues[sensor.ApiTag] ?? "";
              return (
                <div
                  key={sensor.ApiTag}
                  className={`flex flex-col justify-between gap-3 rounded-lg border p-3 ${
                    pinned ? "border-primary/70 bg-primary/5" : "bg-background"
                  }`}
                >
                  <button
                    type="button"
                    disabled={!numeric}
                    onClick={() => numeric && toggleTag(sensor.ApiTag)}
                    className="flex flex-col items-start text-left disabled:cursor-default"
                  >
                    <div className="flex w-full items-center justify-between gap-2">
                      <span className="font-mono text-xs font-semibold text-primary">
                        {sensor.ApiTag}
                      </span>
                      {pinned && (
                        <span className="rounded bg-primary/15 px-1.5 py-0.5 text-[10px] font-medium text-primary">
                          Chart
                        </span>
                      )}
                    </div>
                    <div className="mt-1.5 break-all font-mono text-lg font-semibold">
                      {sensor.Value === null || sensor.Value === "" ? "—" : String(sensor.Value)}
                    </div>
                    <div className="mt-1 text-[11px] text-muted-foreground">
                      {sensor.RecordTime || "—"}
                    </div>
                  </button>

                  <div className="flex flex-wrap items-center gap-1.5 border-t pt-2.5">
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      className="min-h-9 text-xs"
                      onClick={() => void dispatchCommand(sensor.ApiTag, "1")}
                    >
                      {t.sendOn}
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      className="min-h-9 text-xs"
                      onClick={() => void dispatchCommand(sensor.ApiTag, "0")}
                    >
                      {t.sendOff}
                    </Button>
                    <input
                      type="text"
                      value={customVal}
                      onChange={(e) =>
                        setCustomValues((prev) => ({ ...prev, [sensor.ApiTag]: e.target.value }))
                      }
                      placeholder="val"
                      className="min-h-9 w-16 flex-1 rounded border bg-background px-2 text-base sm:text-xs"
                    />
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      className="min-h-9 text-xs"
                      disabled={customVal.trim() === ""}
                      onClick={() => void dispatchCommand(sensor.ApiTag, customVal.trim())}
                    >
                      <Send className="size-3" />
                      {t.sendCustom}
                    </Button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
          </>
        )}
      </main>
    </div>
  );
}
