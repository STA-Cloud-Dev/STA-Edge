import { appName, appVersion } from "../version";
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Download, RefreshCw, ShieldCheck } from "lucide-react";
import { invoke } from "../services/api";
import { Button, Modal } from "./ui";
import { errorText } from "../types";
export interface UpdateInfo {
  available: boolean;
  current: string;
  version: string | null;
  notes: string;
  token: string | null;
  message: string;
}
export function UpdateDialog({
  update,
  lang,
  onClose,
}: {
  update: UpdateInfo;
  lang: string;
  onClose: () => void;
}) {
  const vi = lang !== "en";
  const android = /Android/i.test(navigator.userAgent);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [progress, setProgress] = useState<{
    phase: string;
    downloaded?: number;
    total?: number;
  } | null>(null);
  useEffect(() => {
    const listener = listen<{
      phase: string;
      downloaded?: number;
      total?: number;
    }>("update-progress", (e) => setProgress(e.payload));
    return () => {
      listener.then((f) => f());
    };
  }, []);
  return (
    <Modal
      open
      title={vi ? "Có bản cập nhật mới" : "Update available"}
      description={`${update.current} → ${update.version}`}
      onClose={() => !busy && onClose()}
    >
      <p className="management-hint">
        {android
          ? vi
            ? "Tải APK ngay trong ứng dụng, xác minh chữ ký rồi mở màn hình Cài đặt của Android. Dữ liệu cũ được giữ khi cập nhật cùng package/khóa ký; không gỡ ứng dụng."
            : "Download and verify the APK inside this app, then confirm Android installation. Existing data is retained with the same package and signing key; do not uninstall."
          : vi
            ? "Bạn có muốn tải bộ cài đã xác minh chữ ký và cập nhật ngay? Ứng dụng sẽ đóng khi khởi chạy bộ cài và mở lại sau khi cài xong."
            : "Download the signed installer and update now? The application closes when the installer starts and restarts after installation."}
      </p>
      <pre className="release-notes">{update.notes}</pre>
      {busy && (
        <div className="update-progress">
          <p>
            {progress?.phase === "install"
              ? vi
                ? "Đang khởi chạy bộ cài…"
                : "Starting installer…"
              : vi
                ? "Đang tải bản cập nhật…"
                : "Downloading update…"}
          </p>
          {progress?.total ? (
            <progress max={progress.total} value={progress.downloaded ?? 0} />
          ) : (
            <progress />
          )}
        </div>
      )}
      {error && <p className="error-box">{error}</p>}
      <footer>
        <Button variant="outline" disabled={busy} onClick={onClose}>
          {vi ? "Để sau" : "Later"}
        </Button>
        <Button
          disabled={busy}
          onClick={async () => {
            setBusy(true);
            setError("");
            try {
              await invoke("install_update", {
                token: update.token,
                confirm: true,
              });
              if (android) setBusy(false);
            } catch (e) {
              setError(errorText(e));
              setBusy(false);
            }
          }}
        >
          <Download size={15} />
          {vi ? "Cập nhật ngay" : "Update now"}
        </Button>
      </footer>
    </Modal>
  );
}
export function Updates({
  lang,
  onAvailable,
}: {
  lang: string;
  onAvailable: (update: UpdateInfo) => void;
}) {
  const vi = lang !== "en";
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<UpdateInfo | null>(null);
  const [error, setError] = useState("");
  return (
    <>
      <div className="page-heading">
        <div>
          <span className="eyebrow">SYSTEM / UPDATES</span>
          <h1>Check Update</h1>
          <p>
            {appName} · v{appVersion}
          </p>
        </div>
        <Button
          disabled={busy}
          onClick={async () => {
            setBusy(true);
            setError("");
            try {
              const result = await invoke<UpdateInfo>("check_update");
              setResult(result);
              if (result.available) onAvailable(result);
            } catch (e) {
              setError(errorText(e));
            } finally {
              setBusy(false);
            }
          }}
        >
          <RefreshCw size={15} className={busy ? "spin" : ""} />
          {vi ? "Kiểm tra bản mới" : "Check for updates"}
        </Button>
      </div>
      <section className="panel update-panel">
        <ShieldCheck size={33} />
        <h2>
          {vi ? "Cập nhật từ GitHub Releases" : "Updates from GitHub Releases"}
        </h2>
        <p>github.com/STA-Cloud-Dev/STA-Edge/releases</p>
        <p className="management-hint">
          {vi
            ? "Chỉ tải và chạy bộ cài sau khi bạn đồng ý. Chữ ký được kiểm tra bằng khóa công khai đi kèm ứng dụng. Không tự bỏ qua lỗi chữ ký."
            : "The installer is downloaded and launched only after confirmation. Its signature is checked against the application’s public key."}
        </p>
        {result && <p className="operation-notice">{result.message}</p>}
        {error && <p className="error-box">{error}</p>}
      </section>
    </>
  );
}
