import { useState } from "react";
import { ShieldCheck, RefreshCw } from "lucide-react";
import { invoke } from "../services/api";
import { errorText, type NodeRecord } from "../types";
import { Button, Modal } from "./ui";
interface Check {
  check: string;
  target: string;
  status: string;
  detail: string;
  durationMs: number;
}
interface Plan {
  package: string;
  action: string;
  distribution: string;
  currentVersion: string;
  source: string;
  warning: string;
}
export function HealthPackages({
  page,
  node,
  lang,
  initialDomain,
}: {
  page: "health" | "packages";
  node: NodeRecord | undefined;
  lang: string;
  initialDomain?: string;
}) {
  const vi = lang !== "en";
  const [domain, setDomain] = useState(initialDomain ?? "");
  const [upstreams, setUpstreams] = useState("");
  const [checks, setChecks] = useState<Check[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [pkg, setPkg] = useState("caddy");
  const [action, setAction] = useState("install");
  const [plan, setPlan] = useState<Plan | null>(null);
  const [notice, setNotice] = useState("");
  return (
    <>
      <div className="page-heading">
        <div>
          <span className="eyebrow">
            {node ? `${node.name} · ${node.host}` : "Select Node"}
          </span>
          <h1>
            {page === "health" ? "DNS / HTTPS Health Check" : "Package Manager"}
          </h1>
          <p>
            {page === "health"
              ? vi
                ? "DNS, HTTP/HTTPS, chuyển hướng, IPv4/IPv6, TLS/hostname/chain và backend từ VPS."
                : "DNS, HTTP/HTTPS, redirects, IPv4/IPv6, TLS/hostname/chain and backend checks from the VPS."
              : vi
                ? "Cài đặt/cập nhật package đã cho phép, chỉ sau khi xem kế hoạch và xác nhận."
                : "Install/update allowlisted packages after reviewing and confirming the plan."}
          </p>
        </div>
      </div>
      {error && <div className="error-banner">{error}</div>}
      {notice && <div className="operation-notice">{notice}</div>}
      <section className="panel health-form">
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (!node) return;
            setBusy(true);
            setError("");
            try {
              if (page === "health")
                setChecks(
                  await invoke<Check[]>("check_domain_health", {
                    id: node.id,
                    request: {
                      domain: domain.trim(),
                      upstreams: upstreams.split(/[\s,]+/).filter(Boolean),
                    },
                  }),
                );
              else
                setPlan(
                  await invoke<Plan>("plan_package", {
                    id: node.id,
                    package: pkg,
                    action,
                  }),
                );
            } catch (e) {
              setError(errorText(e));
            } finally {
              setBusy(false);
            }
          }}
        >
          {page === "health" ? (
            <>
              <label>
                Domain
                <input
                  required
                  value={domain}
                  onChange={(e) => setDomain(e.target.value)}
                  placeholder="gonuts.cyou"
                />
              </label>
              <label>
                Upstreams ({vi ? "tùy chọn" : "optional"})
                <textarea
                  value={upstreams}
                  onChange={(e) => setUpstreams(e.target.value)}
                  placeholder="127.0.0.1:49999"
                />
              </label>
              <p className="management-hint">
                {vi
                  ? "IP DNS khác IP Node có thể do CDN/proxy. Backend chỉ kiểm tra trong Node đang quản lý."
                  : "Different DNS and Node addresses can be expected with a CDN/proxy. Backend checks run only on the managed Node."}
              </p>
            </>
          ) : (
            <>
              <label>
                Package
                <select value={pkg} onChange={(e) => setPkg(e.target.value)}>
                  <option value="caddy">Caddy (official stable)</option>
                  <option value="certbot">Certbot</option>
                  <option value="python3-certbot-dns-cloudflare">
                    Certbot DNS Cloudflare plugin
                  </option>
                </select>
              </label>
              <label>
                Action
                <select
                  value={action}
                  onChange={(e) => setAction(e.target.value)}
                >
                  <option value="install">Install</option>
                  <option value="update">Update</option>
                </select>
              </label>
            </>
          )}
          <Button disabled={busy || !node}>
            {busy ? (
              <RefreshCw size={16} className="spin" />
            ) : (
              <ShieldCheck size={16} />
            )}{" "}
            {page === "health"
              ? vi
                ? "Kiểm tra"
                : "Run checks"
              : vi
                ? "Xem kế hoạch"
                : "Review plan"}
          </Button>
        </form>
      </section>
      {checks.length > 0 && (
        <div className="health-results">
          {checks.map((check, i) => (
            <section className="panel" key={i}>
              <header>
                <h3>{check.check}</h3>
                <span
                  className={`badge ${check.status === "ok" ? "success" : check.status === "error" ? "error" : "muted"}`}
                >
                  {check.status} · {check.durationMs}ms
                </span>
              </header>
              <code>{check.target}</code>
              <pre>{check.detail}</pre>
            </section>
          ))}
        </div>
      )}
      {plan && (
        <Modal
          open
          title={`${plan.action} ${plan.package}`}
          description={`${node?.name} · ${node?.host} · ${plan.distribution}`}
          onClose={() => !busy && setPlan(null)}
        >
          <p className="management-hint">
            Current: {plan.currentVersion || "Not installed"}
            <br />
            Source: {plan.source}
            <br />
            {plan.warning}
          </p>
          {error && <p className="error-box">{error}</p>}
          <footer>
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => setPlan(null)}
            >
              {vi ? "Hủy" : "Cancel"}
            </Button>
            <Button
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                setError("");
                try {
                  const task = await invoke<{ id: string }>("apply_package", {
                    id: node!.id,
                    package: plan.package,
                    action: plan.action,
                    confirm: true,
                  });
                  setPlan(null);
                  setNotice(
                    `Task ${task.id} · ${vi ? "Mở Task Manager để xem kết quả." : "Open Task Manager for the result."}`,
                  );
                } catch (e) {
                  setError(errorText(e));
                } finally {
                  setBusy(false);
                }
              }}
            >
              {vi ? "Xác nhận cài/cập nhật" : "Confirm install/update"}
            </Button>
          </footer>
        </Modal>
      )}
    </>
  );
}
