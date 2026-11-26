import { invoke as tauriInvoke, type InvokeArgs } from "@tauri-apps/api/core";
const mutations = new Set([
  "save_node",
  "delete_node",
  "import_key",
  "delete_key",
  "trust_host",
  "save_setting",
  "push_workspace",
  "sync_workspace",
  "connect_workspace",
  "use_local_workspace",
  "connect_saved_workspace",
]);
export async function invoke<T = unknown>(
  command: string,
  args?: InvokeArgs,
): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } finally {
    if (mutations.has(command))
      window.dispatchEvent(new Event("sta-workspace-change"));
  }
}
