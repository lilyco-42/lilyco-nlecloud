import {
  CartesianGrid,
  Legend,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";

export interface TrendSample {
  time: string;
  [tag: string]: string | number;
}

const LINE_COLORS = ["#2563eb", "#16a34a", "#ea580c", "#9333ea", "#0891b2"];

export function SensorChart({
  samples,
  tags,
  emptyLabel,
}: {
  samples: TrendSample[];
  tags: string[];
  emptyLabel: string;
}) {
  if (samples.length === 0 || tags.length === 0) {
    return (
      <div className="flex h-56 items-center justify-center rounded-lg border border-dashed text-sm text-muted-foreground">
        {emptyLabel}
      </div>
    );
  }

  return (
    <div className="h-64 w-full min-w-0">
      <ResponsiveContainer width="100%" height="100%">
        <LineChart data={samples} margin={{ top: 8, right: 16, left: 0, bottom: 0 }}>
          <CartesianGrid strokeDasharray="3 3" opacity={0.25} />
          <XAxis dataKey="time" tick={{ fontSize: 12 }} />
          <YAxis tick={{ fontSize: 12 }} width={48} />
          <Tooltip />
          <Legend />
          {tags.map((tag, idx) => (
            <Line
              key={tag}
              type="monotone"
              dataKey={tag}
              stroke={LINE_COLORS[idx % LINE_COLORS.length]}
              strokeWidth={2}
              dot={{ r: 3 }}
              isAnimationActive={false}
            />
          ))}
        </LineChart>
      </ResponsiveContainer>
    </div>
  );
}
