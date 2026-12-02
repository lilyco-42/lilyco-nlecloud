import { useState } from "react";
import {
  Activity,
  ArrowLeft,
  ArrowRight,
  BarChart3,
  Gauge,
  Maximize2,
  Pencil,
  Power,
  Send,
  ShieldAlert,
  Trash2,
} from "lucide-react";
import {
  Bar,
  BarChart,
  CartesianGrid,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { Button } from "../components/ui/button";
import type { TrendSample } from "../components/SensorChart";
import {
  toNumericValue,
  type DeviceInfo,
  type DeviceLatestData,
  type SensorLatestValue,
} from "../api/client";
import type { WidgetConfig } from "./types";

const SERIES_COLORS = ["#0f172a", "#0284c7", "#059669", "#d97706", "#e11d48", "#7c3aed"];

interface WidgetCardProps {
  widget: WidgetConfig;
  device?: DeviceInfo;
  latest?: DeviceLatestData;
  samples: TrendSample[];
  editMode: boolean;
  canMoveLeft: boolean;
  canMoveRight: boolean;
  onMove: (dir: -1 | 1) => void;
  onCycleSpan: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onSendCommand: (deviceId: number, apiTag: string, value: string) => Promise<void>;
}

function findSensor(latest: DeviceLatestData | undefined, tag: string): SensorLatestValue | undefined {
  return latest?.Datas.find((d) => d.ApiTag === tag);
}

function spanClass(span: WidgetConfig["span"]): string {
  if (span === 3) return "col-span-1 md:col-span-2 xl:col-span-3";
  if (span === 2) return "col-span-1 md:col-span-2 xl:col-span-2";
  return "col-span-1";
}

function RadialGauge({
  value,
  min,
  max,
  unit,
  isAlert,
}: {
  value: number | null;
  min: number;
  max: number;
  unit?: string;
  isAlert: boolean;
}) {
  const safeRange = max > min ? max - min : 100;
  const clamped = value === null ? 0 : Math.max(0, Math.min(1, (value - min) / safeRange));
  const radius = 58;
  const circumference = Math.PI * radius;
  const dashOffset = circumference * (1 - clamped);
  const strokeColor = isAlert ? "#e11d48" : "#0284c7";

  return (
    <div className="flex flex-col items-center justify-center py-2">
      <svg viewBox="0 0 140 84" className="h-28 w-44">
        <path
          d="M 12 72 A 58 58 0 0 1 128 72"
          fill="none"
          stroke="#e2e8f0"
          strokeWidth="12"
          strokeLinecap="round"
        />
        <path
          d="M 12 72 A 58 58 0 0 1 128 72"
          fill="none"
          stroke={strokeColor}
          strokeWidth="12"
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={dashOffset}
          style={{ transition: "stroke-dashoffset 0.35s ease, stroke 0.25s ease" }}
        />
        <text
          x="70"
          y="60"
          textAnchor="middle"
          className="fill-slate-900 text-xl font-bold"
          style={{ fontSize: "20px", fontWeight: 700 }}
        >
          {value === null ? "—" : value}
        </text>
        <text
          x="70"
          y="76"
          textAnchor="middle"
          className="fill-slate-500"
          style={{ fontSize: "10px" }}
        >
          {unit ? `${unit} (${min}–${max})` : `${min}–${max}`}
        </text>
      </svg>
    </div>
  );
}

export function WidgetCard({
  widget,
  device,
  latest,
  samples,
  editMode,
  canMoveLeft,
  canMoveRight,
  onMove,
  onCycleSpan,
  onEdit,
  onDelete,
  onSendCommand,
}: WidgetCardProps) {
  const [customVal, setCustomVal] = useState("");
  const [sending, setSending] = useState(false);

  const sensor = findSensor(latest, widget.apiTag);
  const numVal = sensor ? toNumericValue(sensor.Value) : null;
  const isAlert =
    widget.warnThreshold !== undefined && numVal !== null && numVal >= widget.warnThreshold;

  const allTags = [widget.apiTag, ...(widget.extraTags ?? [])].filter(
    (tag, idx, arr) => tag.trim() !== "" && arr.indexOf(tag) === idx,
  );

  const handleDispatch = async (value: string) => {
    setSending(true);
    try {
      await onSendCommand(widget.deviceId, widget.apiTag, value);
    } finally {
      setSending(false);
    }
  };

  const kindIcon = () => {
    switch (widget.kind) {
      case "kpi":
        return <Activity className="h-4 w-4 text-sky-600" />;
      case "gauge":
        return <Gauge className="h-4 w-4 text-indigo-600" />;
      case "line":
        return <Activity className="h-4 w-4 text-emerald-600" />;
      case "bar":
        return <BarChart3 className="h-4 w-4 text-amber-600" />;
      case "control":
        return <Power className="h-4 w-4 text-rose-600" />;
      case "status":
        return <ShieldAlert className="h-4 w-4 text-teal-600" />;
    }
  };

  return (
    <div
      className={`${spanClass(widget.span)} flex flex-col justify-between rounded-xl border bg-white p-4 shadow-sm transition ${
        isAlert ? "border-rose-400 ring-1 ring-rose-200" : "border-slate-200"
      }`}
    >
      {/* Header */}
      <div className="mb-3 flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5">
            {kindIcon()}
            <h3 className="truncate text-sm font-semibold text-slate-900">{widget.title}</h3>
          </div>
          <p className="mt-0.5 truncate font-mono text-[11px] text-slate-500">
            {device?.Name ?? `Device #${widget.deviceId}`} · {widget.apiTag}
          </p>
        </div>

        {editMode && (
          <div className="flex shrink-0 items-center gap-0.5 rounded-md border border-slate-200 bg-slate-50 p-0.5">
            <button
              type="button"
              disabled={!canMoveLeft}
              onClick={() => onMove(-1)}
              title="左移"
              className="rounded p-1 text-slate-600 hover:bg-white disabled:opacity-30"
            >
              <ArrowLeft className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              disabled={!canMoveRight}
              onClick={() => onMove(1)}
              title="右移"
              className="rounded p-1 text-slate-600 hover:bg-white disabled:opacity-30"
            >
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={onCycleSpan}
              title={`切换宽度 (当前 ${widget.span} 列)`}
              className="rounded p-1 text-slate-600 hover:bg-white"
            >
              <Maximize2 className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={onEdit}
              title="编辑组件"
              className="rounded p-1 text-sky-600 hover:bg-white"
            >
              <Pencil className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={onDelete}
              title="删除组件"
              className="rounded p-1 text-rose-600 hover:bg-white"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          </div>
        )}
      </div>

      {/* Body */}
      <div className="flex-1">
        {widget.kind === "kpi" && (
          <div className="flex items-baseline justify-between py-3">
            <div className="flex items-baseline gap-1.5">
              <span
                className={`text-3xl font-bold tracking-tight ${
                  isAlert ? "text-rose-600" : "text-slate-900"
                }`}
              >
                {sensor?.Value === null || sensor?.Value === undefined ? "—" : String(sensor.Value)}
              </span>
              {widget.unit && <span className="text-sm font-medium text-slate-500">{widget.unit}</span>}
            </div>
            {widget.warnThreshold !== undefined && (
              <span
                className={`rounded-full px-2 py-0.5 text-[11px] font-medium ${
                  isAlert
                    ? "bg-rose-100 text-rose-700"
                    : "bg-emerald-100 text-emerald-700"
                }`}
              >
                {isAlert ? `超阈值 ≥${widget.warnThreshold}` : `正常 <${widget.warnThreshold}`}
              </span>
            )}
          </div>
        )}

        {widget.kind === "gauge" && (
          <RadialGauge
            value={numVal}
            min={widget.min ?? 0}
            max={widget.max ?? 100}
            unit={widget.unit}
            isAlert={isAlert}
          />
        )}

        {widget.kind === "line" && (
          <div className="h-52 w-full">
            {samples.length === 0 ? (
              <div className="flex h-full items-center justify-center rounded-lg border border-dashed border-slate-200 text-xs text-slate-400">
                等待采集实时数据点…
              </div>
            ) : (
              <ResponsiveContainer width="100%" height="100%">
                <LineChart data={samples} margin={{ top: 6, right: 12, left: -12, bottom: 2 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" />
                  <XAxis dataKey="time" tick={{ fontSize: 10 }} stroke="#94a3b8" />
                  <YAxis tick={{ fontSize: 10 }} stroke="#94a3b8" />
                  <Tooltip contentStyle={{ fontSize: 12, borderRadius: 8 }} />
                  {allTags.map((tag, idx) => (
                    <Line
                      key={tag}
                      type="monotone"
                      dataKey={tag}
                      stroke={SERIES_COLORS[idx % SERIES_COLORS.length]}
                      strokeWidth={2}
                      dot={false}
                      isAnimationActive={false}
                    />
                  ))}
                </LineChart>
              </ResponsiveContainer>
            )}
          </div>
        )}

        {widget.kind === "bar" && (
          <div className="h-52 w-full">
            <ResponsiveContainer width="100%" height="100%">
              <BarChart
                data={allTags.map((tag) => ({
                  name: tag,
                  value: toNumericValue(findSensor(latest, tag)?.Value ?? null) ?? 0,
                }))}
                margin={{ top: 6, right: 12, left: -12, bottom: 2 }}
              >
                <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" />
                <XAxis dataKey="name" tick={{ fontSize: 10 }} stroke="#94a3b8" />
                <YAxis tick={{ fontSize: 10 }} stroke="#94a3b8" />
                <Tooltip contentStyle={{ fontSize: 12, borderRadius: 8 }} />
                <Bar dataKey="value" fill="#0284c7" radius={[6, 6, 0, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </div>
        )}

        {widget.kind === "control" && (
          <div className="space-y-2.5 py-1">
            <div className="flex items-center justify-between rounded-lg bg-slate-50 px-3 py-2 text-xs">
              <span className="text-slate-500">当前状态</span>
              <span className="font-mono font-semibold text-slate-900">
                {sensor?.Value === null || sensor?.Value === undefined ? "—" : String(sensor.Value)}
              </span>
            </div>
            <div className="grid grid-cols-2 gap-2">
              <Button
                size="sm"
                disabled={sending}
                onClick={() => void handleDispatch(widget.onValue ?? "1")}
              >
                开启 ({widget.onValue ?? "1"})
              </Button>
              <Button
                size="sm"
                variant="outline"
                disabled={sending}
                onClick={() => void handleDispatch(widget.offValue ?? "0")}
              >
                关闭 ({widget.offValue ?? "0"})
              </Button>
            </div>
            <div className="flex gap-1.5">
              <input
                type="text"
                value={customVal}
                onChange={(e) => setCustomVal(e.target.value)}
                placeholder="自定义指令值…"
                className="h-8 flex-1 rounded-md border border-slate-200 px-2.5 text-xs outline-none focus:border-slate-400"
              />
              <Button
                size="sm"
                variant="secondary"
                disabled={sending || customVal.trim() === ""}
                onClick={() => void handleDispatch(customVal.trim())}
                className="gap-1"
              >
                <Send className="h-3 w-3" />
                下发
              </Button>
            </div>
          </div>
        )}

        {widget.kind === "status" && (
          <div className="flex items-center justify-between rounded-lg bg-slate-50 px-3.5 py-4">
            <div className="flex items-center gap-3">
              <span
                className={`h-3.5 w-3.5 rounded-full ${
                  isAlert
                    ? "bg-rose-500 shadow-[0_0_8px_#f43f5e]"
                    : device?.IsOnline
                      ? "bg-emerald-500 shadow-[0_0_8px_#10b981]"
                      : "bg-amber-400"
                }`}
              />
              <div>
                <div className="text-sm font-semibold text-slate-900">
                  {isAlert ? "告警触发" : device?.IsOnline ? "设备在线 · 正常" : "设备离线"}
                </div>
                <div className="text-xs text-slate-500">
                  当前读数：{sensor?.Value ?? "—"} {widget.unit ?? ""}
                </div>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Footer */}
      <div className="mt-3 flex items-center justify-between border-t border-slate-100 pt-2 text-[10px] text-slate-400">
        <span>{widget.kind.toUpperCase()}</span>
        <span>{sensor?.RecordTime ?? "实时同步"}</span>
      </div>
    </div>
  );
}
