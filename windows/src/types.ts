export interface NodeRecord {
  id: string;
  name: string;
  host: string;
  port: number;
  username: string;
  auth: "password" | "key";
  keyId: string | null;
  caddyfile: string;
  service: string;
  description: string;
  tags: string;
  enabled: boolean;
  timeout: number;
  updatedAt: string;
}
export interface Credentials {
  password: string;
  privateKey: string;
  passphrase: string;
}
export interface KeyInfo {
  id: string;
  name: string;
  fingerprint: string;
  publicKey: string;
  algorithm: string;
  createdAt: string;
}
export interface Snapshot {
  nodeId: string;
  checkedAt: string;
  sections: Record<string, string>;
}
export interface Activity {
  id: string;
  nodeName: string;
  action: string;
  level: string;
  message: string;
  createdAt: string;
}
export interface HostKey {
  nodeId: string;
  host: string;
  port: number;
  fingerprint: string;
  previous: string | null;
}
export interface BackendError {
  message: string;
  code: string;
  hostKey?: HostKey;
}
export const emptyNode = (): NodeRecord => ({
  id: "",
  name: "",
  host: "",
  port: 22,
  username: "root",
  auth: "password",
  keyId: null,
  caddyfile: "/etc/caddy/Caddyfile",
  service: "caddy",
  description: "",
  tags: "",
  enabled: true,
  timeout: 15,
  updatedAt: "",
});
export function errorText(error: unknown): string {
  return typeof error === "string"
    ? error
    : error && typeof error === "object" && "message" in error
      ? String(error.message)
      : "Operation failed";
}
export function memorySummary(raw?: string) {
  const line = raw
    ?.split("\n")
    .find((l) => l.trim().startsWith("Mem:"))
    ?.trim()
    .split(/\s+/);
  if (!line || line.length < 4) return null;
  const total = Number(line[1]),
    used = Number(line[2]);
  return total > 0 && Number.isFinite(used)
    ? { total, used, percent: Math.round((used / total) * 100) }
    : null;
}
