import { readFileSync } from "node:fs";

const PLATFORMS = [
  "windows-x86_64",
  "windows-x86_64-nsis",
  "darwin-x86_64",
  "darwin-aarch64",
  "linux-x86_64",
  "linux-x86_64-appimage",
  "linux-x86_64-deb",
];
const INSTALLERS = ["ConfereAi-setup.exe", "ConfereAi-macos.dmg", "ConfereAi-linux.AppImage", "ConfereAi-linux.deb"];

const [latestFile, assetsFile, tag] = process.argv.slice(2);
const latest = JSON.parse(readFileSync(latestFile, "utf8"));
const assets = readFileSync(assetsFile, "utf8").split(/\r?\n/);

const problems = [];
if (`v${latest.version}` !== tag) problems.push(`latest.json é da versão ${latest.version}, esperava ${tag}`);
for (const name of PLATFORMS) {
  const entry = latest.platforms?.[name];
  if (!entry?.url || !entry?.signature) problems.push(`latest.json sem ${name}`);
}
for (const name of INSTALLERS) if (!assets.includes(name)) problems.push(`release sem ${name}`);

if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`release ${tag} completa`);
