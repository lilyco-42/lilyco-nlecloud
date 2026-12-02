import { useMemo, useState } from "react";
import { Activity, BarChart3, Gauge, Power, ShieldAlert, TrendingUp, X } from "lucide-react";
import { Button } from "../components/ui/button";
import type { DeviceInfo, DeviceLatestData } from "../api/client";
import { makeId, type WidgetConfig, type WidgetKind, type WidgetSpan } from "./types";

interface WidgetEditorModalProps {
  initial?: WidgetConfig | null;
  devices: DeviceInfo[];
  latestMap: Record<number, DeviceLatestData>;
  onSave: (widget: WidgetConfig) => void;
  onClose: () => void;
}

const KIND_META: {
  kind: WidgetKind;
  label: string;
  desc: string;
  defaultSpan: WidgetSpan;
  icon: typeof Activity;
}[] = [
  { kind: "kpi", label: "KPI 数值大卡", desc: "大字号实时读数与阈值告警", defaultSpan: 1, icon: Activity },
  { kind: "gauge", label: "半圆仪表盘", desc: "带量程上下限的指针仪表", defaultSpan: 1, icon: Gauge },
  { kind: "line", label: "实时折线图", desc: "单/多传感器时间序列曲线", defaultSpan: 2, icon: TrendingUp },
  { kind: "bar", label: "柱状对比图", desc: "多传感器当前数值横向对比", defaultSpan: 2, icon: BarChart3 },
  { kind: "control", label: "远程控制开关", desc: "一键开/关与自定义指令下发", defaultSpan: 1, icon: Power },
  { kind: "status", label: "状态指示灯", desc: "设备在线状态与阈值告警灯", defaultSpan: 1, icon: ShieldAlert },
];

export function WidgetEditorModal({
  initial,
  devices,
  latestMap,
  onSave,
  onClose,
}: WidgetEditorModalProps) {
  const defaultDevId = initial?.deviceId ?? devices[0]?.DeviceID ?? 0;
  const [kind, setKind] = useState<WidgetKind>(initial?.kind ?? "kpi");
  const [deviceId, setDeviceId] = useState<number>(defaultDevId);
  const [apiTag, setApiTag] = useState<string>(initial?.apiTag ?? "");
  const [extraTags, setExtraTags] = useState<string[]>(initial?.extraTags ?? []);
  const [title, setTitle] = useState<string>(initial?.title ?? "");
  const [span, setSpan] = useState<WidgetSpan>(initial?.span ?? 1);
  const [unit, setUnit] = useState<string>(initial?.unit ?? "");
  const [minStr, setMinStr] = useState<string>(initial?.min !== undefined ? String(initial.min) : "0");
  const [maxStr, setMaxStr] = useState<string>(initial?.max !== undefined ? String(initial.max) : "100");
  const [warnStr, setWarnStr] = useState<string>(
    initial?.warnThreshold !== undefined ? String(initial.warnThreshold) : "",
  );
  const [onValue, setOnValue] = useState<string>(initial?.onValue ?? "1");
  const [offValue, setOffValue] = useState<string>(initial?.offValue ?? "0");

  const availableTags = useMemo(() => {
    const map = new Map<string, string>();
    const latest = latestMap[deviceId];
    if (latest) {
      for (const s of latest.Datas) {
        map.set(s.ApiTag, s.Value === null ? "null" : String(s.Value));
      }
    }
    const dev = devices.find((d) => d.DeviceID === deviceId);
    if (dev) {
      for (const s of dev.Sensors) {
        if (!map.has(s.ApiTag)) map.set(s.ApiTag, s.Name);
      }
    }
    return Array.from(map.entries()).map(([tag, preview]) => ({ tag, preview }));
  }, [deviceId, devices, latestMap]);

  const effectiveTag = apiTag || availableTags[0]?.tag || "";

  const handleSelectKind = (nextKind: WidgetKind) => {
    setKind(nextKind);
    if (!initial) {
      const meta = KIND_META.find((m) => m.kind === nextKind);
      if (meta) setSpan(meta.defaultSpan);
    }
  };

  const toggleExtraTag = (tag: string) => {
    setExtraTags((prev) =>
      prev.includes(tag) ? prev.filter((t) => t !== tag) : [...prev, tag].slice(0, 5),
    );
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const cleanTag = effectiveTag.trim();
    if (!deviceId || !cleanTag) return;

    const parseOptNum = (s: string): number | undefined => {
      if (s.trim() === "") return undefined;
      const n = Number(s);
      return Number.isFinite(n) ? n : undefined;
    };

    const nextWidget: WidgetConfig = {
      id: initial?.id ?? makeId("w"),
      kind,
      title: title.trim() || `${cleanTag}`,
      span,
      deviceId,
      apiTag: cleanTag,
      extraTags: kind === "line" || kind === "bar" ? extraTags.filter((t) => t !== cleanTag) : undefined,
      unit: unit.trim() || undefined,
      min: kind === "gauge" ? parseOptNum(minStr) ?? 0 : undefined,
      max: kind === "gauge" ? parseOptNum(maxStr) ?? 100 : undefined,
      warnThreshold:
        kind === "kpi" || kind === "gauge" || kind === "status" ? parseOptNum(warnStr) : undefined,
      onValue: kind === "control" ? onValue.trim() || "1" : undefined,
      offValue: kind === "control" ? offValue.trim() || "0" : undefined,
    };
    onSave(nextWidget);
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4 backdrop-blur-xs">
      <div className="max-h-[90vh] w-full max-w-2xl overflow-y-auto rounded-2xl border border-slate-200 bg-white p-6 shadow-xl">
        <div className="mb-4 flex items-center justify-between">
          <div>
            <h2 className="text-base font-bold text-slate-900">
              {initial ? "编辑视图组件" : "添加零代码视图组件"}
            </h2>
            <p className="text-xs text-slate-500">
              无需编程，选择组件样式并直接绑定云端设备与传感器
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-700"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4">
          {/* Step 1: Widget Kind */}
          <div>
            <label className="mb-1.5 block text-xs font-semibold text-slate-700">
              1. 选择组件类型
            </label>
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
              {KIND_META.map((item) => {
                const Icon = item.icon;
                const active = kind === item.kind;
                return (
                  <button
                    key={item.kind}
                    type="button"
                    onClick={() => handleSelectKind(item.kind)}
                    className={`rounded-xl border p-2.5 text-left transition ${
                      active
                        ? "border-slate-900 bg-slate-900 text-white"
                        : "border-slate-200 bg-white text-slate-800 hover:border-slate-400"
                    }`}
                  >
                    <div className="flex items-center gap-1.5 text-xs font-semibold">
                      <Icon className="h-3.5 w-3.5" />
                      {item.label}
                    </div>
                    <p
                      className={`mt-1 text-[11px] leading-snug ${
                        active ? "text-slate-300" : "text-slate-500"
                      }`}
                    >
                      {item.desc}
                    </p>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Step 2: Data Binding */}
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-xs font-semibold text-slate-700">
                2. 绑定设备
              </label>
              <select
                value={deviceId}
                onChange={(e) => {
                  const nextId = Number(e.target.value);
                  setDeviceId(nextId);
                  setApiTag("");
                  setExtraTags([]);
                }}
                className="h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs outline-none focus:border-slate-400"
              >
                {devices.map((d) => (
                  <option key={d.DeviceID} value={d.DeviceID}>
                    {d.Name} (#{d.DeviceID})
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label className="mb-1 block text-xs font-semibold text-slate-700">
                3. 绑定主传感器 (ApiTag)
              </label>
              {availableTags.length > 0 ? (
                <select
                  value={effectiveTag}
                  onChange={(e) => setApiTag(e.target.value)}
                  className="h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 font-mono text-xs outline-none focus:border-slate-400"
                >
                  {availableTags.map((t) => (
                    <option key={t.tag} value={t.tag}>
                      {t.tag} ({t.preview})
                    </option>
                  ))}
                </select>
              ) : (
                <input
                  type="text"
                  value={apiTag}
                  onChange={(e) => setApiTag(e.target.value)}
                  placeholder="输入 ApiTag（如 temp）"
                  className="h-9 w-full rounded-lg border border-slate-200 px-2.5 font-mono text-xs outline-none focus:border-slate-400"
                />
              )}
            </div>
          </div>

          {/* Extra sensors for multi-series charts */}
          {(kind === "line" || kind === "bar") && availableTags.length > 1 && (
            <div>
              <label className="mb-1 block text-xs font-semibold text-slate-700">
                附加对比传感器（可选，最多 5 个）
              </label>
              <div className="flex max-h-24 flex-wrap gap-1.5 overflow-y-auto rounded-lg border border-slate-200 bg-slate-50 p-2">
                {availableTags
                  .filter((t) => t.tag !== effectiveTag)
                  .map((t) => {
                    const checked = extraTags.includes(t.tag);
                    return (
                      <button
                        key={t.tag}
                        type="button"
                        onClick={() => toggleExtraTag(t.tag)}
                        className={`rounded-md border px-2 py-0.5 font-mono text-[11px] transition ${
                          checked
                            ? "border-sky-600 bg-sky-600 text-white"
                            : "border-slate-200 bg-white text-slate-700 hover:border-slate-400"
                        }`}
                      >
                        {t.tag}
                      </button>
                    );
                  })}
              </div>
            </div>
          )}

          {/* Step 3: Appearance & Rules */}
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div className="sm:col-span-2">
              <label className="mb-1 block text-xs font-semibold text-slate-700">
                组件标题（留空默认用 ApiTag）
              </label>
              <input
                type="text"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={effectiveTag || "例如：机房温度监控"}
                className="h-9 w-full rounded-lg border border-slate-200 px-2.5 text-xs outline-none focus:border-slate-400"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-semibold text-slate-700">卡片宽度</label>
              <select
                value={span}
                onChange={(e) => setSpan(Number(e.target.value) as WidgetSpan)}
                className="h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-xs outline-none focus:border-slate-400"
              >
                <option value={1}>1 列（紧凑）</option>
                <option value={2}>2 列（宽屏）</option>
                <option value={3}>3 列（整行）</option>
              </select>
            </div>
          </div>

          {(kind === "kpi" || kind === "gauge" || kind === "status") && (
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
              <div>
                <label className="mb-1 block text-xs font-semibold text-slate-700">单位</label>
                <input
                  type="text"
                  value={unit}
                  onChange={(e) => setUnit(e.target.value)}
                  placeholder="℃ / % / lx"
                  className="h-9 w-full rounded-lg border border-slate-200 px-2.5 text-xs outline-none focus:border-slate-400"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-semibold text-slate-700">告警阈值 (≥)</label>
                <input
                  type="number"
                  step="any"
                  value={warnStr}
                  onChange={(e) => setWarnStr(e.target.value)}
                  placeholder="可选"
                  className="h-9 w-full rounded-lg border border-slate-200 px-2.5 text-xs outline-none focus:border-slate-400"
                />
              </div>
              {kind === "gauge" && (
                <>
                  <div>
                    <label className="mb-1 block text-xs font-semibold text-slate-700">量程下限</label>
                    <input
                      type="number"
                      step="any"
                      value={minStr}
                      onChange={(e) => setMinStr(e.target.value)}
                      className="h-9 w-full rounded-lg border border-slate-200 px-2.5 text-xs outline-none focus:border-slate-400"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-semibold text-slate-700">量程上限</label>
                    <input
                      type="number"
                      step="any"
                      value={maxStr}
                      onChange={(e) => setMaxStr(e.target.value)}
                      className="h-9 w-full rounded-lg border border-slate-200 px-2.5 text-xs outline-none focus:border-slate-400"
                    />
                  </div>
                </>
              )}
            </div>
          )}

          {kind === "control" && (
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="mb-1 block text-xs font-semibold text-slate-700">「开启」下发值</label>
                <input
                  type="text"
                  value={onValue}
                  onChange={(e) => setOnValue(e.target.value)}
                  className="h-9 w-full rounded-lg border border-slate-200 px-2.5 font-mono text-xs outline-none focus:border-slate-400"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-semibold text-slate-700">「关闭」下发值</label>
                <input
                  type="text"
                  value={offValue}
                  onChange={(e) => setOffValue(e.target.value)}
                  className="h-9 w-full rounded-lg border border-slate-200 px-2.5 font-mono text-xs outline-none focus:border-slate-400"
                />
              </div>
            </div>
          )}

          <div className="flex justify-end gap-2 border-t border-slate-100 pt-4">
            <Button type="button" variant="outline" size="sm" onClick={onClose}>
              取消
            </Button>
            <Button type="submit" size="sm" disabled={!deviceId || !effectiveTag}>
              {initial ? "保存修改" : "添加到画布"}
            </Button>
          </div>
        </form>
      </div>
    </div>
  );
}
