import { useState, type FormEvent } from "react";
import { invoke } from "../services/api";
import { FileKey, FolderOpen, LoaderCircle } from "lucide-react";
import { Button, Modal } from "./ui";
import { emptyNode, errorText, type NodeRecord, type KeyInfo } from "../types";
import type { TextKey } from "../locales";
type T = (key: TextKey) => string;

export function NodeForm({
  node,
  keys,
  t,
  onClose,
  onSaved,
}: {
  node: NodeRecord | null;
  keys: KeyInfo[];
  t: T;
  onClose: () => void;
  onSaved: () => Promise<void>;
}) {
  const [form, setForm] = useState(node ?? emptyNode());
  const [password, setPassword] = useState("");
  const [sudoPassword, setSudoPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const update = <K extends keyof NodeRecord>(key: K, value: NodeRecord[K]) =>
    setForm((f) => ({ ...f, [key]: value }));
  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await invoke("save_node", {
        node: form,
        credentials:
          password || sudoPassword
            ? { password, privateKey: "", passphrase: "", sudoPassword }
            : null,
      });
      setPassword("");
      await onSaved();
      onClose();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Modal
      open
      title={node?.id ? t("edit") : t("addNode")}
      description={t("keyHint")}
      onClose={() => !busy && onClose()}
    >
      <form onSubmit={submit}>
        <div className="form-grid">
          <label>
            {t("name")}
            <input
              autoFocus
              required
              maxLength={100}
              value={form.name}
              onChange={(e) => update("name", e.target.value)}
              placeholder="STA Production"
            />
          </label>
          <label>
            {t("host")}
            <input
              required
              value={form.host}
              onChange={(e) => update("host", e.target.value)}
              placeholder="203.0.113.10"
            />
          </label>
          <label>
            SSH Port
            <input
              type="number"
              required
              min={1}
              max={65535}
              value={form.port}
              onChange={(e) => update("port", Number(e.target.value))}
            />
          </label>
          <label>
            {t("username")}
            <input
              required
              value={form.username}
              onChange={(e) => update("username", e.target.value)}
              autoComplete="off"
            />
          </label>
          <label>
            {t("auth")}
            <select
              value={form.auth}
              onChange={(e) =>
                update("auth", e.target.value as NodeRecord["auth"])
              }
            >
              <option value="password">{t("password")}</option>
              <option value="key">{t("key")}</option>
            </select>
          </label>
          {form.auth === "password" ? (
            <label>
              {t("password")}
              <input
                type="password"
                autoComplete="new-password"
                value={password}
                required={!form.id}
                onChange={(e) => setPassword(e.target.value)}
                placeholder={form.id ? t("keepPassword") : ""}
              />
            </label>
          ) : (
            <label>
              {t("key")}
              <select
                required
                value={form.keyId ?? ""}
                onChange={(e) => update("keyId", e.target.value || null)}
              >
                <option value="">— {t("keys")} —</option>
                {keys.map((k) => (
                  <option key={k.id} value={k.id}>
                    {k.name} · {k.algorithm}
                  </option>
                ))}
              </select>
            </label>
          )}
          <label>
            {t("sudoPassword")}
            <input
              type="password"
              value={sudoPassword}
              onChange={(e) => setSudoPassword(e.target.value)}
              autoComplete="new-password"
              placeholder={t("keepPassword")}
            />
          </label>
          <label>
            {t("timeout")}
            <input
              type="number"
              min={3}
              max={120}
              required
              value={form.timeout}
              onChange={(e) => update("timeout", Number(e.target.value))}
            />
          </label>
          <label>
            {t("tags")}
            <input
              value={form.tags}
              maxLength={500}
              onChange={(e) => update("tags", e.target.value)}
              placeholder="production, singapore"
            />
          </label>
        </div>
        <details className="form-details">
          <summary>{t("advanced")}</summary>
          <div className="form-grid">
            <label>
              Caddyfile Path
              <input
                value={form.caddyfile}
                required
                onChange={(e) => update("caddyfile", e.target.value)}
              />
            </label>
            <label>
              Service Name
              <input
                value={form.service}
                required
                onChange={(e) => update("service", e.target.value)}
              />
            </label>
          </div>
        </details>
        <label>
          {t("description")}
          <textarea
            rows={2}
            maxLength={2000}
            value={form.description}
            onChange={(e) => update("description", e.target.value)}
          />
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={form.enabled}
            onChange={(e) => update("enabled", e.target.checked)}
          />
          {t("enabled")}
        </label>
        {error && (
          <p className="error-box" role="alert">
            {error}
          </p>
        )}
        <footer>
          <Button
            type="button"
            variant="outline"
            onClick={onClose}
            disabled={busy}
          >
            {t("cancel")}
          </Button>
          <Button disabled={busy}>
            {busy && <LoaderCircle className="spin" size={16} />} {t("save")}
          </Button>
        </footer>
      </form>
    </Modal>
  );
}

export function KeyForm({
  t,
  onClose,
  onSaved,
}: {
  t: T;
  onClose: () => void;
  onSaved: () => Promise<void>;
}) {
  const [name, setName] = useState("");
  const [key, setKey] = useState("");
  const [pass, setPass] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function pick() {
    try {
      const text = await invoke<string | null>("pick_key_file");
      if (text) setKey(text);
    } catch (e) {
      setError(errorText(e));
    }
  }
  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await invoke("import_key", {
        name,
        credentials: { password: "", privateKey: key, passphrase: pass },
      });
      setKey("");
      setPass("");
      await onSaved();
      onClose();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Modal
      open
      title={t("importKey")}
      description={t("keyHint")}
      onClose={() => !busy && onClose()}
    >
      <form onSubmit={submit}>
        <label>
          {t("keyName")}
          <input
            autoFocus
            required
            maxLength={100}
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
        </label>
        <div className="field-heading">
          <span>
            <FileKey size={16} /> {t("privateKey")}
          </span>
          <Button type="button" variant="outline" onClick={pick}>
            <FolderOpen size={15} />
            {t("pickFile")}
          </Button>
        </div>
        <textarea
          className="secret-input mono"
          required
          aria-label={t("privateKey")}
          rows={7}
          value={key}
          onChange={(e) => setKey(e.target.value)}
          placeholder="-----BEGIN OPENSSH PRIVATE KEY-----"
          autoComplete="off"
          spellCheck={false}
        />
        <label>
          {t("passphrase")}
          <input
            type="password"
            value={pass}
            onChange={(e) => setPass(e.target.value)}
            autoComplete="new-password"
          />
        </label>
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
            {t("cancel")}
          </Button>
          <Button disabled={busy}>
            {busy && <LoaderCircle size={16} className="spin" />}
            {t("importKey")}
          </Button>
        </footer>
      </form>
    </Modal>
  );
}
