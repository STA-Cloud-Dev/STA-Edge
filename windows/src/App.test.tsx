// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import App from "./App";
import { appName, appVersion } from "./version";
import metadata from "../package.json";

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));
beforeEach(() => {
  vi.stubGlobal(
    "matchMedia",
    vi.fn(() => ({
      matches: true,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })),
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("shows the current package version and product name in About", () => {
  render(<App />);
  fireEvent.click(screen.getByRole("button", { name: "Cài đặt" }));
  const row = screen
    .getByRole("heading", { name: "Về ứng dụng" })
    .closest(".setting-row")!;
  expect(appVersion).toBe(metadata.version);
  expect(
    within(row as HTMLElement).getByText(`v${metadata.version}`),
  ).toBeTruthy();
  expect(
    within(row as HTMLElement).getByText(new RegExp(appName)),
  ).toBeTruthy();
  expect(appName).toBe("STA Proxy Manager SSL");
});
