// Publication de DeepScan sur GitHub (principe repris des scripts de publication de Forma.3D).
//
//   node scripts/publication.mjs verifier --version 2.0.1
//       Contrôle les droits et les nouveautés, sans rien publier.
//   node scripts/publication.mjs release --version 2.0.1 --fichier <installateur> [--fichier …]
//                                [--simulation <dossier>]
//       Met à jour le dépôt des versions : installateur, page d'accueil, historique,
//       documentation, release GitHub et wiki. Avec --simulation, écrit seulement les pages.
//   node scripts/publication.mjs wiki-sources [--publier]
//       Actualise les pages recopiées de ../wiki ; avec --publier, les envoie au wiki des sources.
//
// Le dépôt des sources n'est jamais modifié par la commande « release ».
// Prérequis : git et GitHub CLI (`gh auth login`).
import { execFileSync } from "node:child_process";
import {
  copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const SOURCE_REPOSITORY = "Postman78000/DeepScan";
export const RELEASE_REPOSITORY = "Postman78000/DeepScan-Releases";

const project = join(dirname(fileURLToPath(import.meta.url)), "..");
const workspace = join(project, "..");
const NEWS = join(project, "docs", "nouveautes.md");
const PUBLICATION = join(project, "docs", "publication");
const SOURCE_WIKI = join(workspace, "wiki");

const NEWS_TEMPLATE = `# Nouveautés de la prochaine version

<!--
Décrire ici ce qui justifie la prochaine version : une ligne par élément, commençant par
« - Évolution : » ou « - Correction : ». Le texte est publié tel quel pour les utilisateurs.
La construction refuse de publier si la liste est vide ou reprend une version déjà publiée.
Ce fichier est vidé après chaque publication.
-->
`;

// --- Outils ------------------------------------------------------------------------------

function run(command, args, options = {}) {
  return execFileSync(command, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], ...options });
}

const gh = (...args) => run("gh", args);

/** git avec l'authentification de GitHub CLI, passée à ce seul appel. */
const git = (folder, ...args) => run("git", [
  "-C", folder, "-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential",
  "-c", "core.autocrlf=false", ...args,
]);

const detail = (error) => (error.stderr || error.message).toString().trim();

/** Auteur des commits : celui du dépôt des sources. */
function author() {
  const read = (key) => run("git", ["-C", workspace, "config", key]).trim();
  try {
    return ["-c", `user.name=${read("user.name")}`, "-c", `user.email=${read("user.email")}`];
  } catch {
    throw new Error("Identité git absente : définir user.name et user.email dans le dépôt des sources.");
  }
}

function commitAndPush(folder, message, branch) {
  git(folder, "add", "--all");
  if (!git(folder, "status", "--porcelain").trim()) return false;
  git(folder, ...author(), "commit", "-q", "-m", message);
  git(folder, "push", "-q", "origin", branch ? `HEAD:${branch}` : "HEAD");
  return true;
}

// --- Nouveautés --------------------------------------------------------------------------

/** Éléments « - … », éventuellement repliés sur plusieurs lignes ; les commentaires sont ignorés. */
export function parseItems(text) {
  const items = [];
  let open = false;
  for (const line of text.replace(/^﻿/, "").replace(/<!--[\s\S]*?-->/g, "").split(/\r?\n/)) {
    if (line.startsWith("- ")) {
      items.push(line.slice(2).trim());
      open = true;
    } else if (open && /^\s+\S/.test(line)) items[items.length - 1] += ` ${line.trim()}`;
    else open = false;
  }
  return items;
}

const SECTIONS = [
  { title: "Évolutions", prefix: /^(Évolution|Evolution)\s*:\s*/i },
  { title: "Corrections", prefix: /^Correction\s*:\s*/i },
];

export function releaseNotes(items) {
  return SECTIONS.flatMap(({ title, prefix }) => {
    const own = items.filter((item) => prefix.test(item)).map((item) => `- ${item.replace(prefix, "")}`);
    return own.length ? [`### ${title}`, "", ...own, ""] : [];
  }).join("\n");
}

const comparable = (item) => SECTIONS
  .reduce((text, section) => text.replace(section.prefix, ""), item.trim())
  .replace(/’/g, "'").replace(/\s+/g, " ").toLowerCase();

/** Refuse des nouveautés vides, mal préfixées ou déjà publiées dans une autre version. */
export function assertNewItems(items, releases, tag) {
  if (!items.length) {
    throw new Error("Aucune nouveauté : décrire dans docs/nouveautes.md ce qui justifie cette version.");
  }
  const unlabelled = items.filter((item) => !SECTIONS.some((section) => section.prefix.test(item)));
  if (unlabelled.length) {
    throw new Error(`Chaque nouveauté commence par « Évolution : » ou « Correction : » :\n- ${unlabelled.join("\n- ")}`);
  }
  const published = new Map(releases.filter((r) => r.tag !== tag)
    .flatMap((r) => parseItems(r.body).map((item) => [comparable(item), r.tag])));
  const repeated = items.filter((item) => published.has(comparable(item)));
  if (repeated.length) {
    throw new Error(`Nouveautés déjà publiées :\n${repeated
      .map((item) => `- déjà dans ${published.get(comparable(item))} : ${item}`).join("\n")}`);
  }
}

function publishedReleases() {
  return JSON.parse(gh("api", `repos/${RELEASE_REPOSITORY}/releases?per_page=100`))
    .filter((release) => !release.draft)
    .map((release) => ({
      tag: release.tag_name,
      body: (release.body || "").replace(/\r/g, ""),
      date: release.published_at || release.created_at,
      files: release.assets.map((asset) => asset.name),
    }));
}

/** Notes de la version à publier : celles du fichier, ou celles déjà publiées pour une réédition. */
function notesFor(tag, releases) {
  const items = parseItems(readFileSync(NEWS, "utf8"));
  const existing = releases.find((release) => release.tag === tag);
  if (!items.length && existing) return { body: existing.body, date: existing.date, existing };
  assertNewItems(items, releases, tag);
  return { body: releaseNotes(items), date: existing?.date ?? new Date().toISOString(), existing };
}

// --- Pages du dépôt des versions ---------------------------------------------------------

const frenchDate = (date) => new Intl.DateTimeFormat("fr-FR",
  { day: "numeric", month: "long", year: "numeric", timeZone: "Europe/Paris" }).format(new Date(date));

const versionNumbers = (tag) => tag.replace(/^v/, "").split(".").map(Number);
const newestFirst = (a, b) => {
  const [x, y] = [versionNumbers(a.tag), versionNumbers(b.tag)];
  return y[0] - x[0] || y[1] - x[1] || y[2] - x[2];
};

const downloadUrl = (tag, name) => `https://github.com/${RELEASE_REPOSITORY}/releases/download/${tag}/${encodeURIComponent(name)}`;
const installers = (release) => release.files.filter((name) => /\.(exe|msi)$/i.test(name));

/** Page d'accueil : la dernière version livrée et ses nouveautés d'abord, puis la présentation. */
export function readmeText(releases, presentation) {
  const [latest, ...older] = [...releases].sort(newestFirst);
  const version = latest.tag.slice(1);
  const lines = [
    "# DeepScan",
    "",
    "**Lire, contrôler, visualiser et exporter des C-scans à ultrasons.**",
    "",
    `## ⬇️ Dernière version : ${version} — ${frenchDate(latest.date)}`,
    "",
    ...installers(latest).map((name) => `- **[Télécharger ${name}](${downloadUrl(latest.tag, name)})** `
      + (latest.files.includes(`${name}.sha256`) ? `([empreinte SHA-256](${downloadUrl(latest.tag, `${name}.sha256`)}))` : "")),
    `- [Page de la release](https://github.com/${RELEASE_REPOSITORY}/releases/tag/${latest.tag}) · [Installer](docs/Installation.md) · [Documentation](docs/Home.md)`,
    "",
    `## 🆕 Nouveautés de la version ${version}`,
    "",
    latest.body.trim(),
    "",
    older.length
      ? `Versions précédentes : voir l'[historique des versions](CHANGELOG.md).`
      : "Historique : voir [CHANGELOG.md](CHANGELOG.md).",
    "",
    presentation.trim(),
    "",
  ];
  return lines.join("\n");
}

export function changelogText(releases) {
  return ["# Historique des versions", "", ...[...releases].sort(newestFirst).flatMap((release) => [
    `## Version ${release.tag.slice(1)} — ${frenchDate(release.date)}`,
    "",
    release.body.trim(),
    "",
    ...installers(release).map((name) => `Téléchargement : [${name}](${downloadUrl(release.tag, name)})`),
    "",
  ])].join("\n");
}

/** Documentation des utilisateurs : les pages de publication et le guide utilisateur. */
function writeUserDocumentation(folder) {
  rmSync(folder, { recursive: true, force: true });
  cpSync(join(PUBLICATION, "wiki"), folder, { recursive: true });
  cpSync(join(PUBLICATION, "images"), join(folder, "images"), { recursive: true });
  copyFileSync(join(project, "docs", "guide_utilisateur.md"), join(folder, "Guide-utilisateur.md"));
}

function writeSite(folder, releases, files) {
  const presentation = readFileSync(join(PUBLICATION, "presentation.md"), "utf8");
  writeFileSync(join(folder, "README.md"), readmeText(releases, presentation));
  writeFileSync(join(folder, "CHANGELOG.md"), changelogText(releases));
  writeUserDocumentation(join(folder, "docs"));
  // Les fichiers installés doivent rester identiques à l'octet près.
  writeFileSync(join(folder, ".gitattributes"), "installateur/* binary\n");
  const target = join(folder, "installateur");
  rmSync(target, { recursive: true, force: true });
  mkdirSync(target);
  for (const file of files) copyFileSync(file, join(target, basename(file)));
}

// --- Wiki --------------------------------------------------------------------------------

/** Copie des pages vers le wiki. Un lien « (Page.md) » y devient « (Page) ». */
function publishWiki(repository, pages, message) {
  const scratch = mkdtempSync(join(tmpdir(), "deepscan-wiki-"));
  const folder = join(scratch, "wiki");
  try {
    try {
      git(scratch, "clone", "-q", `https://github.com/${repository}.wiki.git`, folder);
    } catch (error) {
      console.warn(`Wiki de ${repository} non mis à jour : ${detail(error).split("\n").pop()}`);
      console.warn("  Un dépôt privé n'a de wiki qu'avec un abonnement GitHub qui l'autorise ; il faut aussi");
      console.warn(`  créer une première page sur https://github.com/${repository}/wiki. La documentation reste`);
      console.warn("  consultable dans les fichiers du dépôt.");
      return false;
    }
    for (const entry of readdirSync(pages)) {
      const from = join(pages, entry);
      if (statSync(from).isDirectory()) cpSync(from, join(folder, entry), { recursive: true });
      else if (entry.endsWith(".md")) {
        writeFileSync(join(folder, entry), readFileSync(from, "utf8").replace(/\]\(([A-Za-z0-9À-ÿ_-]+)\.md(#[^)]*)?\)/g, "]($1$2)"));
      }
    }
    const changed = commitAndPush(folder, message);
    console.log(changed ? `Wiki de ${repository} mis à jour.` : `Wiki de ${repository} déjà à jour.`);
    return true;
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

/** Les guides ont une seule source dans docs/ ; le wiki des sources en reçoit une copie. */
function refreshSourceWiki() {
  copyFileSync(join(project, "docs", "guide_utilisateur.md"), join(SOURCE_WIKI, "Guide-utilisateur.md"));
  copyFileSync(join(project, "docs", "ajouter_un_profil.md"), join(SOURCE_WIKI, "Ajouter-un-profil.md"));
  cpSync(join(PUBLICATION, "images"), join(SOURCE_WIKI, "images"), { recursive: true });
}

// --- Commandes ---------------------------------------------------------------------------

function verify(version) {
  gh("auth", "status");
  const repository = JSON.parse(gh("api", `repos/${RELEASE_REPOSITORY}`));
  if (!repository.permissions?.push) throw new Error(`Pas de droit d'écriture sur ${RELEASE_REPOSITORY}`);
  author();
  const releases = publishedReleases();
  const tag = `v${version}`;
  const newer = releases.filter((r) => r.tag !== tag && newestFirst(r, { tag }) < 0);
  if (newer.length) throw new Error(`Une version plus récente est déjà publiée : ${newer.map((r) => r.tag).join(", ")}`);
  notesFor(tag, releases);
}

function release(version, files, simulation) {
  const tag = `v${version}`;
  if (!files.length) throw new Error("Aucun installateur à publier");
  for (const file of files) if (!existsSync(file)) throw new Error(`Fichier introuvable : ${file}`);
  verify(version);
  const releases = publishedReleases();
  const notes = notesFor(tag, releases);
  const entry = { tag, body: notes.body, date: notes.date, files: files.map((file) => basename(file)) };
  const all = [entry, ...releases.filter((r) => r.tag !== tag)];

  if (simulation) {
    const folder = resolve(simulation);
    mkdirSync(folder, { recursive: true });
    writeSite(folder, all, files);
    console.log(`Simulation écrite dans ${folder} ; rien n'a été publié.`);
    return;
  }

  const scratch = mkdtempSync(join(tmpdir(), "deepscan-release-"));
  const folder = join(scratch, "site");
  try {
    git(scratch, "clone", "-q", `https://github.com/${RELEASE_REPOSITORY}.git`, folder);
    // Un dépôt vide n'a pas encore de branche : la première est « main ».
    let branch;
    try {
      git(folder, "rev-parse", "--verify", "-q", "HEAD");
    } catch {
      git(folder, "symbolic-ref", "HEAD", "refs/heads/main");
      branch = "main";
    }
    writeSite(folder, all, files);
    commitAndPush(folder, `DeepScan ${version}`, branch);
    const head = git(folder, "rev-parse", "HEAD").trim();

    const notesFile = join(scratch, "notes.md");
    writeFileSync(notesFile, notes.body);
    const title = `DeepScan ${version}`;
    if (notes.existing) {
      gh("release", "edit", tag, "--repo", RELEASE_REPOSITORY, "--title", title, "--notes-file", notesFile);
      gh("release", "upload", tag, ...files, "--repo", RELEASE_REPOSITORY, "--clobber");
      console.log(`Release ${tag} mise à jour.`);
    } else {
      gh("release", "create", tag, ...files, "--repo", RELEASE_REPOSITORY, "--title", title,
        "--notes-file", notesFile, "--target", head, "--latest");
      console.log(`Release ${tag} créée.`);
    }
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
  // La version est livrée : le fichier des nouveautés attend la suivante.
  writeFileSync(NEWS, NEWS_TEMPLATE);
  console.log(`Dépôt des versions à jour : https://github.com/${RELEASE_REPOSITORY}`);

  const wiki = mkdtempSync(join(tmpdir(), "deepscan-pages-"));
  try {
    writeUserDocumentation(join(wiki, "docs"));
    publishWiki(RELEASE_REPOSITORY, join(wiki, "docs"), `Documentation de la version ${version}`);
  } catch (error) {
    console.warn(`Wiki non mis à jour : ${detail(error)}`);
  } finally {
    rmSync(wiki, { recursive: true, force: true });
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const [command, ...args] = process.argv.slice(2);
  const values = (name) => args.flatMap((arg, i) => (arg === name ? [args[i + 1]] : []));
  try {
    const [version] = values("--version");
    if ((command === "verifier" || command === "release") && !/^\d+\.\d+\.\d+$/.test(version ?? "")) {
      throw new Error("--version x.y.z est obligatoire");
    }
    if (command === "verifier") {
      verify(version);
      console.log(`Publication possible pour la version ${version}.`);
    } else if (command === "release") {
      release(version, values("--fichier").map((file) => resolve(file)), values("--simulation")[0]);
    } else if (command === "wiki-sources") {
      refreshSourceWiki();
      if (args.includes("--publier")) publishWiki(SOURCE_REPOSITORY, SOURCE_WIKI, "Documentation à jour");
    } else {
      throw new Error("Usage : publication.mjs verifier | release | wiki-sources (voir l'en-tête du fichier)");
    }
  } catch (error) {
    console.error(`Publication impossible : ${detail(error)}`);
    process.exit(1);
  }
}
