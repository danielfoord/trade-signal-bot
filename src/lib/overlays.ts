// What Claude's drawings become on the chart.

import type { Drawing } from "./types";

export interface Overlays {
  lines: { price: number; title: string }[];
  segments: { title: string; points: [{ time: string; value: number }, { time: string; value: number }] }[];
  markers: { time: string; price: number; text: string }[];
}

export function overlays(drawings: Drawing[]): Overlays {
  const result: Overlays = { lines: [], segments: [], markers: [] };
  for (const d of drawings) {
    if (d.kind === "level") result.lines.push({ price: d.price, title: d.label });
    else if (d.kind === "zone") result.lines.push({ price: d.low, title: d.label }, { price: d.high, title: "" });
    else if (d.kind === "marker") result.markers.push({ time: d.at, price: d.price, text: d.label });
    else {
      const ends = [
        { time: d.from, value: d.from_price },
        { time: d.to, value: d.to_price },
      ].sort((a, b) => a.time.localeCompare(b.time)) as Overlays["segments"][number]["points"];
      // A line needs two different times.
      if (ends[0].time !== ends[1].time) result.segments.push({ title: d.label, points: ends });
    }
  }
  return result;
}

/** The colour of a strategy's n-th line, on the chart and in its legend. */
export const lineColour = (n: number): string => ["--brand", "--warn", "--medium", "--control-line"][n % 4]!;
