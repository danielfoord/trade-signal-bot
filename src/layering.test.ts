import { describe, expect, it } from "vitest";

const sources = import.meta.glob(["./**/*.{ts,svelte}", "!./**/*.test.ts"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const users = (of: RegExp) =>
  Object.entries(sources)
    .filter(([, text]) => of.test(text))
    .map(([file]) => file);

describe("layers", () => {
  it("only tauri.ts talks to Tauri", () => {
    expect(users(/from "@tauri-apps/)).toEqual(["./lib/tauri.ts"]);
  });

  it("only main.ts chooses which program to talk to", () => {
    expect(users(/from "\.\.?\/(lib\/)?(tauri|fake)"/)).toEqual(["./main.ts"]);
  });
});
