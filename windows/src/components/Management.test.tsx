// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { Management } from "./Management";
import { UpdateDialog } from "./Updates";
import { invoke } from "../services/api";
import { emptyNode } from "../types";
vi.mock("../services/api", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));
const call = vi.mocked(invoke);
const node = {
  ...emptyNode(),
  id: "fixture-node",
  name: "Fixture VPS",
  host: "127.0.0.1",
};
const task = {
  id: "fixture-task",
  kind: "service",
  summary: "Fixture action",
  createdAt: "2026-11-26T00:00:00Z",
  service: "caddy",
  caddyfile: node.caddyfile,
};
const props = {
  node,
  lang: "vi",
  onError: vi.fn(),
  onDirty: vi.fn(),
  onNavigate: vi.fn(),
};
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});
beforeEach(() => {
  vi.clearAllMocks();
  call.mockImplementation(async (command) =>
    command === "list_remote_tasks" ? [] : task,
  );
});
describe("remote operations require review and confirmation", () => {
  it("requires confirmation before deleting a certificate", async () => {
    call.mockImplementation(async (command) => {
      if (command === "list_certificates")
        return [
          {
            name: "fixture.test",
            domains: ["fixture.test"],
            expiration: "2027-01-01",
            certificatePath: "/etc/letsencrypt/live/fixture.test/fullchain.pem",
            privateKeyPath: "/etc/letsencrypt/live/fixture.test/privkey.pem",
            authenticator: "webroot",
          },
        ];
      if (command === "list_remote_tasks") return [];
      return task;
    });
    render(<Management {...props} page="certbot" />);
    fireEvent.click(
      await screen.findByRole("button", { name: "Xóa chứng chỉ" }),
    );
    expect(
      call.mock.calls.some(([command]) => command === "delete_certificate"),
    ).toBe(false);
    fireEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Hủy" }),
    );
    expect(
      call.mock.calls.some(([command]) => command === "delete_certificate"),
    ).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Xóa chứng chỉ" }));
    fireEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", {
        name: "Xác nhận",
      }),
    );
    await waitFor(() =>
      expect(call).toHaveBeenCalledWith("delete_certificate", {
        id: node.id,
        certificate: "fixture.test",
        confirm: true,
      }),
    );
  });
  it("allows dismissing or retrying after Android opens its installer", async () => {
    vi.spyOn(window.navigator, "userAgent", "get").mockReturnValue(
      "Mozilla/5.0 Android",
    );
    call.mockResolvedValue(undefined);
    render(
      <UpdateDialog
        lang="en"
        update={{
          available: true,
          current: "0.1.0",
          version: "0.1.1",
          notes: "Fixture",
          token: "fixture",
          message: "Available",
        }}
        onClose={vi.fn()}
      />,
    );
    const update = screen.getByRole("button", { name: "Update now" });
    fireEvent.click(update);
    await waitFor(() => expect(update.hasAttribute("disabled")).toBe(false));
    expect(
      screen.getByRole("button", { name: "Later" }).hasAttribute("disabled"),
    ).toBe(false);
  });
  it("does not stop Caddy before the explicit confirmation", async () => {
    render(<Management {...props} page="service" />);
    const stop = screen.getByRole("button", { name: "Stop" });
    await waitFor(() => expect(stop.hasAttribute("disabled")).toBe(false));
    fireEvent.click(stop);
    expect(
      call.mock.calls.some(([command]) => command === "service_action"),
    ).toBe(false);
    fireEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", {
        name: "Xác nhận",
      }),
    );
    await waitFor(() =>
      expect(call).toHaveBeenCalledWith("service_action", {
        id: node.id,
        action: "stop",
        confirm: true,
      }),
    );
  });
  it("summarizes a complex site deletion and keeps cancellation read-only", async () => {
    const site = {
      file: node.caddyfile,
      start: 2,
      end: 97,
      addresses: ["drive.test"],
      upstreams: ["127.0.0.1:25000"],
      simple: false,
      ssl: "auto",
      compression: true,
      accessLog: false,
      body: "drive.test { ... }",
    };
    call.mockImplementation(async (command) => {
      if (command === "load_configuration")
        return {
          main: site.file,
          documents: [{ path: site.file, content: site.body }],
          sites: [site],
          checksum: "fixture",
        };
      return {
        token: "review",
        diff: "@@ -1 +0,0 @@\n-drive.test {\n-}",
        validation: "OK",
      };
    });
    render(<Management {...props} page="domains" />);
    fireEvent.click(await screen.findByRole("button", { name: "Xóa Domain" }));
    const dialog = within(await screen.findByRole("dialog"));
    expect(dialog.getByText("drive.test")).toBeTruthy();
    expect(dialog.getByText("127.0.0.1:25000")).toBeTruthy();
    expect(dialog.getByText(/Bản ghi DNS và chứng chỉ Certbot/)).toBeTruthy();
    expect(dialog.getByText(/Chi tiết thay đổi/).closest("details")?.open).toBe(
      false,
    );
    fireEvent.click(dialog.getByRole("button", { name: "Hủy" }));
    expect(call.mock.calls.some(([cmd]) => cmd === "apply_change")).toBe(false);
  });
  it("requires a validated diff before applying a Domain", async () => {
    call.mockImplementation(async (command) => {
      if (command === "load_configuration")
        return {
          main: node.caddyfile,
          root: "/etc/caddy",
          checksum: "fixture-checksum",
          documents: [{ path: node.caddyfile, content: "", checksum: "empty" }],
          sites: [],
        };
      if (command === "prepare_change")
        return {
          token: "fixture-preview",
          summary: "add",
          diff: "+ a.test {\n+ reverse_proxy 127.0.0.1:3000\n+ }",
          validation: "Valid",
        };
      if (command === "list_remote_tasks") return [];
      return task;
    });
    render(<Management {...props} page="domains" />);
    const add = screen.getByRole("button", { name: "Thêm Domain" });
    await waitFor(() => expect(add.hasAttribute("disabled")).toBe(false));
    fireEvent.click(add);
    fireEvent.change(screen.getByLabelText("Domain / Subdomain"), {
      target: { value: "a.test" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Xem trước thay đổi" }));
    const review = within(
      await screen.findByRole("dialog", { name: "Thêm tên miền" }),
    );
    expect(review.getByText("a.test")).toBeTruthy();
    expect(review.getByText("127.0.0.1:3000")).toBeTruthy();
    expect(
      call.mock.calls.some(([command]) => command === "apply_change"),
    ).toBe(false);
    fireEvent.click(review.getByRole("button", { name: "Thêm tên miền" }));
    await waitFor(() =>
      expect(call).toHaveBeenCalledWith("apply_change", {
        token: "fixture-preview",
        mode: "reload",
        confirm: true,
      }),
    );
  });
  it("does not download an update before consent and does not bypass a signature error", async () => {
    call.mockRejectedValue({ message: "Signature verification failed" });
    render(
      <UpdateDialog
        lang="en"
        update={{
          available: true,
          current: "0.2.0",
          version: "0.3.0",
          notes: "Fixture release",
          token: "fixture-update",
          message: "Available",
        }}
        onClose={vi.fn()}
      />,
    );
    expect(call).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Update now" }));
    await screen.findByText("Signature verification failed");
    expect(call).toHaveBeenCalledTimes(1);
    expect(call).toHaveBeenCalledWith("install_update", {
      token: "fixture-update",
      confirm: true,
    });
  });
});
