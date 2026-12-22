#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "Uso: $0 <nova-versao>  (ex.: $0 0.2.0)" >&2
  exit 1
fi

VERSION="${1#v}"
if [[ ! "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Versão inválida: '$VERSION'. Use formato X.Y.Z (ex.: 0.2.0)." >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TODAY="$(date +%F)"

# Antes de mexer em qualquer arquivo: a versão não pode sair sem notas. A seção com o
# número já existe quando o script roda de novo para a mesma versão.
NOTES="$("$ROOT_DIR/scripts/changelog-section.sh" "$VERSION" 2>/dev/null)" ||
  NOTES="$("$ROOT_DIR/scripts/changelog-section.sh" Unreleased)"

node -e '
const fs = require("fs");
const path = require("path");
const root = process.argv[1];
const ver = process.argv[2];
const today = process.argv[3];
const notes = process.argv[4];

// Nada é gravado até todas as trocas darem certo: um erro não deixa a versão pela metade.
const pending = new Map();
const read = (file) => pending.get(file) ?? fs.readFileSync(path.join(root, file), "utf8");

// Troca um trecho e falha se ele não existir, para nenhum arquivo ficar para trás.
function replaceIn(file, pattern, replacement) {
  const text = read(file);
  if (!pattern.test(text)) throw new Error(`${file}: não achei onde pôr a versão.`);
  pending.set(file, text.replace(pattern, () => replacement));
}

function setJson(file, change) {
  const data = JSON.parse(read(file));
  change(data);
  pending.set(file, JSON.stringify(data, null, 2) + "\n");
}

setJson("package.json", (pkg) => (pkg.version = ver));
setJson("package-lock.json", (lock) => (lock.version = lock.packages[""].version = ver));
setJson("src-tauri/tauri.conf.json", (tauri) => (tauri.version = ver));

replaceIn("src-tauri/Cargo.toml", /^version = ".*"$/m, `version = "${ver}"`);
replaceIn(
  "src-tauri/Cargo.lock",
  /name = "cascade-files"\nversion = ".*"/,
  `name = "cascade-files"\nversion = "${ver}"`
);

// O texto do CHANGELOG sem Markdown, uma linha por item, para o AppStream.
const items = notes
  .split("\n")
  .filter((line) => line.startsWith("- "))
  .map((line) => line.slice(2).replace(/\*\*|`/g, ""))
  .map((line) => line.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;"))
  .map((line) => `          <li>${line}</li>\n`)
  .join("");
const description = items
  ? `      <description>\n        <ul>\n${items}        </ul>\n      </description>\n`
  : "";

for (const [file, release] of [
  ["packaging/flatpak/com.cascade.files.metainfo.xml", `    <release version="${ver}" date="${today}"/>\n`],
  [
    "packaging/flathub/io.github.andremporto.cascade-files.metainfo.xml",
    `    <release version="${ver}" date="${today}">\n${description}    </release>\n`,
  ],
]) {
  if (read(file).includes(`<release version="${ver}"`)) continue;
  replaceIn(file, /<releases>\n/, `<releases>\n${release}`);
}

if (fs.existsSync(path.join(root, "CHANGELOG.md")) && !read("CHANGELOG.md").includes(`## ${ver} `)) {
  replaceIn("CHANGELOG.md", /## Unreleased/, `## Unreleased\n\n## ${ver} - ${today}`);
}

for (const name of ["README.md", "README.pt-BR.md", "README.es.md", "README.zh-CN.md", "README.ru.md"]) {
  if (fs.existsSync(path.join(root, name))) {
    pending.set(name, read(name).replace(/Cascade_\d+\.\d+\.\d+_/g, `Cascade_${ver}_`));
  }
}

for (const [file, text] of pending) fs.writeFileSync(path.join(root, file), text);
' "$ROOT_DIR" "$VERSION" "$TODAY" "$NOTES"

echo "Versão atualizada para $VERSION em package.json, package-lock.json, Cargo.toml, Cargo.lock, tauri.conf.json, metainfo.xml (Flatpak e Flathub), CHANGELOG.md e READMEs."
echo ""
echo "Próximos passos:"
echo "  git diff"
echo "  git add -A && git commit -m \"release: v$VERSION\""
echo "  git tag \"v$VERSION\""
echo "  git push origin main --tags"
echo ""
echo "No Flathub, atualize depois tag e commit em packaging/flathub/io.github.andremporto.cascade-files.yml."
echo ""
echo "O GitHub Actions (.github/workflows/release.yml) vai compilar e publicar .deb, .AppImage, .flatpak e SHA256SUMS.txt automaticamente."
