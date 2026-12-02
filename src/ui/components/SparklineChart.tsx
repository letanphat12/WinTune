import { useId, useMemo, type ReactElement } from "react";

export interface SparklineChartProps {
  data: number[];
  max?: number;
  color?: string;
  height?: number;
  label?: string;
}

const VIEW_WIDTH = 100;
const PADDING_Y = 3;

interface Point {
  x: number;
  y: number;
}

function buildSmoothPath(points: readonly Point[]): string {
  if (points.length === 0) return "";
  const first = points[0];
  if (points.length === 1) return `M ${first.x} ${first.y}`;
  let d = `M ${first.x} ${first.y}`;
  for (let i = 1; i < points.length; i += 1) {
    const prev = points[i - 1];
    const curr = points[i];
    const midX = (prev.x + curr.x) / 2;
    d += ` C ${midX} ${prev.y}, ${midX} ${curr.y}, ${curr.x} ${curr.y}`;
  }
  return d;
}

export function SparklineChart({
  data,
  max,
  color = "#0ea5e9",
  height = 54,
  label,
}: SparklineChartProps): ReactElement {
  const gradientId = `spark-${useId().replace(/:/g, "")}`;

  const { linePath, areaPath } = useMemo(() => {
    const clean = data.filter((v) => Number.isFinite(v));
    if (clean.length === 0) return { linePath: "", areaPath: "" };
    const series = clean.length === 1 ? [clean[0], clean[0]] : clean;
    const peak = max !== undefined && max > 0 ? max : Math.max(...series, 1);
    const usable = height - PADDING_Y * 2;
    const step = VIEW_WIDTH / (series.length - 1);

    const pts: Point[] = series.map((v, i) => {
      const ratio = Math.min(Math.max(v / peak, 0), 1);
      return { x: i * step, y: PADDING_Y + usable * (1 - ratio) };
    });

    const line = buildSmoothPath(pts);
    const last = pts[pts.length - 1];
    const area = `${line} L ${last.x} ${height} L 0 ${height} Z`;
    return { linePath: line, areaPath: area };
  }, [data, max, height]);

  return (
    <div className="w-full" data-testid="sparkline">
      <svg
        viewBox={`0 0 ${VIEW_WIDTH} ${height}`}
        preserveAspectRatio="none"
        width="100%"
        height={height}
        role="img"
        aria-label={label ?? "Biểu đồ xu hướng"}
        className="block overflow-visible"
      >
        {label && <title>{label}</title>}
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={color} stopOpacity={0.32} />
            <stop offset="100%" stopColor={color} stopOpacity={0} />
          </linearGradient>
        </defs>
        {linePath ? (
          <>
            <path d={areaPath} fill={`url(#${gradientId})`} />
            <path
              d={linePath}
              fill="none"
              stroke={color}
              strokeWidth={1.8}
              strokeLinecap="round"
              strokeLinejoin="round"
              vectorEffect="non-scaling-stroke"
            />
          </>
        ) : (
          <line
            x1={0}
            x2={VIEW_WIDTH}
            y1={height - PADDING_Y}
            y2={height - PADDING_Y}
            stroke="currentColor"
            strokeOpacity={0.2}
            strokeDasharray="2 2"
            vectorEffect="non-scaling-stroke"
          />
        )}
      </svg>
    </div>
  );
}
