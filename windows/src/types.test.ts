import { describe, expect, it } from "vitest";
import { memorySummary, errorText } from "./types";
describe("real SSH output presentation", () => {
  it("reads procps memory output without inventing missing measurements", () => {
    expect(
      memorySummary(
        "              total used free shared buff/cache available\nMem:  8192 2048 1024 10 5120 6000\nSwap: 0 0 0",
      ),
    ).toEqual({ total: 8192, used: 2048, percent: 25 });
    expect(memorySummary("permission denied")).toBeNull();
    expect(memorySummary("Mem: 0 0 0")).toBeNull();
  });
  it("preserves backend messages", () => {
    expect(errorText({ message: "Permission denied" })).toBe(
      "Permission denied",
    );
    expect(errorText("Timeout")).toBe("Timeout");
  });
});
