import metadata from "../package.json";
import configuration from "../src-tauri/tauri.conf.json";
export const appVersion = metadata.version;
export const appName = configuration.productName;
