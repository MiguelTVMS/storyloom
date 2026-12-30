import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const windows = process.platform === "win32";

const steps = [
  ["cargo", ["test", "--workspace"]],
  ["cargo", ["llvm-cov", "--workspace", "--fail-under-lines", "90", "--summary-only"]],
  [windows ? "npm.cmd" : "npm", ["test", "--prefix", "ui"]],
  ["cargo", ["build", "--workspace"]],
  ["cargo", ["build", "-p", "storyloom-app"]],
];

for (const [command, args] of steps) {
  console.log(`\n> ${command} ${args.join(" ")}`);
  const result = spawnSync(command, args, {
    cwd: root,
    stdio: "inherit",
    shell: windows,
  });
  if (result.error) {
    console.error(result.error.message);
    process.exit(1);
  }
  if (result.status !== 0) {
    process.exit(result.status ?? 1);
  }
}
