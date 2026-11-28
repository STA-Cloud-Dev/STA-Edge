import { useCallback, useEffect, useState } from "react";
import { appName, appVersion } from "./version";
import { LockGate, LockSettings } from "./components/AppLock";
import { HealthPackages } from "./components/HealthPackages";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Management, type ManagedPage } from "./components/Management";
import { Updates, UpdateDialog, type UpdateInfo } from "./components/Updates";
import { invoke } from "./services/api";
import {
  Activity as ActivityIcon,
  ArrowDownToLine,
  ArrowRight,
  Check,
  CheckCircle2,
  ChevronDown,
  Circle,
  Code2,
  Copy,
  Database,
  FileCode2,
  Globe2,
  HardDrive,
  KeyRound,
  LayoutDashboard,
  LoaderCircle,
  LockKeyhole,
  Menu,
  MoreHorizontal,
  Network,
  Pencil,
  Plus,
  History,
  RefreshCw,
  Search,
  Server,
  Settings2,
  ShieldCheck,
  Terminal,
  Trash2,
  TriangleAlert,
  X,
  Info,
  Languages,
  Palette,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { Button, Modal } from "./components/ui";
import { NodeForm, KeyForm } from "./components/Forms";
import {
  errorText,
  memorySummary,
  type NodeRecord,
  type KeyInfo,
  type Activity,
  type Snapshot,
  type HostKey,
  type BackendError,
} from "./types";
import { translate, type TextKey } from "./locales";
import {
  WorkspaceDialog,
  localWorkspace,
  type WorkspaceStatus,
} from "./components/Workspace";

type Page =
  | "dashboard"
  | "nodes"
  | "keys"
  | "service"
  | "config"
  | "ports"
  | "logs"
  | "settings"
  | "domains"
  | "certbot"
  | "tasks"
  | "backups"
  | "updates"
  | "health"
  | "packages";
interface CheckState {
  state: "busy" | "ok" | "error";
  snapshot?: Snapshot;
  error?: string;
}
const navigation: {
  group: TextKey;
  items: { id: Page; icon: LucideIcon }[];
}[] = [
  {
    group: "general",
    items: [
      { id: "dashboard", icon: LayoutDashboard },
      { id: "nodes", icon: Server },
      { id: "keys", icon: KeyRound },
    ],
  },
  {
    group: "management",
    items: [
      { id: "domains", icon: Globe2 },
      { id: "service", icon: Network },
      { id: "config", icon: FileCode2 },
      { id: "ports", icon: Globe2 },
      { id: "health", icon: ShieldCheck },
      { id: "packages", icon: HardDrive },
    ],
  },
  { group: "sslManagement", items: [{ id: "certbot", icon: ShieldCheck }] },
  {
    group: "tools",
    items: [
      { id: "backups", icon: History },
      { id: "tasks", icon: Terminal },
      { id: "logs", icon: ActivityIcon },
    ],
  },
  {
    group: "system",
    items: [
      { id: "settings", icon: Settings2 },
      { id: "updates", icon: ArrowDownToLine },
    ],
  },
];

export default function App() {
  return (
    <LockGate>
      <AppContent />
    </LockGate>
  );
}
function AppContent() {
  const [dirtyConfig, setDirtyConfig] = useState(false);
  const [leaveAction, setLeaveAction] = useState<{ action: () => void } | null>(
    null,
  );
  const [managedFile, setManagedFile] = useState<string | undefined>();
  const [updateOffer, setUpdateOffer] = useState<UpdateInfo | null>(null);
  const [page, setPage] = useState<Page>("dashboard");
  const [lang, setLang] = useState("vi");
  const [theme, setTheme] = useState("dark");
  const t = useCallback((key: TextKey) => translate(lang, key), [lang]);
  const [nodes, setNodes] = useState<NodeRecord[]>([]);
  const [keys, setKeys] = useState<KeyInfo[]>([]);
  const [activity, setActivity] = useState<Activity[]>([]);
  const [selected, setSelected] = useState("");
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState("all");
  const [checks, setChecks] = useState<Record<string, CheckState>>({});
  const [file, setFile] = useState<Snapshot | null>(null);
  const [remoteLogs, setRemoteLogs] = useState<Snapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [task, setTask] = useState("");
  const [error, setError] = useState("");
  const [toast, setToast] = useState("");
  const [nodeForm, setNodeForm] = useState<NodeRecord | null | undefined>();
  const [keyForm, setKeyForm] = useState(false);
  const [hostKey, setHostKey] = useState<HostKey | null>(null);
  const [workspace, setWorkspace] = useState<WorkspaceStatus>(localWorkspace);
  const [workspaceForm, setWorkspaceForm] = useState(false);
  const [hostConfirm, setHostConfirm] = useState("");
  const [deleteItem, setDeleteItem] = useState<{
    type: "node" | "key";
    id: string;
    name: string;
  } | null>(null);
  const [deleteBusy, setDeleteBusy] = useState(false);
  const [mobileMenu, setMobileMenu] = useState(false);
  const current = nodes.find((n) => n.id === selected);
  const snapshot = current ? checks[current.id]?.snapshot : undefined;
  const busy = Object.values(checks).some((c) => c.state === "busy") || !!task;
  const desktop = isTauri();
  const reload = useCallback(async () => {
    const [n, k, a, w] = await Promise.all([
      invoke<NodeRecord[]>("list_nodes"),
      invoke<KeyInfo[]>("list_keys"),
      invoke<Activity[]>("list_activity"),
      invoke<WorkspaceStatus>("workspace_status"),
    ]);
    setWorkspace(w);
    setNodes(n);
    setKeys(k);
    setActivity(a);
    setSelected((s) => (n.some((v) => v.id === s) ? s : (n[0]?.id ?? "")));
  }, []);
  async function workspaceChanged() {
    setChecks({});
    setFile(null);
    setRemoteLogs(null);
    setHostKey(null);
    await reload();
    const s = await invoke<Record<string, string>>("get_settings");
    setLang(s.language ?? "vi");
    setTheme(s.theme ?? "dark");
  }
  async function syncCloud() {
    setTask("sync");
    try {
      await invoke("sync_workspace", { discard: false });
      await workspaceChanged();
      setToast(
        lang === "vi" ? "Đã đồng bộ Workspace." : "Workspace synchronized.",
      );
    } catch (e) {
      setError(errorText(e));
      setWorkspaceForm(true);
    } finally {
      setTask("");
    }
  }
  useEffect(() => {
    if (!desktop) {
      setLoading(false);
      return;
    }
    Promise.all([
      reload(),
      invoke<Record<string, string>>("get_settings").then((s) => {
        setLang(s.language ?? "vi");
        setTheme(s.theme ?? "dark");
      }),
    ])
      .catch((e) => setError(errorText(e)))
      .finally(() => setLoading(false));
  }, [reload, desktop]);
  useEffect(() => {
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      document.documentElement.dataset.theme =
        theme === "system" ? (query.matches ? "dark" : "light") : theme;
    };
    apply();
    query.addEventListener("change", apply);
    return () => query.removeEventListener("change", apply);
  }, [theme]);
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  useEffect(() => {
    if (!desktop) return;
    const update = () => {
      invoke<WorkspaceStatus>("workspace_status")
        .then(setWorkspace)
        .catch((e) => setError(errorText(e)));
    };
    window.addEventListener("sta-workspace-change", update);
    return () => window.removeEventListener("sta-workspace-change", update);
  }, [desktop]);
  useEffect(() => {
    if (!desktop) return;
    const subscription = listen("workspace-close-blocked", () => {
      setError(
        lang === "vi"
          ? "Workspace đang có tác vụ hoặc thay đổi Cloud chưa lưu. Hoàn tất tác vụ, Save Cloud hoặc bỏ thay đổi trước khi đóng."
          : "A Workspace task is running or Cloud changes are pending. Finish the task, Save Cloud or discard changes before closing.",
      );
      if (dirtyConfig)
        setLeaveAction({
          action: () => {
            getCurrentWindow().close();
          },
        });
      else setWorkspaceForm(true);
    });
    return () => {
      subscription.then((unlisten) => unlisten());
    };
  }, [desktop, lang, dirtyConfig]);
  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(""), 4500);
    return () => clearTimeout(timer);
  }, [toast]);
  function guardLeave(action: () => void) {
    if (dirtyConfig) setLeaveAction({ action });
    else action();
  }
  function navigate(p: Page) {
    guardLeave(() => {
      setPage(p);
      setMobileMenu(false);
    });
  }
  const editorDirty = useCallback((dirty: boolean) => {
    setDirtyConfig(dirty);
    if (isTauri()) invoke("set_editor_dirty", { dirty }).catch(() => {});
  }, []);
  function managedError(error: unknown) {
    const e = error as BackendError;
    if (e?.code === "HOST_KEY_REQUIRED" && e.hostKey) {
      setHostKey(e.hostKey);
      setHostConfirm("");
    }
  }
  useEffect(() => {
    if (!desktop) return;
    const timer = setTimeout(() => {
      invoke<UpdateInfo>("check_update")
        .then((result) => {
          if (result.available) setUpdateOffer(result);
        })
        .catch(() => {});
    }, 3500);
    return () => clearTimeout(timer);
  }, [desktop]);
  async function changeSetting(key: string, value: string) {
    try {
      await invoke("save_setting", { key, value });
      if (key === "language") setLang(value);
      else setTheme(value);
    } catch (e) {
      setError(errorText(e));
    }
  }
  async function checkNode(id: string, kind = "overview") {
    const node = nodes.find((n) => n.id === id);
    if (!node) return;
    setError("");
    if (kind === "overview")
      setChecks((c) => ({
        ...c,
        [id]: { state: "busy", snapshot: c[id]?.snapshot },
      }));
    else setTask(kind);
    try {
      const result = await invoke<Snapshot>("inspect_node", { id, kind });
      if (kind === "overview")
        setChecks((c) => ({ ...c, [id]: { state: "ok", snapshot: result } }));
      else if (kind === "config") setFile(result);
      else setRemoteLogs(result);
      setToast(t("sshSuccess"));
    } catch (e) {
      const err = e as BackendError;
      if (kind === "overview")
        setChecks((c) => ({
          ...c,
          [id]: { state: "error", error: errorText(e) },
        }));
      if (err?.code === "HOST_KEY_REQUIRED" && err.hostKey) {
        setHostKey(err.hostKey);
        setHostConfirm("");
      } else setError(`${node.name}: ${errorText(e)}`);
    } finally {
      setTask("");
      try {
        setActivity(await invoke<Activity[]>("list_activity"));
      } catch {
        /* Main task error remains visible. */
      }
    }
  }
  async function refreshAll() {
    for (const node of nodes.filter((n) => n.enabled)) await checkNode(node.id);
  }
  async function trust() {
    if (!hostKey) return;
    setTask("trust");
    try {
      await invoke("trust_host", {
        id: hostKey.nodeId,
        fingerprint: hostKey.fingerprint,
      });
      const id = hostKey.nodeId;
      setHostKey(null);
      await checkNode(id);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setTask("");
    }
  }
  async function remove() {
    if (!deleteItem) return;
    setDeleteBusy(true);
    try {
      await invoke(deleteItem.type === "node" ? "delete_node" : "delete_key", {
        id: deleteItem.id,
      });
      if (deleteItem.type === "node")
        setChecks((c) => {
          const next = { ...c };
          delete next[deleteItem.id];
          return next;
        });
      await reload();
      setDeleteItem(null);
      setToast(t("deleted"));
    } catch (e) {
      setError(errorText(e));
      setDeleteItem(null);
    } finally {
      setDeleteBusy(false);
    }
  }
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      setToast(t("copied"));
    } catch (e) {
      setError(errorText(e));
    }
  }
  const filtered = nodes.filter(
    (n) =>
      `${n.name} ${n.host} ${n.tags}`
        .toLowerCase()
        .includes(search.toLowerCase()) &&
      (filter === "all" ||
        (filter === "enabled" && n.enabled) ||
        (filter === "disabled" && !n.enabled)),
  );
  const verified = nodes.filter((n) => checks[n.id]?.state === "ok").length;
  const active = nodes.filter(
    (n) =>
      checks[n.id]?.state === "ok" &&
      checks[n.id]?.snapshot?.sections.caddyStatus === "active",
  ).length;
  function Empty({
    title = t("emptyTitle"),
    hint = t("emptyDescription"),
    action = true,
    icon: Icon = Server,
  }: {
    title?: string;
    hint?: string;
    action?: boolean;
    icon?: LucideIcon;
  }) {
    return (
      <div className="empty-state">
        <div className="empty-art">
          <span />
          <span />
          <div>
            <Icon size={34} strokeWidth={1.25} />
          </div>
        </div>
        <h3>{title}</h3>
        <p>{hint}</p>
        {action && (
          <Button onClick={() => setNodeForm(null)} disabled={!desktop}>
            <Plus size={16} />
            {t("addNode")}
          </Button>
        )}
      </div>
    );
  }
  function Badge({ node }: { node: NodeRecord }) {
    const state = checks[node.id]?.state;
    return (
      <span
        className={`badge ${!node.enabled ? "muted" : state === "ok" ? "success" : state === "error" ? "error" : state === "busy" ? "info" : "muted"}`}
      >
        {state === "busy" ? (
          <LoaderCircle size={11} className="spin" />
        ) : (
          <Circle size={7} fill="currentColor" />
        )}
        {!node.enabled
          ? t("disabled")
          : state === "ok"
            ? t("connected")
            : state === "error"
              ? t("failed")
              : state === "busy"
                ? t("running")
                : t("notChecked")}
      </span>
    );
  }
  function ActivityList({ all = false }: { all?: boolean }) {
    return activity.length ? (
      <div className="activity-list">
        {activity.slice(0, all ? 200 : 5).map((a) => (
          <article key={a.id}>
            <div className={`activity-dot ${a.level.toLowerCase()}`}>
              {a.level === "ERROR" ? (
                <TriangleAlert size={15} />
              ) : (
                <Check size={15} />
              )}
            </div>
            <div>
              <strong>
                {a.action}
                <span>{a.nodeName}</span>
              </strong>
              <p>{a.message}</p>
            </div>
            <time dateTime={a.createdAt}>
              {new Date(a.createdAt).toLocaleString(lang, {
                hour: "2-digit",
                minute: "2-digit",
                day: "2-digit",
                month: "2-digit",
              })}
            </time>
          </article>
        ))}
      </div>
    ) : (
      <p className="quiet-empty">{t("noActivity")}</p>
    );
  }
  function RawPanel({ title, text }: { title: string; text?: string }) {
    return (
      <section className="panel raw-panel">
        <h3>{title}</h3>
        <pre>{text || t("notLoaded")}</pre>
      </section>
    );
  }

  return (
    <div className="app-shell">
      {mobileMenu && (
        <div
          className="sidebar-backdrop"
          onClick={() => setMobileMenu(false)}
        />
      )}
      <aside className={`sidebar ${mobileMenu ? "is-open" : ""}`}>
        <a
          className="brand"
          href="#"
          onClick={(e) => {
            e.preventDefault();
            navigate("dashboard");
          }}
        >
          <img src="/logo.png" alt="STA" />
          <div>
            <strong>
              STA <b className="brand-ssl">SSL</b>
              <span>PROXY MANAGER</span>
            </strong>
          </div>
          <span className="brand-version">v{appVersion}</span>
        </a>
        <button
          className="workspace-label"
          onClick={() => guardLeave(() => setWorkspaceForm(true))}
          disabled={!desktop || busy}
        >
          <span className="workspace-mark">S</span>
          <div>
            <small>{t("workspace")}</small>
            <strong>{workspace.name}</strong>
          </div>
          <ChevronDown size={14} />
        </button>
        <nav aria-label="Main navigation">
          {navigation.map((group) => (
            <section key={group.group}>
              <h2>{t(group.group)}</h2>
              {group.items.map(({ id, icon: Icon }) => (
                <button
                  key={id}
                  className={`nav-item ${page === id ? "active" : ""}`}
                  data-page={id}
                  onClick={() => navigate(id)}
                  aria-current={page === id ? "page" : undefined}
                >
                  <span className="nav-icon" aria-hidden="true">
                    <Icon size={17} strokeWidth={1.8} />
                  </span>
                  <span>{t(id)}</span>
                  {id === "nodes" && (
                    <small>{nodes.length.toString().padStart(2, "0")}</small>
                  )}
                  {page === id && <span className="nav-marker" />}
                </button>
              ))}
            </section>
          ))}
        </nav>
        <div className="sidebar-footer">
          <ShieldCheck size={20} />
          <div>
            <strong>Direct SSH</strong>
            <small>{t("local")} · Secure Storage</small>
          </div>
          <span className="status-dot" />
        </div>
      </aside>
      <div className="main-shell">
        <header className="topbar">
          <div className="breadcrumb">
            <Button
              variant="ghost"
              className="mobile-menu"
              onClick={() => setMobileMenu(true)}
              aria-label="Menu"
            >
              <Menu size={20} />
            </Button>
            <span>STA Cloud</span>
            <span>/</span>
            <strong>{t(page)}</strong>
          </div>
          <div className="topbar-right">
            <button
              className="workspace-sync"
              disabled={busy || !desktop}
              onClick={() =>
                guardLeave(() => {
                  if (workspace.mode === "cloud") syncCloud();
                  else setWorkspaceForm(true);
                })
              }
            >
              {workspace.mode === "cloud" ? (
                <RefreshCw size={13} />
              ) : (
                <Database size={13} />
              )}{" "}
              {workspace.mode === "cloud"
                ? lang === "vi"
                  ? "Đồng bộ"
                  : "Sync"
                : "Local"}
            </button>
            <div className="node-selector">
              <Server size={14} />
              <select
                value={selected}
                onChange={(e) => {
                  const id = e.target.value;
                  guardLeave(() => setSelected(id));
                }}
                aria-label={t("selectNode")}
                disabled={!nodes.length}
              >
                {!nodes.length && <option value="">{t("noNodes")}</option>}
                {nodes.map((n) => (
                  <option key={n.id} value={n.id}>
                    {n.name} · {n.host}
                  </option>
                ))}
              </select>
              <ChevronDown size={13} />
            </div>
            <span className="avatar">ST</span>
          </div>
        </header>
        <main>
          {!desktop && (
            <div className="preview-banner">
              <Info size={17} />
              <span>
                {lang === "vi"
                  ? "Xem trước giao diện · Mở ứng dụng trên máy tính hoặc điện thoại để quản lý máy chủ."
                  : "Interface preview · Open the desktop or mobile app to manage your servers."}
              </span>
            </div>
          )}
          {error && (
            <div className="error-banner" role="alert">
              <TriangleAlert size={18} />
              <span>{error}</span>
              <Button
                variant="ghost"
                onClick={() => setError("")}
                aria-label="Close error"
              >
                <X size={16} />
              </Button>
            </div>
          )}
          {workspace.pending && (
            <div className="error-banner">
              <TriangleAlert size={18} />
              <span>
                {lang === "vi"
                  ? "Thay đổi Cloud chưa lưu; đang giữ trong RAM. Bấm Save Cloud trước khi đóng ứng dụng."
                  : "Cloud changes are pending in RAM. Save Cloud before closing."}
              </span>
              <Button
                variant="outline"
                onClick={() => guardLeave(() => setWorkspaceForm(true))}
              >
                Save Cloud
              </Button>
            </div>
          )}
          {loading ? (
            <div className="skeleton-grid" aria-label={t("loading")}>
              {Array.from({ length: 6 }, (_, i) => (
                <div className="skeleton" key={i} />
              ))}
            </div>
          ) : (
            <>
              {page === "dashboard" && (
                <>
                  <div className="page-heading overview-heading">
                    <div>
                      <span className="eyebrow">
                        <ShieldCheck size={15} /> SSL & SSH / CONTROL CENTER
                      </span>
                      <h1>{t("title")}</h1>
                      <p>{t("subtitle")}</p>
                    </div>
                    <Button
                      variant="outline"
                      onClick={refreshAll}
                      disabled={busy || !nodes.some((n) => n.enabled)}
                    >
                      <RefreshCw size={15} className={busy ? "spin" : ""} />
                      {t("refreshAll")}
                    </Button>
                  </div>
                  <div className="stats-grid">
                    {[
                      {
                        label: t("totalNodes"),
                        value: nodes.length,
                        icon: Server,
                        detail: "INVENTORY",
                      },
                      {
                        label: t("verified"),
                        value: verified,
                        icon: ShieldCheck,
                        detail: "SSH VERIFIED",
                      },
                      {
                        label: t("unchecked"),
                        value: nodes.length - verified,
                        icon: Network,
                        detail: "AWAITING CHECK",
                      },
                      {
                        label: t("caddyActive"),
                        value: active,
                        icon: ActivityIcon,
                        detail: "CADDY SERVICE",
                      },
                    ].map(({ label, value, icon: Icon, detail }, i) => (
                      <section className={`stat-card stat-${i}`} key={detail}>
                        <div>
                          <span>{label}</span>
                          <span className="stat-icon">
                            <Icon size={20} />
                          </span>
                        </div>
                        <strong>{value.toString().padStart(2, "0")}</strong>
                        <small>
                          <span />
                          {detail}
                        </small>
                        <div className="stat-rule" />
                      </section>
                    ))}
                  </div>
                  <section className="panel fleet-panel">
                    <div className="panel-heading">
                      <div>
                        <h2>
                          {t("fleet")}
                          <span className="count">{nodes.length}</span>
                        </h2>
                        <p>{t("fleetHint")}</p>
                      </div>
                      <Button
                        onClick={() => setNodeForm(null)}
                        disabled={!desktop}
                      >
                        <Plus size={16} />
                        {t("addNode")}
                      </Button>
                    </div>
                    {!nodes.length ? (
                      <Empty />
                    ) : (
                      <div className="fleet-list">
                        {nodes.map((n, i) => (
                          <article
                            key={n.id}
                            onClick={() => {
                              setSelected(n.id);
                              navigate("nodes");
                            }}
                            tabIndex={0}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") {
                                setSelected(n.id);
                                navigate("nodes");
                              }
                            }}
                          >
                            <span className="fleet-number">
                              {String(i + 1).padStart(2, "0")}
                            </span>
                            <span className="server-icon">
                              <Server size={21} />
                            </span>
                            <div className="fleet-name">
                              <strong>{n.name}</strong>
                              <span className="mono">
                                {n.username}@{n.host}:{n.port}
                              </span>
                            </div>
                            <div className="fleet-tags">
                              {n.tags
                                .split(",")
                                .filter(Boolean)
                                .slice(0, 2)
                                .map((tag) => (
                                  <span key={tag}>{tag.trim()}</span>
                                ))}
                            </div>
                            <Badge node={n} />
                            <ArrowRight size={16} />
                          </article>
                        ))}
                      </div>
                    )}
                  </section>
                  <div className="dashboard-bottom">
                    <section className="panel">
                      <div className="panel-heading">
                        <h2>{t("recent")}</h2>
                        <Button
                          variant="ghost"
                          onClick={() => navigate("logs")}
                        >
                          {t("viewAll")}
                          <ArrowRight size={14} />
                        </Button>
                      </div>
                      <ActivityList />
                    </section>
                    <section className="security-panel">
                      <div className="security-grid" />
                      <ShieldCheck size={32} strokeWidth={1.2} />
                      <span className="eyebrow">LOCAL FIRST. ALWAYS.</span>
                      <h3>SSH → VPS</h3>
                      <p>{t("securityHint")}</p>
                      <div>
                        <LockKeyhole size={13} />
                        <span>OS SECURE STORAGE</span>
                        <span className="status-dot" />
                      </div>
                    </section>
                  </div>
                </>
              )}
              {page === "nodes" && (
                <>
                  <div className="page-heading">
                    <div>
                      <span className="eyebrow">INFRASTRUCTURE / NODES</span>
                      <h1>{t("nodes")}</h1>
                      <p>{t("fleetHint")}</p>
                    </div>
                    <Button
                      onClick={() => setNodeForm(null)}
                      disabled={!desktop}
                    >
                      <Plus size={16} />
                      {t("addNode")}
                    </Button>
                  </div>
                  <div className="toolbar">
                    <div className="search-input">
                      <Search size={17} />
                      <input
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        placeholder={t("search")}
                        aria-label={t("search")}
                      />
                    </div>
                    <select
                      value={filter}
                      onChange={(e) => setFilter(e.target.value)}
                      aria-label="Filter Nodes"
                    >
                      <option value="all">{t("allNodes")}</option>
                      <option value="enabled">{t("enabled")}</option>
                      <option value="disabled">{t("disabled")}</option>
                    </select>
                  </div>
                  {!nodes.length ? (
                    <section className="panel">
                      <Empty />
                    </section>
                  ) : !filtered.length ? (
                    <section className="panel">
                      <Empty title={t("noResults")} hint="" action={false} />
                    </section>
                  ) : (
                    <div className="node-grid">
                      {filtered.map((n) => (
                        <section
                          className={`panel node-card ${selected === n.id ? "selected" : ""}`}
                          key={n.id}
                        >
                          <header>
                            <span className="server-icon">
                              <Server size={22} />
                            </span>
                            <Badge node={n} />
                          </header>
                          <button
                            className="node-title"
                            onClick={() => setSelected(n.id)}
                          >
                            <h2>{n.name}</h2>
                            <span className="mono">
                              {n.username}@{n.host}:{n.port}
                            </span>
                          </button>
                          <p>{n.description || "—"}</p>
                          <div className="node-meta">
                            <span>
                              {n.auth === "key" ? (
                                <KeyRound size={13} />
                              ) : (
                                <LockKeyhole size={13} />
                              )}{" "}
                              {n.auth === "key"
                                ? keys.find((k) => k.id === n.keyId)?.name
                                : t("password")}
                            </span>
                            <span>{n.service}</span>
                          </div>
                          <footer>
                            <Button
                              variant="outline"
                              onClick={() => {
                                setSelected(n.id);
                                checkNode(n.id);
                              }}
                              disabled={busy || !n.enabled}
                            >
                              <RefreshCw
                                size={14}
                                className={
                                  checks[n.id]?.state === "busy" ? "spin" : ""
                                }
                              />
                              {t("test")}
                            </Button>
                            <Button
                              variant="ghost"
                              onClick={() => setNodeForm(n)}
                              aria-label={`${t("edit")} ${n.name}`}
                            >
                              <Pencil size={15} />
                            </Button>
                            <Button
                              variant="ghost"
                              onClick={() =>
                                setNodeForm({
                                  ...n,
                                  id: "",
                                  name: `${n.name} (copy)`,
                                })
                              }
                              aria-label={t("duplicate")}
                              title={t("duplicate")}
                            >
                              <Copy size={15} />
                            </Button>
                            <Button
                              variant="ghost"
                              className="danger-text"
                              onClick={() =>
                                setDeleteItem({
                                  type: "node",
                                  id: n.id,
                                  name: n.name,
                                })
                              }
                              aria-label={`${t("remove")} ${n.name}`}
                            >
                              <Trash2 size={15} />
                            </Button>
                          </footer>
                        </section>
                      ))}
                    </div>
                  )}
                  {current && snapshot && (
                    <>
                      <div className="section-heading">
                        <h2>
                          {current.name} <small>{t("serverInfo")}</small>
                        </h2>
                        <time>
                          {t("lastChecked")}:{" "}
                          {new Date(snapshot.checkedAt).toLocaleString(lang)}
                        </time>
                      </div>
                      <div className="details-grid">
                        <RawPanel
                          title="OS / Kernel"
                          text={[
                            snapshot.sections.os,
                            snapshot.sections.kernel,
                          ].join("\n")}
                        />
                        <RawPanel
                          title={t("uptime")}
                          text={snapshot.sections.uptime}
                        />
                        <RawPanel
                          title={t("memory")}
                          text={snapshot.sections.memory}
                        />
                        <RawPanel
                          title={t("disk")}
                          text={snapshot.sections.disk}
                        />
                      </div>
                    </>
                  )}
                </>
              )}
              {page === "keys" && (
                <>
                  <div className="page-heading">
                    <div>
                      <span className="eyebrow">ACCESS / SSH KEYS</span>
                      <h1>{t("keys")}</h1>
                      <p>{t("keyHint")}</p>
                    </div>
                    <Button
                      onClick={() => setKeyForm(true)}
                      disabled={!desktop}
                    >
                      <Plus size={16} />
                      {t("importKey")}
                    </Button>
                  </div>
                  {!keys.length ? (
                    <section className="panel">
                      <Empty
                        title={t("noKeys")}
                        hint={t("noKeysHint")}
                        action={false}
                        icon={KeyRound}
                      />
                    </section>
                  ) : (
                    <div className="key-list">
                      {keys.map((k) => (
                        <section className="panel key-card" key={k.id}>
                          <div className="server-icon">
                            <KeyRound size={22} />
                          </div>
                          <div>
                            <h2>
                              {k.name}
                              <span className="badge info">{k.algorithm}</span>
                            </h2>
                            <code>{k.fingerprint}</code>
                            <p>
                              {t("keyInUse")}:{" "}
                              {nodes
                                .filter((n) => n.keyId === k.id)
                                .map((n) => n.name)
                                .join(", ") || "—"}
                            </p>
                            <details>
                              <summary>Public Key</summary>
                              <pre>{k.publicKey}</pre>
                            </details>
                          </div>
                          <div>
                            <Button
                              variant="outline"
                              onClick={() => copy(k.publicKey)}
                            >
                              <Copy size={14} />
                              {t("copyPublic")}
                            </Button>
                            <Button
                              variant="ghost"
                              className="danger-text"
                              onClick={() =>
                                setDeleteItem({
                                  type: "key",
                                  id: k.id,
                                  name: k.name,
                                })
                              }
                              aria-label={t("remove")}
                            >
                              <Trash2 size={16} />
                            </Button>
                          </div>
                        </section>
                      ))}
                    </div>
                  )}
                </>
              )}
              {(
                [
                  "domains",
                  "service",
                  "config",
                  "certbot",
                  "tasks",
                  "backups",
                ] as Page[]
              ).includes(page) && (
                <Management
                  key={`${workspace.mode}:${workspace.name}:${selected}:${page}`}
                  page={page as ManagedPage}
                  node={current}
                  lang={lang}
                  onError={managedError}
                  onDirty={editorDirty}
                  initialFile={managedFile}
                  onNavigate={(next, file) => {
                    setManagedFile(file);
                    navigate(next);
                  }}
                />
              )}
              {page === "ports" && (
                <>
                  <div className="page-heading">
                    <div>
                      <span className="eyebrow">
                        CADDY / {current?.name ?? t("selectNode")}
                      </span>
                      <h1>{t("ports")}</h1>
                      <p>{t("portHint")}</p>
                    </div>
                    <Button
                      variant="outline"
                      disabled={!current || busy}
                      onClick={() => current && checkNode(current.id)}
                    >
                      <RefreshCw size={15} />
                      {t("refresh")}
                    </Button>
                  </div>
                  {snapshot ? (
                    <RawPanel
                      title={`${current?.name} · ss -lntup`}
                      text={snapshot.sections.ports}
                    />
                  ) : (
                    <section className="panel">
                      <Empty
                        title={t("noSnapshot")}
                        hint={t("snapshotHint")}
                        action={false}
                      />
                    </section>
                  )}
                </>
              )}
              {page === "updates" && (
                <Updates lang={lang} onAvailable={setUpdateOffer} />
              )}
              {page === "logs" && (
                <>
                  <div className="page-heading">
                    <div>
                      <span className="eyebrow">WORKSPACE / ACTIVITY</span>
                      <h1>{t("logs")}</h1>
                      <p>{t("activityHint")}</p>
                    </div>
                    <Button
                      variant="outline"
                      disabled={!desktop}
                      onClick={() =>
                        reload().catch((e) => setError(errorText(e)))
                      }
                    >
                      <RefreshCw size={15} />
                      {t("refresh")}
                    </Button>
                  </div>
                  <section className="panel">
                    <ActivityList all />
                  </section>
                </>
              )}
              {(["health", "packages"] as Page[]).includes(page) && (
                <HealthPackages
                  key={`${selected}:${page}`}
                  page={page as "health" | "packages"}
                  node={current}
                  lang={lang}
                  initialDomain={managedFile}
                />
              )}
              {page === "settings" && (
                <>
                  <div className="page-heading">
                    <div>
                      <span className="eyebrow">SYSTEM / PREFERENCES</span>
                      <h1>{t("settings")}</h1>
                      <p>{t("build")}</p>
                    </div>
                  </div>
                  <section className="panel settings-panel">
                    <LockSettings lang={lang} />
                    <div className="setting-row">
                      <div>
                        <h3>
                          <Palette size={17} />
                          {t("theme")}
                        </h3>
                        <p>
                          {t("dark")} / {t("light")} / {t("systemTheme")}
                        </p>
                      </div>
                      <select
                        value={theme}
                        onChange={(e) => changeSetting("theme", e.target.value)}
                        disabled={!desktop}
                      >
                        <option value="dark">{t("dark")}</option>
                        <option value="light">{t("light")}</option>
                        <option value="system">{t("systemTheme")}</option>
                      </select>
                    </div>
                    <div className="setting-row">
                      <div>
                        <h3>
                          <Languages size={17} />
                          {t("language")}
                        </h3>
                        <p>Tiếng Việt / English</p>
                      </div>
                      <select
                        value={lang}
                        onChange={(e) =>
                          changeSetting("language", e.target.value)
                        }
                        disabled={!desktop}
                      >
                        <option value="vi">Tiếng Việt</option>
                        <option value="en">English</option>
                      </select>
                    </div>
                    <div className="setting-row">
                      <div>
                        <h3>
                          <ShieldCheck size={17} />
                          {t("security")}
                        </h3>
                        <p>{t("securityHint")}</p>
                      </div>
                      <span className="badge success">
                        {/Android/i.test(navigator.userAgent)
                          ? "Android Keystore"
                          : "Windows DPAPI"}
                      </span>
                    </div>
                    <div className="setting-row">
                      <div>
                        <h3>
                          <Info size={17} />
                          {t("about")}
                        </h3>
                        <p>{t("aboutHint")}</p>
                      </div>
                      <span className="badge info">v{appVersion}</span>
                    </div>
                  </section>
                </>
              )}
            </>
          )}
          <footer className="main-footer">
            <span>
              {appName.toUpperCase()} <span>/</span> {appVersion}
            </span>
            <span>
              <ShieldCheck size={12} />
              Direct SSH
            </span>
          </footer>
        </main>
      </div>
      {workspaceForm && (
        <WorkspaceDialog
          status={workspace}
          lang={lang}
          onClose={() => setWorkspaceForm(false)}
          onChanged={workspaceChanged}
        />
      )}{" "}
      {updateOffer && (
        <UpdateDialog
          update={updateOffer}
          lang={lang}
          onClose={() => setUpdateOffer(null)}
        />
      )}{" "}
      {leaveAction && (
        <Modal
          open
          title={
            lang === "vi"
              ? "Bỏ thay đổi Caddyfile chưa lưu?"
              : "Discard unsaved Caddyfile edits?"
          }
          description={current?.name}
          onClose={() => setLeaveAction(null)}
        >
          <footer>
            <Button variant="outline" onClick={() => setLeaveAction(null)}>
              {lang === "vi" ? "Ở lại" : "Stay"}
            </Button>
            <Button
              variant="destructive"
              onClick={async () => {
                await invoke("set_editor_dirty", { dirty: false });
                setDirtyConfig(false);
                const action = leaveAction.action;
                setLeaveAction(null);
                action();
              }}
            >
              {lang === "vi" ? "Bỏ thay đổi" : "Discard"}
            </Button>
          </footer>
        </Modal>
      )}{" "}
      {toast && (
        <div className="toast" role="status">
          <CheckCircle2 size={18} />
          {toast}
        </div>
      )}
      {nodeForm !== undefined && (
        <NodeForm
          key={nodeForm?.id ?? "new"}
          node={nodeForm}
          keys={keys}
          t={t}
          onClose={() => setNodeForm(undefined)}
          onSaved={async () => {
            setChecks({});
            setFile(null);
            setRemoteLogs(null);
            await reload();
            setToast(t("saved"));
          }}
        />
      )}
      {keyForm && (
        <KeyForm
          t={t}
          onClose={() => setKeyForm(false)}
          onSaved={async () => {
            await reload();
            setToast(t("keyImported"));
          }}
        />
      )}
      {hostKey && (
        <Modal
          open
          title={t("trustTitle")}
          description={t("trustHint")}
          onClose={() => !task && setHostKey(null)}
        >
          {hostKey.previous && <p className="error-box">{t("hostChanged")}</p>}
          <div className="host-key-details">
            <Server size={28} />
            <h3>
              {hostKey.host}:{hostKey.port}
            </h3>
            <code>{hostKey.fingerprint}</code>
            {hostKey.previous && (
              <>
                <small>{t("previousKey")}</small>
                <code className="danger-text">{hostKey.previous}</code>
              </>
            )}
          </div>
          {hostKey.previous && (
            <label>
              {t("confirmHost")}
              <input
                value={hostConfirm}
                onChange={(e) => setHostConfirm(e.target.value)}
                autoComplete="off"
              />
            </label>
          )}
          <footer>
            <Button
              variant="outline"
              disabled={!!task}
              onClick={() => setHostKey(null)}
            >
              {t("cancel")}
            </Button>
            <Button
              onClick={trust}
              disabled={
                !!task || (!!hostKey.previous && hostConfirm !== hostKey.host)
              }
            >
              <ShieldCheck size={16} />
              {t("trust")}
            </Button>
          </footer>
        </Modal>
      )}
      {deleteItem && (
        <Modal
          open
          title={`${t("confirmDelete")}: ${deleteItem.name}`}
          description={t(
            deleteItem.type === "node" ? "deleteNodeHint" : "deleteKeyHint",
          )}
          onClose={() => !deleteBusy && setDeleteItem(null)}
        >
          <footer>
            <Button
              variant="outline"
              onClick={() => setDeleteItem(null)}
              disabled={deleteBusy}
            >
              {t("cancel")}
            </Button>
            <Button
              variant="destructive"
              disabled={deleteBusy}
              onClick={remove}
            >
              {deleteBusy ? (
                <LoaderCircle className="spin" size={15} />
              ) : (
                <Trash2 size={15} />
              )}{" "}
              {t("remove")}
            </Button>
          </footer>
        </Modal>
      )}
    </div>
  );
}
