import { execSync } from "node:child_process";
import { cpSync, mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

// The interactive browser demo was retired with the web GUI; the website shows
// screenshots of the native client instead.
const root = fileURLToPath(new URL("../", import.meta.url));
for (const [directory, command] of [
  ["website", "npm run build"],
  ["apps/admin", "npm run build"],
]) execSync(command, { cwd: join(root, directory), stdio: "inherit" });

const output = join(root, "website/dist");
mkdirSync(join(output, "admin"), { recursive: true });
cpSync(join(root, "apps/admin/dist"), join(output, "admin"), { recursive: true });
writeFileSync(join(output, ".nojekyll"), "");
console.log("Website assembled in website/dist");
