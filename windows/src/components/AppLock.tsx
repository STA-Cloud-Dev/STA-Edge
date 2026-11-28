import { useCallback, useEffect, useState, type ReactNode } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { LockKeyhole, ShieldCheck } from "lucide-react";
import { invoke } from "../services/api";
import { errorText } from "../types";
import { Button, Modal } from "./ui";
import { appName } from "../version";
interface Status {
  enabled: boolean;
  locked: boolean;
  idleMinutes: number;
  retrySeconds: number;
}
export function LockGate({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<Status | null>(null);
  const [error, setError] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const refresh = useCallback(async () => {
    if (!isTauri()) return;
    try {
      setStatus(await invoke<Status>("lock_status"));
      setError("");
    } catch (e) {
      setError(errorText(e));
    }
  }, []);
  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, 10000);
    const locked = () => refresh();
    window.addEventListener("sta-app-locked", locked);
    return () => {
      clearInterval(timer);
      window.removeEventListener("sta-app-locked", locked);
    };
  }, [refresh]);
  useEffect(() => {
    let last = 0;
    const activity = (e: Event) => {
      if (
        e.isTrusted &&
        status &&
        !status.locked &&
        Date.now() - last > 15000
      ) {
        last = Date.now();
        invoke("app_activity").catch(() => refresh());
      }
    };
    window.addEventListener("pointerdown", activity);
    window.addEventListener("keydown", activity);
    return () => {
      window.removeEventListener("pointerdown", activity);
      window.removeEventListener("keydown", activity);
    };
  }, [status, refresh]);
  if (!isTauri()) return children;
  if (!status || status.locked)
    return (
      <main className="app-lock-screen">
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            setBusy(true);
            try {
              await invoke("unlock_app", { password });
              setPassword("");
              await refresh();
            } catch (e) {
              setError(errorText(e));
            } finally {
              setBusy(false);
            }
          }}
        >
          <img src="/logo.png" alt="STA" />
          <LockKeyhole size={32} />
          <h1>{appName}</h1>
          <p>Ứng dụng đã khóa · Application locked</p>
          {status && (
            <label>
              PIN / Password
              <input
                type="password"
                autoFocus
                autoComplete="current-password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                required
              />
            </label>
          )}
          {error && <p className="error-box">{error}</p>}
          <Button disabled={busy || !status}>Mở khóa / Unlock</Button>
        </form>
      </main>
    );
  return children;
}
export function LockSettings({ lang }: { lang: string }) {
  const vi = lang !== "en";
  const [open, setOpen] = useState(false);
  const [status, setStatus] = useState<Status | null>(null);
  const [password, setPassword] = useState("");
  const [minutes, setMinutes] = useState(5);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  return (
    <>
      <div className="setting-row">
        <div>
          <h3>
            <ShieldCheck size={18} />
            App Lock
          </h3>
          <p>
            {vi
              ? "PIN hoặc mật khẩu, tự khóa khi không hoạt động; lưu riêng trên thiết bị."
              : "PIN/password and idle timeout, stored only on this device."}
          </p>
        </div>
        <div className="row-actions">
          <Button
            variant="outline"
            onClick={async () => {
              setStatus(await invoke<Status>("lock_status"));
              setPassword("");
              setOpen(true);
            }}
          >
            App Lock
          </Button>
          <Button
            variant="ghost"
            onClick={() =>
              invoke("lock_app").then(() =>
                window.dispatchEvent(new Event("sta-app-locked")),
              )
            }
          >
            <LockKeyhole size={16} />
          </Button>
        </div>
      </div>
      {open && (
        <Modal
          open
          title="App Lock"
          description={
            vi
              ? "Dùng tối thiểu 6 ký tự hoặc số. Không đồng bộ PIN sang Cloud."
              : "Use at least 6 characters/digits. The PIN is never synced to Cloud."
          }
          onClose={() => !busy && setOpen(false)}
        >
          <label>
            {status?.enabled
              ? vi
                ? "Mật khẩu mới để thay đổi, hoặc mật khẩu hiện tại để tắt"
                : "New password to change, or current password to disable"
              : "PIN / Password"}
            <input
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              minLength={6}
              autoComplete="new-password"
            />
          </label>
          <label>
            {vi ? "Tự khóa sau (phút)" : "Auto-lock after (minutes)"}
            <input
              type="number"
              min={1}
              max={120}
              value={minutes}
              onChange={(e) => setMinutes(Number(e.target.value))}
            />
          </label>
          {error && <p className="error-box">{error}</p>}
          <footer>
            {status?.enabled && (
              <Button
                disabled={busy}
                variant="destructive"
                onClick={async () => {
                  setBusy(true);
                  try {
                    await invoke("configure_lock", {
                      enabled: false,
                      password,
                      idleMinutes: minutes,
                    });
                    setOpen(false);
                  } catch (e) {
                    setError(errorText(e));
                  } finally {
                    setBusy(false);
                  }
                }}
              >
                {vi ? "Tắt khóa" : "Disable"}
              </Button>
            )}
            <Button
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                try {
                  await invoke("configure_lock", {
                    enabled: true,
                    password,
                    idleMinutes: minutes,
                  });
                  setPassword("");
                  setOpen(false);
                } catch (e) {
                  setError(errorText(e));
                } finally {
                  setBusy(false);
                }
              }}
            >
              {vi ? "Lưu" : "Save"}
            </Button>
          </footer>
        </Modal>
      )}
    </>
  );
}
