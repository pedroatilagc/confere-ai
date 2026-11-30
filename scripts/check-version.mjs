import { readFileSync } from "node:fs";

const pkg = JSON.parse(readFileSync("package.json", "utf8")).version;
const cargo = readFileSync("src-tauri/Cargo.toml", "utf8").match(/^\[package\][\s\S]*?^version\s*=\s*"([^"]+)"/m)?.[1];
const conf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")).version;
const tag = process.argv[2]?.replace(/^v/, "");

const problems = [];
if (cargo !== pkg) problems.push(`Cargo.toml (${cargo}) difere de package.json (${pkg})`);
if (conf !== "../package.json") problems.push(`tauri.conf.json deve usar "../package.json" como versão, encontrei "${conf}"`);
if (tag && tag !== pkg) problems.push(`tag v${tag} difere de package.json (${pkg})`);

if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`versão ${pkg} consistente`);
