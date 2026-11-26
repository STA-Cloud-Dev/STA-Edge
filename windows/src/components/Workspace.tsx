import { useEffect, useState, type FormEvent } from "react";
import { invoke } from "../services/api";
import { Cloud, Database, LoaderCircle, RefreshCw, Save } from "lucide-react";
import { Button, Modal } from "./ui";
import { errorText } from "../types";

export interface WorkspaceStatus {
  mode: "local" | "cloud";
  name: string;
  engine: string;
  revision: number;
  pending: boolean;
}
export const localWorkspace: WorkspaceStatus = {
  mode: "local",
  name: "Local Workspace",
  engine: "SQLite",
  revision: 0,
  pending: false,
};
export function WorkspaceDialog({
  status,
  lang,
  onClose,
  onChanged,
}: {
  status: WorkspaceStatus;
  lang: string;
  onClose: () => void;
  onChanged: () => Promise<void>;
}) {
  const vi = lang !== "en";
  const [mode, setMode] = useState<"local" | "cloud">(status.mode);
  const [config, setConfig] = useState({
    name: "STA Cloud",
    engine: "mysql",
    host: "",
    port: 3306,
    database: "",
    username: "",
    password: "",
    workspaceId: "default",
    tls: true,
  });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [discard, setDiscard] = useState(false);
  const [remember, setRemember] = useState(true);
  const [profiles, setProfiles] = useState<
    {
      id: string;
      name: string;
      engine: string;
      location: string;
      workspaceId: string;
    }[]
  >([]);
  useEffect(() => {
    invoke<typeof profiles>("list_workspace_profiles")
      .then(setProfiles)
      .catch((e) => setError(errorText(e)));
  }, []);
  async function act(command: string, args: Record<string, unknown>) {
    setBusy(true);
    setError("");
    try {
      await invoke(command, args);
      setConfig((c) => ({ ...c, password: "" }));
      await onChanged();
      onClose();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }
  function submit(e: FormEvent) {
    e.preventDefault();
    act(
      mode === "local" ? "use_local_workspace" : "connect_workspace",
      mode === "local" ? { discard } : { config, discard, remember },
    );
  }
  return (
    <Modal
      open
      title="Workspaces"
      description={
        vi
          ? "Chọn nơi lưu cấu hình. Cùng database và Workspace ID sẽ dùng chung một không gian làm việc."
          : "Choose where your configuration lives. The same database and Workspace ID open the same workspace."
      }
      onClose={() => !busy && onClose()}
    >
      <div className="workspace-current">
        <div>
          {status.mode === "cloud" ? (
            <Cloud size={20} />
          ) : (
            <Database size={20} />
          )}
          <strong>{status.name}</strong>
          <span className="badge info">{status.engine}</span>
        </div>
        {status.mode === "cloud" && (
          <p>
            Revision {status.revision} ·{" "}
            {status.pending
              ? vi
                ? "Có thay đổi chưa lưu Cloud"
                : "Cloud changes pending"
              : vi
                ? "Đã lưu lên Cloud"
                : "Saved to Cloud"}
          </p>
        )}
      </div>
      {status.mode === "cloud" && (
        <div className="workspace-actions">
          <Button
            variant="outline"
            disabled={busy || (status.pending && !discard)}
            onClick={() => act("sync_workspace", { discard })}
          >
            <RefreshCw size={15} />
            {vi ? "Đồng bộ từ Cloud" : "Sync from Cloud"}
          </Button>
          <Button disabled={busy} onClick={() => act("push_workspace", {})}>
            <Save size={15} />
            Save Cloud
          </Button>
        </div>
      )}
      {status.pending && (
        <label className="check-label">
          <input
            type="checkbox"
            checked={discard}
            onChange={(e) => setDiscard(e.target.checked)}
          />
          {vi
            ? "Tôi đồng ý bỏ thay đổi chưa lưu khi tải lại / chuyển Workspace."
            : "Discard unsaved changes when syncing or switching Workspace."}
        </label>
      )}
      {!!profiles.length && (
        <div className="workspace-profiles">
          {profiles.map((profile) => (
            <button
              type="button"
              key={profile.id}
              disabled={busy || (status.pending && !discard)}
              onClick={() =>
                act("connect_saved_workspace", { id: profile.id, discard })
              }
            >
              <Cloud size={17} />
              <span>
                <strong>{profile.name}</strong>
                <small>
                  {profile.engine} · {profile.location} · {profile.workspaceId}
                </small>
              </span>
            </button>
          ))}
        </div>
      )}
      <form onSubmit={submit}>
        <div className="workspace-tabs">
          <button
            type="button"
            className={mode === "local" ? "chosen" : ""}
            onClick={() => setMode("local")}
          >
            <Database size={20} />
            <strong>Local Workspace</strong>
            <small>SQLite · OS Secure Storage</small>
          </button>
          <button
            type="button"
            className={mode === "cloud" ? "chosen" : ""}
            onClick={() => setMode("cloud")}
          >
            <Cloud size={20} />
            <strong>Cloud Workspace</strong>
            <small>MySQL / MariaDB / PostgreSQL</small>
          </button>
        </div>
        {mode === "cloud" ? (
          <>
            <div className="form-grid">
              <label>
                {vi ? "Tên Workspace" : "Workspace name"}
                <input
                  required
                  maxLength={100}
                  value={config.name}
                  onChange={(e) =>
                    setConfig((c) => ({ ...c, name: e.target.value }))
                  }
                />
              </label>
              <label>
                Database Engine
                <select
                  value={config.engine}
                  onChange={(e) =>
                    setConfig((c) => ({
                      ...c,
                      engine: e.target.value,
                      port: e.target.value === "postgres" ? 5432 : 3306,
                    }))
                  }
                >
                  <option value="mysql">MySQL</option>
                  <option value="mariadb">MariaDB</option>
                  <option value="postgres">PostgreSQL</option>
                </select>
              </label>
              <label>
                Database Host
                <input
                  required
                  value={config.host}
                  onChange={(e) =>
                    setConfig((c) => ({ ...c, host: e.target.value }))
                  }
                  placeholder="db.example.com"
                />
              </label>
              <label>
                Port
                <input
                  type="number"
                  min={1}
                  max={65535}
                  required
                  value={config.port}
                  onChange={(e) =>
                    setConfig((c) => ({ ...c, port: Number(e.target.value) }))
                  }
                />
              </label>
              <label>
                Database Name
                <input
                  required
                  value={config.database}
                  onChange={(e) =>
                    setConfig((c) => ({ ...c, database: e.target.value }))
                  }
                />
              </label>
              <label>
                Workspace ID
                <input
                  required
                  pattern="[a-zA-Z0-9_-]{1,64}"
                  value={config.workspaceId}
                  onChange={(e) =>
                    setConfig((c) => ({ ...c, workspaceId: e.target.value }))
                  }
                />
              </label>
              <label>
                Database Username
                <input
                  required
                  autoComplete="off"
                  value={config.username}
                  onChange={(e) =>
                    setConfig((c) => ({ ...c, username: e.target.value }))
                  }
                />
              </label>
              <label>
                Database Password
                <input
                  type="password"
                  autoComplete="new-password"
                  value={config.password}
                  onChange={(e) =>
                    setConfig((c) => ({ ...c, password: e.target.value }))
                  }
                />
              </label>
            </div>
            <label className="check-label">
              <input
                type="checkbox"
                checked={config.tls}
                onChange={(e) =>
                  setConfig((c) => ({ ...c, tls: e.target.checked }))
                }
              />
              TLS ·{" "}
              {vi
                ? "Xác minh chứng chỉ máy chủ database"
                : "Verify database server certificate"}
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={remember}
                onChange={(e) => setRemember(e.target.checked)}
              />
              {vi
                ? "Nhớ kết nối Workspace trên thiết bị này (Secure Storage)"
                : "Remember Workspace connection on this device (Secure Storage)"}
            </label>
            <p className="workspace-note">
              {vi
                ? "Cloud lưu trực tiếp cấu hình và credential, không mã hóa payload theo lựa chọn khi thiết kế. Tài khoản database có thể đọc toàn bộ. Kết nối Cloud không ghi dữ liệu Node/Key xuống ổ đĩa. Có thể nhớ kết nối trên thiết bị; cấu hình Node/Key Cloud không lưu xuống ổ đĩa."
                : "Cloud stores configuration and credentials directly without payload encryption. Database users can read them. Cloud Node/Key data stays in memory on this device. Connection profiles can be remembered on this device using DPAPI."}
            </p>
          </>
        ) : (
          <p className="workspace-note">
            {vi
              ? "Dữ liệu lưu riêng trên thiết bị này bằng SQLite. Mật khẩu và SSH Key được mã hóa bằng OS Secure Storage. Không tự gửi dữ liệu Local lên Cloud."
              : "Data is stored on this device in SQLite. Passwords and SSH Keys use OS Secure Storage. Local data is not automatically uploaded to Cloud."}
          </p>
        )}
        {error && (
          <p className="error-box" role="alert">
            {error}
          </p>
        )}
        <footer>
          <Button
            type="button"
            variant="outline"
            disabled={busy}
            onClick={onClose}
          >
            {vi ? "Đóng" : "Close"}
          </Button>
          <Button disabled={busy || (status.pending && !discard)}>
            {busy ? (
              <LoaderCircle size={16} className="spin" />
            ) : mode === "cloud" ? (
              <Cloud size={16} />
            ) : (
              <Database size={16} />
            )}{" "}
            {vi
              ? mode === "cloud"
                ? "Kết nối Workspace"
                : "Dùng Local Workspace"
              : mode === "cloud"
                ? "Connect Workspace"
                : "Use Local Workspace"}
          </Button>
        </footer>
      </form>
    </Modal>
  );
}
