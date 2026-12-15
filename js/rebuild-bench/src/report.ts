import { EDIT_KINDS, type EditKind } from "./fixture.ts";

export type Samples = Record<EditKind, number[]>;
export type Result = { name: string; samples: Samples };

export function median(values: readonly number[]): number {
  const sorted = [...values].sort((left, right) => left - right);
  const upper = sorted[Math.floor(sorted.length / 2)];
  const lower = sorted[Math.floor((sorted.length - 1) / 2)];
  if (upper === undefined || lower === undefined) {
    throw new Error("median of no values");
  }
  return (upper + lower) / 2;
}

function cell(values: readonly number[]): string {
  const seconds = (ms: number) => (ms / 1000).toFixed(2);
  return `${seconds(median(values))} (${seconds(Math.min(...values))}-${seconds(Math.max(...values))})`;
}

export function table(results: readonly Result[]): string {
  const rows = results.map(
    ({ name, samples }) =>
      `| ${name} | ${EDIT_KINDS.map((kind) => cell(samples[kind])).join(" | ")} |`,
  );
  return [
    `| Variant | ${EDIT_KINDS.join(" | ")} |`,
    `|---|${EDIT_KINDS.map(() => "---|").join("")}`,
    ...rows,
  ].join("\n");
}
