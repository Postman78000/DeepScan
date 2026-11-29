// Numéro de version de DeepScan, déclaré dans plusieurs fichiers qui doivent concorder.
//
//   node scripts/version.mjs lire
//   node scripts/version.mjs suivante correctif|mineure|majeure
//   node scripts/version.mjs appliquer 2.1.0
//   node scripts/version.mjs fichiers
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const CRATES = ["deepscan-core", "deepscan-cli", "deepscan-desktop"];
const FORMAT = /^\d+\.\d+\.\d+$/;

/** Chaque règle capture ce qui précède la version et la version ; `count` = occurrences attendues. */
const FILES = [
  { path: "Cargo.toml", rules: [{ pattern: /(\[workspace\.package\][^[]*?\nversion\s*=\s*")([^"]+)/g, count: 1 }] },
  { path: "src-tauri/tauri.conf.json", rules: [{ pattern: /(\n {2}"version":\s*")([^"]+)/g, count: 1 }] },
  { path: "package.json", rules: [{ pattern: /(\n {2}"version":\s*")([^"]+)/g, count: 1 }] },
  {
    path: "package-lock.json",
    rules: [
      { pattern: /^(\{\r?\n {2}"name": "deepscan",\r?\n {2}"version": ")([^"]+)/g, count: 1 },
      { pattern: /("": \{\r?\n {6}"name": "deepscan",\r?\n {6}"version": ")([^"]+)/g, count: 1 },
    ],
  },
  {
    path: "Cargo.lock",
    rules: CRATES.map((name) => ({ pattern: new RegExp(`(name = "${name}"\\r?\\nversion = ")([^"]+)`, "g"), count: 1 })),
  },
];

export const versionFiles = FILES.map((file) => file.path);

/** Version commune ; échoue si les déclarations diffèrent. */
export function readVersion() {
  const found = [];
  for (const file of FILES) {
    const text = readFileSync(join(root, file.path), "utf8");
    for (const rule of file.rules) {
      const matches = [...text.matchAll(rule.pattern)];
      if (matches.length !== rule.count) {
        throw new Error(`${file.path} : déclaration de version introuvable ou ambiguë`);
      }
      found.push(...matches.map((match) => ({ path: file.path, version: match[2] })));
    }
  }
  if (new Set(found.map((f) => f.version)).size !== 1) {
    throw new Error(`Versions différentes : ${found.map((f) => `${f.path} ${f.version}`).join(", ")}`);
  }
  return found[0].version;
}

export function nextVersion(version, level) {
  if (!FORMAT.test(version)) throw new Error(`Version illisible : ${version}`);
  const [major, minor, patch] = version.split(".").map(Number);
  if (level === "majeure") return `${major + 1}.0.0`;
  if (level === "mineure") return `${major}.${minor + 1}.0`;
  if (level === "correctif") return `${major}.${minor}.${patch + 1}`;
  throw new Error(`Niveau inconnu : ${level}`);
}

export function applyVersion(version) {
  if (!FORMAT.test(version)) throw new Error(`Version illisible : ${version}`);
  readVersion(); // refuse d'écrire sur un état incohérent
  for (const file of FILES) {
    const path = join(root, file.path);
    let text = readFileSync(path, "utf8");
    for (const rule of file.rules) text = text.replace(rule.pattern, (_, before) => before + version);
    writeFileSync(path, text, "utf8");
  }
  if (readVersion() !== version) throw new Error("La version n'a pas été appliquée partout");
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const [command, argument] = process.argv.slice(2);
  try {
    if (command === "lire") console.log(readVersion());
    else if (command === "suivante") console.log(nextVersion(readVersion(), argument));
    else if (command === "appliquer") applyVersion(argument);
    else if (command === "fichiers") console.log(versionFiles.join("\n"));
    else throw new Error("Usage : version.mjs lire | suivante <niveau> | appliquer <x.y.z> | fichiers");
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}
