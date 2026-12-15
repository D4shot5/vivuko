import type { Layout } from "./fixture.ts";

export type Variant = {
  name: string;
  layout: Layout;
  dylib: boolean;
  env: Record<string, string>;
};

const RUST_LLD = { CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER: "rust-lld" };
const NO_DEBUG = { CARGO_PROFILE_DEV_DEBUG: "0" };

const EVERYWHERE: Variant[] = [
  { name: "static", layout: "single", dylib: false, env: {} },
  { name: "dylib", layout: "single", dylib: true, env: {} },
  { name: "split-static", layout: "split", dylib: false, env: {} },
  { name: "split-dylib", layout: "split", dylib: true, env: {} },
];

const WINDOWS: Variant[] = [
  { name: "dylib-lld", layout: "single", dylib: true, env: RUST_LLD },
  { name: "split-dylib-lld", layout: "split", dylib: true, env: RUST_LLD },
  {
    name: "split-dylib-lld-nodebug",
    layout: "split",
    dylib: true,
    env: { ...RUST_LLD, ...NO_DEBUG },
  },
];

const UNIX: Variant[] = [
  { name: "split-dylib-nodebug", layout: "split", dylib: true, env: NO_DEBUG },
];

export function variantsFor(platform: string, only: string[]): Variant[] {
  const all = [...EVERYWHERE, ...(platform === "win32" ? WINDOWS : UNIX)];
  const unknown = only.filter((name) => !all.some((variant) => variant.name === name));
  if (unknown.length > 0) {
    const known = all.map((variant) => variant.name).join(", ");
    throw new Error(`unknown variant ${unknown.join(", ")}; this platform has: ${known}`);
  }
  return only.length === 0 ? all : all.filter((variant) => only.includes(variant.name));
}

export function inTurns<T>(items: readonly T[], round: number): T[] {
  const start = items.length === 0 ? 0 : round % items.length;
  return [...items.slice(start), ...items.slice(0, start)];
}
