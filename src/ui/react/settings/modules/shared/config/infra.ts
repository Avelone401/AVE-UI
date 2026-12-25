import { app, path } from "@tauri-apps/api";
import { version as compatibleVersion } from "libs/core/package.json";

export const EnvConfig = {
  version: await app.getVersion(),
  /** Version of the project AVE UI is based on, the one that the resources declare as target. */
  compatibleVersion,
  dataPath: await path.appDataDir(),
};

export async function resolveDataPath(...sub: string[]) {
  return await path.join(await path.appDataDir(), ...sub);
}
