import { lazy, Suspense, useEffect, useState, type FormEvent } from "react";
import {
  Plus,
  RefreshCw,
  Pencil,
  Trash2,
  FileCode2,
  Play,
  Square,
  RotateCw,
  ShieldCheck,
  LoaderCircle,
  Save,
  History,
  ArrowRight,
  TriangleAlert,
  KeyRound,
} from "lucide-react";
import { Button, Modal } from "./ui";
const CaddyEditor = lazy(() =>
  import("./CaddyEditor").then((m) => ({ default: m.CaddyEditor })),
);
import { invoke } from "../services/api";
import { errorText, type NodeRecord } from "../types";

export type ManagedPage =
  | "domains"
  | "service"
  | "config"
  | "certbot"
  | "tasks"
  | "backups"
  | "health"
  | "packages";
interface Site {
  file: string;
  start: number;
  end: number;
  addresses: string[];
  upstreams: string[];
  simple: boolean;
  body: string;
  ssl: string;
  compression: boolean;
  accessLog: boolean;
  certificate: string | null;
  privateKey: string | null;
}
interface Document {
  path: string;
  content: string;
  checksum: string;
}
interface Graph {
  main: string;
  root: string;
  checksum: string;
  documents: Document[];
  sites: Site[];
}
interface Preview {
  token: string;
  summary: string;
  diff: string;
  validation: string;
}
type Change = {
  operation: "add" | "edit" | "delete" | "editor";
  file: string;
  start: number | null;
  end: number | null;
  content: string | null;
  domain:
    | (Omit<
        DomainForm,
        "domains" | "upstreams" | "certificate" | "privateKey"
      > & {
        domains: string[];
        upstreams: string[];
        certificate: string | null;
        privateKey: string | null;
      })
    | null;
};
type Review = Preview & {
  change?: Change;
  before?: Site;
  backup?: string;
};
interface Certificate {
  name: string;
  domains: string[];
  expiration: string;
  certificatePath: string;
  privateKeyPath: string;
  authenticator: string;
}
interface TaskInfo {
  id: string;
  kind: string;
  summary: string;
  createdAt: string;
  service: string;
  caddyfile: string;
}
interface TaskView {
  info: TaskInfo;
  status: string;
  log: string | null;
}
interface Backup {
  id: string;
  createdAt: string;
  summary: string;
  main: string;
  checksum: string;
}
interface DomainForm {
  domains: string;
  upstreams: string;
  ssl: string;
  certificate: string;
  privateKey: string;
  compression: boolean;
  accessLog: boolean;
}
const freshDomain: DomainForm = {
  domains: "",
  upstreams: "127.0.0.1:3000",
  ssl: "auto",
  certificate: "",
  privateKey: "",
  compression: false,
  accessLog: false,
};
const running = (status: string) =>
  [
    "pending",
    "running",
    "validating",
    "applying",
    "reloading",
    "renewing",
    "backing_up",
    "restarting",
    "stopping_caddy",
    "starting_caddy",
    "renewing_ssl",
    "deleting_certificate",
    "installing_package",
  ].includes(status);

export function Management({
  page,
  node,
  lang,
  onError,
  onDirty,
  onNavigate,
  initialFile,
}: {
  page: ManagedPage;
  node: NodeRecord | undefined;
  lang: string;
  onError: (error: unknown) => void;
  onDirty: (dirty: boolean) => void;
  onNavigate: (page: ManagedPage, file?: string) => void;
  initialFile?: string;
}) {
  const vi = lang !== "en";
  const words = (a: string, b: string) => (vi ? a : b);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [graph, setGraph] = useState<Graph | null>(null);
  const [file, setFile] = useState("");
  const [content, setContent] = useState("");
  const [preview, setPreview] = useState<Review | null>(null);
  const [mode, setMode] = useState("reload");
  const [domain, setDomain] = useState<{
    site: Site | null;
    form: DomainForm;
  } | null>(null);
  const [certificates, setCertificates] = useState<Certificate[]>([]);
  const [loadedCertificates, setLoadedCertificates] = useState(false);
  const [renew, setRenew] = useState<{
    certificate: string | null;
    mode: string;
    force: boolean;
    dryRun: boolean;
  } | null>(null);
  const [issue, setIssue] = useState<{
    name: string;
    domains: string;
    email: string;
    challenge: string;
    webroot: string;
    cloudflareToken: string;
    propagationSeconds: number;
  } | null>(null);
  const [tasks, setTasks] = useState<TaskView[]>([]);
  const [taskDetail, setTaskDetail] = useState<TaskView | null>(null);
  const [activeTask, setActiveTask] = useState<string | null>(null);
  const [backups, setBackups] = useState<Backup[]>([]);
  const [confirm, setConfirm] = useState<{
    title: string;
    body: string;
    action: () => Promise<void>;
  } | null>(null);
  const original = graph?.documents.find((d) => d.path === file)?.content;
  const dirty =
    page === "config" && original !== undefined && content !== original;
  useEffect(() => {
    onDirty(dirty);
    return () => onDirty(false);
  }, [dirty, onDirty]);
  async function perform(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await action();
    } catch (e) {
      setError(errorText(e));
      onError(e);
    } finally {
      setBusy(false);
    }
  }
  async function loadGraph() {
    if (!node) return;
    const result = await invoke<Graph>("load_configuration", { id: node.id });
    setGraph(result);
    const selected =
      result.documents.find((d) => d.path === (initialFile || file)) ??
      result.documents.find((d) => d.path === result.main)!;
    setFile(selected.path);
    setContent(selected.content);
  }
  async function loadCertificates() {
    if (!node) return;
    setCertificates(
      await invoke<Certificate[]>("list_certificates", { id: node.id }),
    );
    setLoadedCertificates(true);
  }
  async function refreshTasks() {
    if (!node) return;
    const result = await invoke<TaskView[]>("list_remote_tasks", {
      id: node.id,
      task: null,
    });
    setTasks(result);
    if (
      activeTask &&
      !result.some((t) => t.info.id === activeTask && running(t.status))
    ) {
      setActiveTask(null);
      if (page === "certbot") await loadCertificates();
    }
  }
  async function loadBackups() {
    if (!node) return;
    setBackups(await invoke<Backup[]>("list_backups", { id: node.id }));
  }
  useEffect(() => {
    if (!node) return;
    perform(async () => {
      if (["domains", "config"].includes(page)) await loadGraph();
      if (page === "certbot") await loadCertificates();
      if (page === "tasks") await refreshTasks();
      if (page === "backups") await loadBackups();
    });
  }, [node?.id, page]);
  useEffect(() => {
    if (!node || !activeTask) return;
    const timer = setInterval(() => {
      if (document.visibilityState === "visible" && !busy)
        perform(refreshTasks);
    }, 15000);
    return () => clearInterval(timer);
  }, [node?.id, activeTask, busy]);
  async function started(info: TaskInfo) {
    setActiveTask(info.id);
    setNotice(
      words(
        `Đã gửi tác vụ ${info.id}. Tác vụ chạy độc lập trên VPS; mở Task Manager để xem kết quả.`,
        `Task ${info.id} runs independently on the VPS. Open Task Manager for the result.`,
      ),
    );
    await refreshTasks();
  }
  async function prepare(request: Change) {
    if (!node || !graph) return;
    const before = graph.sites.find(
      (site) =>
        site.file === request.file &&
        site.start === request.start &&
        site.end === request.end,
    );
    const result = await invoke<Preview>("prepare_change", {
      id: node.id,
      request: { expected: graph.checksum, ...request },
    });
    setMode("reload");
    setPreview({ ...result, change: request, before });
  }
  function service(action: string) {
    if (!node) return;
    setConfirm({
      title: `Caddy · ${action}`,
      body: words(
        `Node: ${node.name} (${node.host}). Xác nhận ${action} dịch vụ ${node.service}? Reload/Restart/Start sẽ validate cấu hình trước khi chạy.`,
        `Node: ${node.name} (${node.host}). ${action} service ${node.service}? Reload/Restart/Start validate configuration first.`,
      ),
      action: async () => {
        await started(
          await invoke<TaskInfo>("service_action", {
            id: node.id,
            action,
            confirm: true,
          }),
        );
      },
    });
  }
  async function domainSubmit(e: FormEvent) {
    e.preventDefault();
    if (!domain || !graph) return;
    const f = domain.form;
    await perform(async () => {
      await prepare({
        file: domain.site?.file ?? file,
        operation: domain.site ? "edit" : "add",
        start: domain.site?.start ?? null,
        end: domain.site?.end ?? null,
        content: null,
        domain: {
          domains: f.domains.split(/[\s,]+/).filter(Boolean),
          upstreams: f.upstreams.split(/[\s,]+/).filter(Boolean),
          ssl: f.ssl,
          certificate: f.certificate || null,
          privateKey: f.privateKey || null,
          compression: f.compression,
          accessLog: f.accessLog,
        },
      });
    });
  }
  function updateDomain(key: keyof DomainForm, value: string | boolean) {
    setDomain((old) =>
      old ? { ...old, form: { ...old.form, [key]: value } } : old,
    );
  }
  const title = {
    domains: words("Quản lý Domain", "Domains"),
    service: words("Điều khiển Caddy", "Caddy Service"),
    config: "Caddyfile Advanced Editor",
    certbot: "SSL / Certbot",
    tasks: "Task Manager",
    backups: "Backup & Restore",
    health: "DNS / HTTPS Health",
    packages: "Package Manager",
  }[page];
  const operation = preview?.change?.operation ?? "restore";
  const deleting = operation === "delete";
  const reviewTitle = {
    add: words("Thêm tên miền", "Add domains"),
    edit: words("Sửa cấu hình tên miền", "Edit domain settings"),
    delete: words("Xóa cấu hình tên miền?", "Delete domain configuration?"),
    editor: words("Lưu thay đổi Caddyfile", "Save Caddyfile changes"),
    restore: words("Khôi phục cấu hình", "Restore configuration"),
  }[operation];
  const selectedNode = node
    ? `${node.name} · ${node.host}:${node.port}`
    : words("Chọn Node để tiếp tục", "Select a Node to continue");
  return (
    <>
      <div className="page-heading">
        <div>
          <span className="eyebrow">MANAGEMENT / {selectedNode}</span>
          <h1>{title}</h1>
          <p>
            {page === "config"
              ? words(
                  "Chỉnh sửa trực tiếp, xem diff và validate trước khi áp dụng.",
                  "Edit, inspect the diff and validate before applying.",
                )
              : page === "tasks"
                ? words(
                    "Tác vụ systemd trên VPS tiếp tục chạy khi mất SSH hoặc đóng ứng dụng.",
                    "Server-side systemd tasks survive SSH loss or application closure.",
                  )
                : words(
                    "Mọi thao tác được thực hiện trên Node đang hiển thị.",
                    "All operations target the Node shown above.",
                  )}
          </p>
        </div>
        <Button
          variant="outline"
          disabled={busy || !node || !node.enabled}
          onClick={() => {
            if (dirty)
              setConfirm({
                title: words("Bỏ thay đổi chưa lưu?", "Discard unsaved edits?"),
                body: selectedNode,
                action: loadGraph,
              });
            else
              perform(async () => {
                if (["domains", "config"].includes(page)) await loadGraph();
                if (page === "certbot") await loadCertificates();
                if (page === "tasks") await refreshTasks();
                if (page === "backups") await loadBackups();
                if (page === "service")
                  await started(
                    await invoke<TaskInfo>("service_action", {
                      id: node!.id,
                      action: "validate",
                      confirm: true,
                    }),
                  );
              });
          }}
        >
          <RefreshCw size={15} className={busy ? "spin" : ""} />
          {page === "service"
            ? words("Validate cấu hình", "Validate config")
            : words("Tải lại", "Refresh")}
        </Button>
      </div>
      {error && (
        <div className="error-banner" role="alert">
          <TriangleAlert size={17} />
          <span>{error}</span>
        </div>
      )}
      {notice && (
        <div className="operation-notice">
          <ShieldCheck size={18} />
          <span>{notice}</span>
          <Button variant="ghost" onClick={() => onNavigate("tasks")}>
            Task Manager <ArrowRight size={14} />
          </Button>
        </div>
      )}
      {!node ? (
        <div className="panel quiet-empty">{selectedNode}</div>
      ) : (
        <>
          {page === "domains" && (
            <>
              <div className="toolbar">
                <select
                  value={file}
                  disabled={!graph || busy}
                  onChange={(e) => setFile(e.target.value)}
                  aria-label="Configuration file"
                >
                  {graph?.documents.map((d) => (
                    <option key={d.path} value={d.path}>
                      {d.path}
                    </option>
                  ))}
                </select>
                <Button
                  disabled={!graph || busy}
                  onClick={() =>
                    setDomain({ site: null, form: { ...freshDomain } })
                  }
                >
                  <Plus size={15} />
                  {words("Thêm Domain", "Add Domain")}
                </Button>
              </div>
              <section className="panel">
                <div className="panel-heading">
                  <h2>
                    {words("Site Blocks thực tế", "Live site blocks")}
                    <span className="count">{graph?.sites.length ?? 0}</span>
                  </h2>
                  <span className="badge info">{node.name}</span>
                </div>
                {graph?.sites.length ? (
                  <div className="domain-list">
                    {graph.sites.map((s) => (
                      <article key={`${s.file}:${s.start}`}>
                        <div>
                          <h3>{s.addresses.join(", ")}</h3>
                          <code>
                            {s.upstreams.join(", ") ||
                              words(
                                "Cấu hình nâng cao",
                                "Advanced configuration",
                              )}
                          </code>
                          <small>{s.file}</small>
                        </div>
                        <span className="badge muted">{s.ssl}</span>
                        <div className="row-actions">
                          <Button
                            variant="ghost"
                            disabled={busy}
                            onClick={() =>
                              onNavigate(
                                "health",
                                s.addresses[0].replace(/^https?:\/\//, ""),
                              )
                            }
                          >
                            Health
                          </Button>
                          <Button
                            variant="outline"
                            disabled={busy}
                            onClick={() => {
                              if (!s.simple) {
                                onNavigate("config", s.file);
                                return;
                              }
                              setDomain({
                                site: s,
                                form: {
                                  domains: s.addresses
                                    .map((a) => a.replace(/^https?:\/\//, ""))
                                    .join(", "),
                                  upstreams: s.upstreams.join("\n"),
                                  ssl: s.ssl,
                                  certificate: s.certificate ?? "",
                                  privateKey: s.privateKey ?? "",
                                  compression: s.compression,
                                  accessLog: s.accessLog,
                                },
                              });
                            }}
                          >
                            {s.simple ? (
                              <Pencil size={14} />
                            ) : (
                              <FileCode2 size={14} />
                            )}{" "}
                            {s.simple ? words("Sửa", "Edit") : "Advanced"}
                          </Button>
                          <Button
                            variant="ghost"
                            className="danger-text"
                            aria-label={words("Xóa Domain", "Delete Domain")}
                            disabled={busy}
                            onClick={() =>
                              perform(() =>
                                prepare({
                                  file: s.file,
                                  operation: "delete",
                                  start: s.start,
                                  end: s.end,
                                  content: null,
                                  domain: null,
                                }),
                              )
                            }
                          >
                            <Trash2 size={15} />
                          </Button>
                        </div>
                      </article>
                    ))}
                  </div>
                ) : (
                  <p className="quiet-empty">
                    {busy
                      ? words("Đang đọc Caddyfile…", "Reading configuration…")
                      : words(
                          "Chưa có Site Block hoặc chưa tải cấu hình.",
                          "No site blocks found, or configuration is not loaded.",
                        )}
                  </p>
                )}
              </section>
            </>
          )}
          {page === "config" && (
            <>
              <div className="toolbar">
                <select
                  value={file}
                  disabled={!graph || busy}
                  onChange={(e) => {
                    const target = e.target.value;
                    const select = async () => {
                      const doc = graph?.documents.find(
                        (d) => d.path === target,
                      );
                      if (doc) {
                        setFile(doc.path);
                        setContent(doc.content);
                      }
                    };
                    if (dirty)
                      setConfirm({
                        title: words(
                          "Bỏ thay đổi chưa lưu?",
                          "Discard unsaved edits?",
                        ),
                        body: file,
                        action: select,
                      });
                    else select();
                  }}
                  aria-label="Configuration file"
                >
                  {graph?.documents.map((d) => (
                    <option key={d.path} value={d.path}>
                      {d.path}
                    </option>
                  ))}
                </select>
                <Button
                  variant="outline"
                  disabled={busy || !graph}
                  onClick={() =>
                    perform(async () =>
                      setContent(
                        await invoke<string>("format_configuration", {
                          id: node.id,
                          content,
                        }),
                      ),
                    )
                  }
                >
                  Format
                </Button>
                <Button
                  disabled={busy || !graph || !dirty}
                  onClick={() =>
                    perform(() =>
                      prepare({
                        file,
                        content,
                        operation: "editor",
                        domain: null,
                        start: null,
                        end: null,
                      }),
                    )
                  }
                >
                  <ShieldCheck size={15} />
                  {words("Xem trước thay đổi", "Review changes")}
                </Button>
              </div>
              <section className="panel editor-panel">
                <header>
                  <FileCode2 size={16} />
                  <span className="mono">{file || node.caddyfile}</span>
                  {dirty && (
                    <span className="badge info">
                      {words("Chưa lưu", "Unsaved")}
                    </span>
                  )}
                </header>
                <Suspense
                  fallback={<p className="quiet-empty">Loading editor…</p>}
                >
                  <CaddyEditor
                    value={content}
                    onChange={setContent}
                    disabled={busy || !graph}
                  />
                </Suspense>
              </section>
              <p className="management-hint">
                {words(
                  "Bản lưu cũ sẽ được backup và mã hóa trên VPS. Không tự Reload khi đang nhập. Dùng Ctrl+F của hệ thống để tìm văn bản.",
                  "Previous files are backed up and encrypted on the VPS. Typing never reloads Caddy.",
                )}
              </p>
            </>
          )}
          {page === "service" && (
            <>
              <section className="panel service-controls">
                <div className="panel-heading">
                  <h2>
                    <Play size={17} />
                    {node.service}
                  </h2>
                  <span className="mono">{node.caddyfile}</span>
                </div>
                <div className="service-buttons">
                  {[
                    { action: "start", icon: Play },
                    { action: "stop", icon: Square },
                    { action: "reload", icon: RefreshCw },
                    { action: "restart", icon: RotateCw },
                    { action: "enable", icon: ShieldCheck },
                    { action: "disable", icon: Square },
                  ].map(({ action, icon: Icon }) => (
                    <Button
                      key={action}
                      variant={
                        action === "stop" || action === "restart"
                          ? "outline"
                          : "default"
                      }
                      disabled={busy || !node.enabled}
                      onClick={() => service(action)}
                    >
                      <Icon size={15} />
                      {action[0].toUpperCase() + action.slice(1)}
                    </Button>
                  ))}
                </div>
                <p className="management-hint">
                  {words(
                    "Reload/Restart chỉ thực hiện sau validate thành công. Nếu Reload thất bại, không tự Restart.",
                    "Reload/Restart run only after successful validation. Failed reloads never trigger automatic restarts.",
                  )}
                </p>
              </section>
            </>
          )}
          {page === "certbot" && (
            <>
              <div className="toolbar">
                <Button
                  disabled={busy || !loadedCertificates || !certificates.length}
                  onClick={() =>
                    setRenew({
                      certificate: null,
                      mode: "smart",
                      force: false,
                      dryRun: false,
                    })
                  }
                >
                  <RefreshCw size={15} />
                  {words("Gia hạn tất cả", "Renew all")}
                </Button>
                <Button
                  variant="outline"
                  disabled={busy}
                  onClick={() =>
                    setIssue({
                      name: "",
                      domains: "",
                      email: "",
                      challenge: "standalone",
                      webroot: "",
                      cloudflareToken: "",
                      propagationSeconds: 30,
                    })
                  }
                >
                  <Plus size={15} />
                  {words("Cấp chứng chỉ", "Issue certificate")}
                </Button>
              </div>
              <p className="management-hint">
                {words(
                  "Danh sách dưới đây là chứng chỉ do Certbot quản lý. Caddy Automatic HTTPS tự gia hạn; chọn chế độ SSL khi thêm/sửa Domain.",
                  "These certificates are managed by Certbot. Caddy Automatic HTTPS renews automatically; choose SSL mode in the Domain form.",
                )}
              </p>
              <div className="certificate-list">
                {certificates.map((c) => (
                  <section className="panel certificate-card" key={c.name}>
                    <div>
                      <ShieldCheck size={26} />
                      <h2>{c.name}</h2>
                      <span className="badge info">
                        {c.authenticator || "Certbot"}
                      </span>
                    </div>
                    <p>{c.domains.join(", ")}</p>
                    <p>{c.expiration}</p>
                    <code>{c.certificatePath}</code>
                    <div className="row-actions">
                      <Button
                        variant="outline"
                        disabled={busy}
                        onClick={() =>
                          setRenew({
                            certificate: c.name,
                            mode: "smart",
                            force: false,
                            dryRun: false,
                          })
                        }
                      >
                        <RefreshCw size={14} />
                        {words("Gia hạn", "Renew")}
                      </Button>
                      <Button
                        variant="ghost"
                        disabled={busy}
                        onClick={() =>
                          setRenew({
                            certificate: c.name,
                            mode: "smart",
                            force: false,
                            dryRun: true,
                          })
                        }
                      >
                        Dry Run
                      </Button>
                      <Button
                        variant="ghost"
                        disabled={busy}
                        onClick={() =>
                          setConfirm({
                            title: words(
                              "Xóa chứng chỉ SSL",
                              "Delete SSL certificate",
                            ),
                            body: words(
                              `Node: ${node.name} (${node.host}). Xóa chứng chỉ ${c.name}? Caddy sẽ tạm dừng rồi chạy lại nếu trước đó đang chạy. Chứng chỉ đang được Caddy sử dụng sẽ không được xóa; hãy sửa TLS trong Domain/Caddyfile trước. Tác vụ tạo backup mã hóa và khôi phục khi lỗi. Xóa không đồng nghĩa thu hồi chứng chỉ.`,
                              `Node: ${node.name} (${node.host}). Delete ${c.name}? Caddy will stop temporarily and start again if previously running. Remove any Caddy TLS references first. An encrypted backup is created for recovery on failure. Deletion does not revoke the certificate.`,
                            ),
                            action: async () => {
                              await started(
                                await invoke<TaskInfo>("delete_certificate", {
                                  id: node.id,
                                  certificate: c.name,
                                  confirm: true,
                                }),
                              );
                            },
                          })
                        }
                      >
                        <Trash2 size={14} />
                        {words("Xóa chứng chỉ", "Delete certificate")}
                      </Button>
                    </div>
                  </section>
                ))}
              </div>
              {!certificates.length && (
                <section className="panel quiet-empty">
                  {busy
                    ? words("Đang đọc Certbot…", "Reading Certbot…")
                    : words(
                        "Không có chứng chỉ Certbot.",
                        "No Certbot certificates found.",
                      )}
                </section>
              )}
            </>
          )}
          {page === "tasks" && (
            <section className="panel">
              <div className="panel-heading">
                <h2>{words("Tác vụ trên VPS", "Tasks on VPS")}</h2>
                <span className="badge muted">{node.name}</span>
              </div>
              {tasks.length ? (
                <div className="task-list">
                  {tasks.map((t) => (
                    <article key={t.info.id}>
                      <span
                        className={`badge ${t.status === "succeeded" || t.status === "dry_run_succeeded" ? "success" : t.status === "critical" || t.status === "failed" ? "error" : running(t.status) ? "info" : "muted"}`}
                      >
                        {running(t.status) && (
                          <LoaderCircle size={12} className="spin" />
                        )}
                        {t.status}
                      </span>
                      <div>
                        <strong>{t.info.summary}</strong>
                        <small>
                          {new Date(t.info.createdAt).toLocaleString(lang)} ·{" "}
                          {t.info.id}
                        </small>
                      </div>
                      <Button
                        variant="outline"
                        disabled={busy}
                        onClick={() =>
                          perform(async () => {
                            const detail = await invoke<TaskView[]>(
                              "list_remote_tasks",
                              { id: node.id, task: t.info.id },
                            );
                            setTaskDetail(detail[0] ?? null);
                          })
                        }
                      >
                        {words("Chi tiết", "Details")}
                      </Button>
                      {["critical", "failed", "rolled_back"].includes(
                        t.status,
                      ) && (
                        <Button
                          variant="ghost"
                          disabled={busy}
                          onClick={() =>
                            setConfirm({
                              title: "Recovery",
                              body: words(
                                `Chạy lại bước phục hồi của tác vụ ${t.info.id}? Không thực hiện lại Renew.`,
                                `Recover task ${t.info.id}? The renewal command will not run again.`,
                              ),
                              action: async () => {
                                await invoke("recover_task", {
                                  id: node.id,
                                  task: t.info.id,
                                  confirm: true,
                                });
                                await refreshTasks();
                              },
                            })
                          }
                        >
                          Recovery
                        </Button>
                      )}
                    </article>
                  ))}
                </div>
              ) : (
                <p className="quiet-empty">
                  {words(
                    "Chưa có tác vụ được tìm thấy. Bấm Tải lại sau khi kết nối lại VPS.",
                    "No tasks found. Refresh after reconnecting to the VPS.",
                  )}
                </p>
              )}
            </section>
          )}
          {page === "backups" && (
            <section className="panel">
              <div className="panel-heading">
                <h2>
                  {words(
                    "Backup trước khi áp dụng",
                    "Backups created before applying changes",
                  )}
                </h2>
                <span className="badge info">AES-256</span>
              </div>
              {backups.length ? (
                <div className="task-list">
                  {backups.map((b) => (
                    <article key={b.id}>
                      <History size={18} />
                      <div>
                        <strong>{b.summary}</strong>
                        <small>
                          {new Date(b.createdAt).toLocaleString(lang)} ·{" "}
                          {b.main}
                        </small>
                      </div>
                      <Button
                        variant="outline"
                        disabled={busy}
                        onClick={() =>
                          perform(async () => {
                            const result = await invoke<Preview>(
                              "prepare_restore",
                              {
                                id: node.id,
                                backup: b.id,
                              },
                            );
                            setMode("reload");
                            setPreview({ ...result, backup: b.id });
                          })
                        }
                      >
                        {words("Xem trước bản khôi phục", "Preview restore")}
                      </Button>
                    </article>
                  ))}
                </div>
              ) : (
                <p className="quiet-empty">
                  {words(
                    "Backup được tạo tự động trước mỗi lần ghi cấu hình.",
                    "Backups are created automatically before configuration writes.",
                  )}
                </p>
              )}
            </section>
          )}
        </>
      )}
      {domain && !preview && (
        <Modal
          open
          title={
            domain.site
              ? words("Sửa Domain", "Edit Domain")
              : words("Thêm Domain", "Add Domain")
          }
          description={selectedNode}
          onClose={() => !busy && setDomain(null)}
        >
          <form onSubmit={domainSubmit}>
            <label>
              Domain / Subdomain
              <input
                autoFocus
                required
                value={domain.form.domains}
                onChange={(e) => updateDomain("domains", e.target.value)}
                placeholder="portal.example.com, api.example.com"
              />
            </label>
            <label>
              Upstreams
              <textarea
                rows={3}
                required
                value={domain.form.upstreams}
                onChange={(e) => updateDomain("upstreams", e.target.value)}
                placeholder="127.0.0.1:3000"
              />
            </label>
            <label>
              SSL Mode
              <select
                value={domain.form.ssl}
                onChange={(e) => updateDomain("ssl", e.target.value)}
              >
                <option value="auto">Caddy Automatic HTTPS</option>
                <option value="http">HTTP Only</option>
                <option value="certbot">Certbot Certificate</option>
                <option value="custom">Custom Certificate</option>
              </select>
            </label>
            {["custom", "certbot"].includes(domain.form.ssl) && (
              <>
                <label>
                  Certificate / Fullchain Path
                  <input
                    required
                    value={domain.form.certificate}
                    onChange={(e) =>
                      updateDomain("certificate", e.target.value)
                    }
                    placeholder="/etc/letsencrypt/live/example.com/fullchain.pem"
                  />
                </label>
                <label>
                  Private Key Path
                  <input
                    required
                    value={domain.form.privateKey}
                    onChange={(e) => updateDomain("privateKey", e.target.value)}
                    placeholder="/etc/letsencrypt/live/example.com/privkey.pem"
                  />
                </label>
              </>
            )}
            <label className="check-label">
              <input
                type="checkbox"
                checked={domain.form.compression}
                onChange={(e) => updateDomain("compression", e.target.checked)}
              />
              Compression (zstd / gzip)
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={domain.form.accessLog}
                onChange={(e) => updateDomain("accessLog", e.target.checked)}
              />
              Access Logs
            </label>
            {error && <p className="error-box">{error}</p>}
            <footer>
              <Button
                type="button"
                variant="outline"
                disabled={busy}
                onClick={() => setDomain(null)}
              >
                {words("Hủy", "Cancel")}
              </Button>
              <Button disabled={busy}>
                {busy && <LoaderCircle size={15} className="spin" />}
                {words("Xem trước thay đổi", "Review changes")}
              </Button>
            </footer>
          </form>
        </Modal>
      )}
      {preview && (
        <Modal
          open
          title={reviewTitle}
          description={selectedNode}
          onClose={() => !busy && setPreview(null)}
        >
          <ChangeSummary review={preview} vi={vi} />
          <label>
            {words("Sau khi lưu", "After saving")}
            <select
              disabled={busy}
              value={mode}
              onChange={(e) => setMode(e.target.value)}
            >
              <option value="reload">
                {words("Nạp lại cấu hình Caddy", "Reload Caddy")}
              </option>
              <option value="save">
                {words("Chỉ lưu vào file", "Save file only")}
              </option>
              <option value="restart">
                {words("Khởi động lại Caddy", "Restart Caddy")}
              </option>
            </select>
          </label>
          <p className="management-hint">
            {mode === "save"
              ? words(
                  "Caddy tiếp tục dùng cấu hình hiện tại cho đến lần nạp lại.",
                  "Caddy keeps the current settings until its next reload.",
                )
              : mode === "restart"
                ? words(
                    "Caddy sẽ khởi động lại. Các trang trên máy chủ có thể gián đoạn trong chốc lát.",
                    "Restarting Caddy may briefly interrupt sites on this server.",
                  )
                : words(
                    "Caddy sẽ nạp cấu hình mới mà không cần khởi động lại.",
                    "Caddy will reload the new settings without restarting.",
                  )}
          </p>
          <p className="review-safety">
            {words(
              "Ứng dụng sẽ sao lưu trước khi ghi và dừng nếu file đã thay đổi.",
              "A backup is made before writing. If the file has changed, the operation stops.",
            )}
          </p>
          {error && <p className="error-box">{error}</p>}
          <footer>
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => setPreview(null)}
            >
              {domain
                ? words("Quay lại sửa", "Back to edit")
                : words("Hủy", "Cancel")}
            </Button>
            <Button
              variant={deleting ? "destructive" : "default"}
              disabled={busy || !preview.diff}
              onClick={() =>
                perform(async () => {
                  const result = await invoke<TaskInfo>("apply_change", {
                    token: preview.token,
                    mode,
                    confirm: true,
                  });
                  setPreview(null);
                  setDomain(null);
                  setGraph((old) =>
                    old
                      ? {
                          ...old,
                          documents: old.documents.map((d) =>
                            d.path === file ? { ...d, content } : d,
                          ),
                        }
                      : old,
                  );
                  onDirty(false);
                  await started(result);
                })
              }
            >
              {deleting ? <Trash2 size={15} /> : <Save size={15} />}
              {deleting
                ? words("Xóa cấu hình", "Delete configuration")
                : operation === "add"
                  ? words("Thêm tên miền", "Add domains")
                  : operation === "restore"
                    ? words("Khôi phục", "Restore")
                    : words("Lưu thay đổi", "Save changes")}
            </Button>
          </footer>
        </Modal>
      )}
      {renew && (
        <Modal
          open
          title={
            renew.dryRun ? "Certbot Dry Run" : words("Gia hạn SSL", "Renew SSL")
          }
          description={`${selectedNode} · ${renew.certificate ?? words("Tất cả chứng chỉ", "All certificates")}`}
          onClose={() => !busy && setRenew(null)}
        >
          <label>
            Renew Mode
            <select
              value={renew.mode}
              onChange={(e) => setRenew({ ...renew, mode: e.target.value })}
            >
              <option value="smart">Smart Renew</option>
              <option value="stop">Stop Caddy + Renew + Restore Caddy</option>
              <option value="nostop">Renew Without Stopping Caddy</option>
            </select>
          </label>
          <label className="check-label">
            <input
              type="checkbox"
              checked={renew.dryRun}
              onChange={(e) =>
                setRenew({ ...renew, dryRun: e.target.checked, force: false })
              }
            />
            Dry Run
          </label>
          <label className="check-label">
            <input
              type="checkbox"
              checked={renew.force}
              disabled={renew.dryRun}
              onChange={(e) => setRenew({ ...renew, force: e.target.checked })}
            />
            Force Renew ·{" "}
            {words("có thể gặp ACME rate limit", "ACME rate limits may apply")}
          </label>
          <p className="management-hint">
            {words(
              "Standalone có thể tạm dừng Caddy khi Certbot thực sự thử gia hạn. DNS-01/Webroot không dừng trong Smart Renew. Caddy vốn đã dừng sẽ được giữ nguyên. Recovery chạy trên VPS nếu app đóng hoặc mất SSH.",
              "Standalone may stop Caddy when Certbot actually attempts renewal. Smart Renew leaves DNS-01/Webroot running. Originally stopped Caddy remains stopped. Recovery runs on the VPS even if SSH is lost.",
            )}
          </p>
          {error && <p className="error-box">{error}</p>}
          <footer>
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => setRenew(null)}
            >
              {words("Hủy", "Cancel")}
            </Button>
            <Button
              disabled={busy}
              onClick={() =>
                perform(async () => {
                  const result = await invoke<TaskInfo>("renew_certificates", {
                    id: node!.id,
                    request: renew,
                    confirm: true,
                  });
                  setRenew(null);
                  await started(result);
                })
              }
            >
              <RefreshCw size={15} />
              {words("Xác nhận chạy", "Confirm & Run")}
            </Button>
          </footer>
        </Modal>
      )}
      {issue && (
        <Modal
          open
          title={words("Cấp SSL Certificate", "Issue SSL Certificate")}
          description={selectedNode}
          onClose={() => !busy && setIssue(null)}
        >
          <form
            onSubmit={(e) => {
              e.preventDefault();
              perform(async () => {
                const result = await invoke<TaskInfo>("issue_certificate", {
                  id: node!.id,
                  request: {
                    ...issue,
                    domains: issue.domains.split(/[\s,]+/).filter(Boolean),
                    webroot: issue.webroot || null,
                  },
                  confirm: true,
                });
                setIssue(null);
                await started(result);
              });
            }}
          >
            <label>
              Certificate Name
              <input
                required
                value={issue.name}
                onChange={(e) => setIssue({ ...issue, name: e.target.value })}
              />
            </label>
            <label>
              Domains
              <input
                required
                value={issue.domains}
                onChange={(e) =>
                  setIssue({ ...issue, domains: e.target.value })
                }
              />
            </label>
            <label>
              ACME Email
              <input
                type="email"
                required
                value={issue.email}
                onChange={(e) => setIssue({ ...issue, email: e.target.value })}
              />
            </label>
            <label>
              Challenge
              <select
                value={issue.challenge}
                onChange={(e) =>
                  setIssue({ ...issue, challenge: e.target.value })
                }
              >
                <option value="standalone">HTTP-01 Standalone</option>
                <option value="webroot">HTTP-01 Webroot</option>
                <option value="dns-cloudflare">
                  DNS-01 Cloudflare (wildcard)
                </option>
              </select>
            </label>
            {issue.challenge === "dns-cloudflare" && (
              <>
                <label>
                  Cloudflare API Token
                  <input
                    type="password"
                    required
                    autoComplete="new-password"
                    value={issue.cloudflareToken}
                    onChange={(e) =>
                      setIssue({ ...issue, cloudflareToken: e.target.value })
                    }
                  />
                </label>
                <label>
                  DNS Propagation (seconds)
                  <input
                    type="number"
                    min={10}
                    max={600}
                    value={issue.propagationSeconds}
                    onChange={(e) =>
                      setIssue({
                        ...issue,
                        propagationSeconds: Number(e.target.value),
                      })
                    }
                  />
                </label>
                <p className="management-hint">
                  Token cần Zone:DNS:Edit cho đúng zone. Token được lưu
                  root-only trên VPS để tự gia hạn; không ghi log hoặc lưu vào
                  Cloud Workspace. DNS-01 không cần mở port 80 và không dừng
                  Caddy.
                </p>
              </>
            )}
            {issue.challenge === "webroot" && (
              <label>
                Webroot Path
                <input
                  required
                  value={issue.webroot}
                  onChange={(e) =>
                    setIssue({ ...issue, webroot: e.target.value })
                  }
                />
              </label>
            )}
            <p className="management-hint">
              {words(
                "Xác nhận gửi các domain và email đến Let’s Encrypt, đồng ý ACME Terms of Service. Standalone có thể tạm dừng Caddy. HTTP-01 cần DNS/port 80 đúng; DNS-01 cần quyền API trên zone.",
                "Confirm sending the domains/email to Let’s Encrypt and accepting the ACME Terms of Service. Standalone may stop Caddy. HTTP-01 needs DNS/port 80; DNS-01 needs API access to the zone.",
              )}
            </p>
            {error && <p className="error-box">{error}</p>}
            <footer>
              <Button
                type="button"
                variant="outline"
                disabled={busy}
                onClick={() => setIssue(null)}
              >
                {words("Hủy", "Cancel")}
              </Button>
              <Button disabled={busy}>
                <KeyRound size={15} />
                {words("Đồng ý & Cấp chứng chỉ", "Agree & Issue")}
              </Button>
            </footer>
          </form>
        </Modal>
      )}
      {confirm && (
        <Modal
          open
          title={confirm.title}
          description={confirm.body}
          onClose={() => !busy && setConfirm(null)}
        >
          <footer>
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => setConfirm(null)}
            >
              {words("Hủy", "Cancel")}
            </Button>
            <Button
              disabled={busy}
              onClick={() =>
                perform(async () => {
                  await confirm.action();
                  setConfirm(null);
                })
              }
            >
              {busy && <LoaderCircle className="spin" size={15} />}{" "}
              {words("Xác nhận", "Confirm")}
            </Button>
          </footer>
        </Modal>
      )}
      {taskDetail && (
        <Modal
          open
          title={taskDetail.info.summary}
          description={`${selectedNode} · ${taskDetail.status} · ${taskDetail.info.id}`}
          onClose={() => setTaskDetail(null)}
        >
          <pre className="remote-log">
            {taskDetail.log ||
              words("Chưa có stdout/stderr.", "No stdout/stderr yet.")}
          </pre>
          <footer>
            <Button
              variant="outline"
              onClick={() =>
                perform(async () => {
                  const detail = await invoke<TaskView[]>("list_remote_tasks", {
                    id: node!.id,
                    task: taskDetail.info.id,
                  });
                  setTaskDetail(detail[0] ?? null);
                })
              }
            >
              <RefreshCw size={14} />
              {words("Tải lại", "Refresh")}
            </Button>
          </footer>
        </Modal>
      )}
    </>
  );
}

function ChangeSummary({ review, vi }: { review: Review; vi: boolean }) {
  const w = (a: string, b: string) => (vi ? a : b);
  const { change, before, diff, validation } = review;
  const after = change?.domain;
  const removing = change?.operation === "delete";
  const manual = !change || change.operation === "editor";
  const lines = diff.split("\n");
  const kind = (line: string) =>
    /^(--- |\+\+\+ |@@)/.test(line)
      ? "context"
      : line.startsWith("+")
        ? "insert"
        : line.startsWith("-")
          ? "remove"
          : "plain";
  const added = lines.filter((line) => kind(line) === "insert").length;
  const removed = lines.filter((line) => kind(line) === "remove").length;
  const flag = (v: boolean) => (v ? w("Bật", "On") : w("Tắt", "Off"));
  const tls = (value: string) =>
    value === "http"
      ? "HTTP"
      : value === "auto"
        ? w("HTTPS tự động", "Automatic HTTPS")
        : value === "certbot"
          ? "Certbot"
          : w("Chứng chỉ riêng", "Custom certificate");
  const oldNames = before?.addresses.join(", ");
  const names = after?.domains.join(", ") ?? oldNames;
  const row = (label: string, old?: string | null, next?: string | null) => {
    if (!old && !next) return null;
    const changed = change?.operation === "edit" && old !== next;
    return (
      <div className="review-row">
        <dt>{label}</dt>
        <dd>
          {changed ? (
            <>
              <span className="review-old">
                {w("Trước", "Before")} · {old || "—"}
              </span>
              <span className="review-new">
                {w("Sau", "After")} · {next || "—"}
              </span>
            </>
          ) : (
            next || old
          )}
        </dd>
      </div>
    );
  };
  return (
    <div className="change-review">
      <div className={removing ? "review-card removing" : "review-card"}>
        <strong>{names || change?.file || review.summary}</strong>
        {names && <code>{change?.file}</code>}
        {review.backup && (
          <p>
            {w(
              "Các file thay đổi sẽ được thay bằng nội dung trong bản sao lưu.",
              "Changed files will be replaced with the backed-up contents.",
            )}
          </p>
        )}
        {removing && (
          <p>
            {w(
              "Sau khi áp dụng, Caddy sẽ bỏ toàn bộ khối cấu hình này, kể cả các quy tắc nâng cao. Bản ghi DNS và chứng chỉ Certbot vẫn được giữ.",
              "Applying this removes the entire site block, including advanced rules. DNS records and Certbot certificates are kept.",
            )}
          </p>
        )}
        {!manual && (
          <dl>
            {after &&
              before &&
              oldNames !== names &&
              row(w("Tên miền", "Domain"), oldNames, names)}
            {row(
              w("Chuyển đến", "Proxy destination"),
              before?.upstreams.join(", "),
              after?.upstreams.join(", "),
            )}
            {(before?.simple !== false || after) && (
              <>
                {row(
                  "SSL / TLS",
                  before && tls(before.ssl),
                  after && tls(after.ssl),
                )}
                {row(
                  w("Chứng chỉ", "Certificate"),
                  before?.certificate,
                  after?.certificate,
                )}
                {row(
                  w("File khóa", "Key file"),
                  before?.privateKey,
                  after?.privateKey,
                )}
                {row(
                  w("Nén dữ liệu", "Compression"),
                  before && flag(before.compression),
                  after && flag(after.compression),
                )}
                {row(
                  w("Nhật ký truy cập", "Access log"),
                  before && flag(before.accessLog),
                  after && flag(after.accessLog),
                )}
              </>
            )}
          </dl>
        )}
        {!diff && (
          <p>{w("Không có thay đổi để lưu.", "No changes to save.")}</p>
        )}
      </div>
      {diff && (
        <details className="review-details" open={manual}>
          <summary>
            {w("Chi tiết thay đổi", "Change details")} ·{" "}
            <span className="review-new">
              +{added} {w("dòng thêm", "added")}
            </span>{" "}
            ·{" "}
            <span className="review-old">
              −{removed} {w("dòng bỏ", "removed")}
            </span>
          </summary>
          <pre className="config-diff">
            {lines.map((line, i) => (
              <span className={"diff-" + kind(line)} key={i}>
                {line}
                {"\n"}
              </span>
            ))}
          </pre>
        </details>
      )}
      <details className="validation-output">
        <summary>
          {w(
            "Caddy đã kiểm tra cấu hình thành công",
            "Caddy configuration check passed",
          )}
        </summary>
        <pre>{validation || "OK"}</pre>
      </details>
    </div>
  );
}
