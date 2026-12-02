import { useEffect, useState } from "react";
import {
  Download,
  Eye,
  FolderPlus,
  LayoutGrid,
  Pencil,
  Plus,
  Sparkles,
  Trash2,
  Upload,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "../components/ui/button";
import type { TrendSample } from "../components/SensorChart";
import type { DeviceInfo, DeviceLatestData } from "../api/client";
import {
  generateSmartWidgets,
  loadStudioWorkspace,
  makeId,
  parseStudioJson,
  saveStudioWorkspace,
  type StudioWorkspace,
  type WidgetConfig,
  type WidgetSpan,
} from "./types";
import { WidgetCard } from "./WidgetCard";
import { WidgetEditorModal } from "./WidgetEditorModal";

interface StudioCanvasProps {
  devices: DeviceInfo[];
  latestMap: Record<number, DeviceLatestData>;
  samplesByDevice: Record<number, TrendSample[]>;
  onSendCommand: (deviceId: number, apiTag: string, value: string) => Promise<void>;
}

export function StudioCanvas({
  devices,
  latestMap,
  samplesByDevice,
  onSendCommand,
}: StudioCanvasProps) {
  const [workspace, setWorkspace] = useState<StudioWorkspace>(() =>
    loadStudioWorkspace("智慧总览视图"),
  );
  const [editMode, setEditMode] = useState(true);
  const [editorTarget, setEditorTarget] = useState<WidgetConfig | "new" | null>(null);
  const [importOpen, setImportOpen] = useState(false);
  const [importText, setImportText] = useState("");
  const [autoSeeded, setAutoSeeded] = useState(false);

  // Persist to localStorage on every workspace update
  useEffect(() => {
    saveStudioWorkspace(workspace);
  }, [workspace]);

  // First-time smart auto-seed when live devices arrive and workspace is completely empty
  useEffect(() => {
    if (autoSeeded || devices.length === 0) return;
    const totalWidgets = workspace.views.reduce((sum, v) => sum + v.widgets.length, 0);
    if (totalWidgets === 0 && Object.keys(latestMap).length > 0) {
      const smart = generateSmartWidgets(devices, latestMap);
      if (smart.length > 0) {
        setAutoSeeded(true);
        setWorkspace((prev) => ({
          ...prev,
          views: prev.views.map((v) =>
            v.id === prev.activeViewId ? { ...v, widgets: smart } : v,
          ),
        }));
        toast.success(`已根据实时云端设备自动生成 ${smart.length} 个可视化组件`);
      }
    }
  }, [autoSeeded, devices, latestMap, workspace.views]);

  const activeView =
    workspace.views.find((v) => v.id === workspace.activeViewId) ?? workspace.views[0];

  const updateActiveWidgets = (updater: (prev: WidgetConfig[]) => WidgetConfig[]) => {
    setWorkspace((prev) => ({
      ...prev,
      views: prev.views.map((v) =>
        v.id === activeView.id ? { ...v, widgets: updater(v.widgets) } : v,
      ),
    }));
  };

  const handleSaveWidget = (widget: WidgetConfig) => {
    updateActiveWidgets((prev) => {
      const exists = prev.some((w) => w.id === widget.id);
      return exists ? prev.map((w) => (w.id === widget.id ? widget : w)) : [...prev, widget];
    });
    setEditorTarget(null);
    toast.success(`已保存组件「${widget.title}」`);
  };

  const handleMove = (index: number, dir: -1 | 1) => {
    updateActiveWidgets((prev) => {
      const target = index + dir;
      if (target < 0 || target >= prev.length) return prev;
      const copy = [...prev];
      const [item] = copy.splice(index, 1);
      copy.splice(target, 0, item);
      return copy;
    });
  };

  const handleCycleSpan = (id: string) => {
    updateActiveWidgets((prev) =>
      prev.map((w) => {
        if (w.id !== id) return w;
        const nextSpan: WidgetSpan = w.span === 1 ? 2 : w.span === 2 ? 3 : 1;
        return { ...w, span: nextSpan };
      }),
    );
  };

  const handleDeleteWidget = (id: string) => {
    updateActiveWidgets((prev) => prev.filter((w) => w.id !== id));
  };

  const handleAddView = () => {
    const name = window.prompt("新建视图名称", `自定义视图 ${workspace.views.length + 1}`);
    if (!name || name.trim() === "") return;
    const id = makeId("view");
    setWorkspace((prev) => ({
      ...prev,
      activeViewId: id,
      views: [...prev.views, { id, name: name.trim(), widgets: [] }],
    }));
  };

  const handleDeleteActiveView = () => {
    if (workspace.views.length <= 1) {
      toast.error("至少保留一个视图页签");
      return;
    }
    const remaining = workspace.views.filter((v) => v.id !== activeView.id);
    setWorkspace({
      version: 1,
      activeViewId: remaining[0].id,
      views: remaining,
    });
  };

  const handleSmartGenerate = () => {
    const smart = generateSmartWidgets(devices, latestMap);
    if (smart.length === 0) {
      toast.error("暂无可用设备数据，请先确认云端设备已加载");
      return;
    }
    updateActiveWidgets(() => smart);
    toast.success(`已一键生成 ${smart.length} 个组件`);
  };

  const handleExportJson = () => {
    const blob = new Blob([JSON.stringify(workspace, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "lilyco-iot-studio.json";
    a.click();
    URL.revokeObjectURL(url);
    toast.success("已导出视图配置 JSON");
  };

  const handleImportJson = () => {
    const parsed = parseStudioJson(importText);
    if (!parsed) {
      toast.error("JSON 格式无效（需为 Lilyco Studio v1 配置）");
      return;
    }
    setWorkspace(parsed);
    setImportOpen(false);
    setImportText("");
    toast.success(`已导入 ${parsed.views.length} 个视图`);
  };

  return (
    <div className="space-y-4">
      {/* Studio Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white px-4 py-3 shadow-xs">
        {/* Multi-View Tabs */}
        <div className="flex flex-wrap items-center gap-1.5">
          {workspace.views.map((view) => {
            const active = view.id === activeView.id;
            return (
              <button
                key={view.id}
                type="button"
                onClick={() => setWorkspace((prev) => ({ ...prev, activeViewId: view.id }))}
                className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                  active
                    ? "bg-slate-900 text-white"
                    : "bg-slate-100 text-slate-700 hover:bg-slate-200"
                }`}
              >
                <LayoutGrid className="h-3.5 w-3.5" />
                {view.name}
                <span className={`text-[10px] ${active ? "text-slate-300" : "text-slate-400"}`}>
                  ({view.widgets.length})
                </span>
              </button>
            );
          })}
          <Button size="sm" variant="ghost" onClick={handleAddView} className="h-8 gap-1 px-2 text-xs">
            <FolderPlus className="h-3.5 w-3.5" />
            新建视图
          </Button>
          {workspace.views.length > 1 && editMode && (
            <button
              type="button"
              onClick={handleDeleteActiveView}
              title="删除当前视图"
              className="rounded-md p-1.5 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          )}
        </div>

        {/* Studio Actions */}
        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            onClick={() => setEditorTarget("new")}
            disabled={devices.length === 0}
            className="gap-1.5"
          >
            <Plus className="h-3.5 w-3.5" />
            添加视图组件
          </Button>
          <Button
            size="sm"
            variant="outline"
            onClick={handleSmartGenerate}
            disabled={devices.length === 0}
            className="gap-1.5"
          >
            <Sparkles className="h-3.5 w-3.5 text-amber-500" />
            一键智能生成
          </Button>
          <Button
            size="sm"
            variant={editMode ? "secondary" : "outline"}
            onClick={() => setEditMode((v) => !v)}
            className="gap-1.5"
          >
            {editMode ? <Eye className="h-3.5 w-3.5" /> : <Pencil className="h-3.5 w-3.5" />}
            {editMode ? "预览大屏" : "编辑画布"}
          </Button>
          <Button size="sm" variant="ghost" onClick={handleExportJson} title="导出 JSON">
            <Download className="h-3.5 w-3.5" />
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => setImportOpen((v) => !v)}
            title="导入 JSON（支持 AI 生成的大屏配置）"
          >
            <Upload className="h-3.5 w-3.5" />
          </Button>
        </div>
      </div>

      {/* JSON Import Drawer */}
      {importOpen && (
        <div className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs">
          <div className="mb-2 flex items-center justify-between">
            <span className="text-xs font-semibold text-slate-800">
              导入视图配置 JSON（可粘贴导出的备份或 AI 生成的 Studio JSON）
            </span>
            <button
              type="button"
              onClick={() => setImportOpen(false)}
              className="text-xs text-slate-400 hover:text-slate-700"
            >
              关闭
            </button>
          </div>
          <textarea
            rows={5}
            value={importText}
            onChange={(e) => setImportText(e.target.value)}
            placeholder='{"version": 1, "activeViewId": "...", "views": [...]}'
            className="w-full rounded-lg border border-slate-200 p-2.5 font-mono text-xs outline-none focus:border-slate-400"
          />
          <div className="mt-2 flex justify-end">
            <Button size="sm" onClick={handleImportJson} disabled={importText.trim() === ""}>
              确认导入并渲染
            </Button>
          </div>
        </div>
      )}

      {/* Widget Grid */}
      {activeView.widgets.length === 0 ? (
        <div className="flex flex-col items-center justify-center rounded-2xl border-2 border-dashed border-slate-200 bg-white px-6 py-16 text-center">
          <LayoutGrid className="mb-3 h-10 w-10 text-slate-300" />
          <h3 className="text-sm font-semibold text-slate-800">当前视图还没有组件</h3>
          <p className="mt-1 max-w-md text-xs text-slate-500">
            无需写一行代码：点击下方按钮自由添加 KPI、仪表盘、折线图、柱状图、控制开关或状态灯，或一键根据云端设备自动生成完整大屏。
          </p>
          <div className="mt-4 flex flex-wrap justify-center gap-2">
            <Button size="sm" onClick={() => setEditorTarget("new")} disabled={devices.length === 0}>
              <Plus className="mr-1 h-3.5 w-3.5" />
              添加第一个组件
            </Button>
            <Button
              size="sm"
              variant="outline"
              onClick={handleSmartGenerate}
              disabled={devices.length === 0}
            >
              <Sparkles className="mr-1 h-3.5 w-3.5 text-amber-500" />
              一键智能生成看板
            </Button>
          </div>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {activeView.widgets.map((widget, idx) => (
            <WidgetCard
              key={widget.id}
              widget={widget}
              device={devices.find((d) => d.DeviceID === widget.deviceId)}
              latest={latestMap[widget.deviceId]}
              samples={samplesByDevice[widget.deviceId] ?? []}
              editMode={editMode}
              canMoveLeft={idx > 0}
              canMoveRight={idx < activeView.widgets.length - 1}
              onMove={(dir) => handleMove(idx, dir)}
              onCycleSpan={() => handleCycleSpan(widget.id)}
              onEdit={() => setEditorTarget(widget)}
              onDelete={() => handleDeleteWidget(widget.id)}
              onSendCommand={onSendCommand}
            />
          ))}
        </div>
      )}

      {/* Editor Modal */}
      {editorTarget !== null && (
        <WidgetEditorModal
          initial={editorTarget === "new" ? null : editorTarget}
          devices={devices}
          latestMap={latestMap}
          onSave={handleSaveWidget}
          onClose={() => setEditorTarget(null)}
        />
      )}
    </div>
  );
}
