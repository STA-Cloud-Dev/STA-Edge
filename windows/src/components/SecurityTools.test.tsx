// @vitest-environment jsdom
import { afterEach, beforeEach, describe, it, expect, vi } from "vitest";
import {
  cleanup,
  render,
  screen,
  fireEvent,
  waitFor,
} from "@testing-library/react";
import { LockGate } from "./AppLock";
import { HealthPackages } from "./HealthPackages";
import { invoke } from "../services/api";
import { emptyNode } from "../types";
vi.mock("../services/api", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
const call = vi.mocked(invoke);
afterEach(cleanup);
beforeEach(() => vi.clearAllMocks());
describe("App Lock and package confirmation", () => {
  it("does not render configuration while locked", async () => {
    let locked = true;
    call.mockImplementation(async (command) => {
      if (command === "lock_status")
        return { enabled: true, locked, idleMinutes: 5, retrySeconds: 0 };
      if (command === "unlock_app") {
        locked = false;
        return;
      }
      return;
    });
    render(
      <LockGate>
        <div>Private Node configuration</div>
      </LockGate>,
    );
    await screen.findByLabelText("PIN / Password");
    expect(screen.queryByText("Private Node configuration")).toBeNull();
    fireEvent.change(screen.getByLabelText("PIN / Password"), {
      target: { value: "fixture-password" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Mở khóa / Unlock" }));
    await screen.findByText("Private Node configuration");
    expect(call).toHaveBeenCalledWith("unlock_app", {
      password: "fixture-password",
    });
  });
  it("shows the package plan and waits before installing anything", async () => {
    call.mockImplementation(async (command) => {
      if (command === "plan_package")
        return {
          package: "caddy",
          action: "install",
          distribution: "debian 12",
          currentVersion: "",
          source: "Official signed repository",
          warning: "May restart services",
        };
      if (command === "apply_package") return { id: "fixture-package-task" };
      return;
    });
    render(
      <HealthPackages
        page="packages"
        lang="en"
        node={{
          ...emptyNode(),
          id: "fixture-node",
          name: "Fixture",
          host: "127.0.0.1",
        }}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Review plan" }));
    await screen.findByRole("dialog");
    expect(call.mock.calls.some(([c]) => c === "apply_package")).toBe(false);
    fireEvent.click(
      screen.getByRole("button", { name: "Confirm install/update" }),
    );
    await waitFor(() =>
      expect(call).toHaveBeenCalledWith("apply_package", {
        id: "fixture-node",
        package: "caddy",
        action: "install",
        confirm: true,
      }),
    );
  });
});
