// Builds every app icon from scripts/icon-template.svg:  npm run icons
//
//  - src-tauri/icons/themes/<theme>/   icon.svg, 64x64.png (tray), 256x256.png (windows): one folder per theme in
//                                      THEMES (settings.rs). The app embeds these and switches them when the theme changes.
//  - src-tauri/icons/                  icon.svg, icon.png, 32x32.png, 128x128.png, 128x128@2x.png, icon.ico, icon.icns:
//                                      the default theme. These are the icons of the .exe and the installer, which Windows
//                                      reads from the file, so they cannot follow the theme.
//
// Adding a theme: add its color to THEMES in settings.rs and to ICONS in app_icon.rs, then run this script.
// The PNG/ICO/ICNS files come from `tauri icon` (already a dev dependency), so there is nothing else to install.

import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const iconsDir = join(root, 'src-tauri', 'icons');
const tauriCli = createRequire(import.meta.url).resolve('@tauri-apps/cli/tauri.js');

// ---------- themes: read from settings.rs so there is one list only ----------
const settings = readFileSync(join(root, 'src-tauri', 'src', 'settings.rs'), 'utf8');
const block = settings.match(/pub const THEMES[^=]*=\s*\[([\s\S]*?)\];/);
const themes = [...(block?.[1] ?? '').matchAll(/\(\s*"(\w+)"\s*,\s*"(#[0-9a-fA-F]{6})"\s*\)/g)].map((m) => ({
  name: m[1],
  accent: m[2].toLowerCase(),
}));
const defaultName = settings.match(/pub const DEFAULT_THEME: &str = "(\w+)"/)?.[1];
if (themes.length === 0 || !themes.some((t) => t.name === defaultName)) {
  throw new Error('Could not read THEMES / DEFAULT_THEME from src-tauri/src/settings.rs');
}

// ---------- build ----------
const template = readFileSync(join(here, 'icon-template.svg'), 'utf8');
const work = mkdtempSync(join(tmpdir(), 'kyoku-icons-'));

function render(theme) {
  const svg = template.replaceAll('{{ACCENT}}', theme.accent);
  const svgPath = join(work, `${theme.name}.svg`);
  const out = join(work, theme.name);
  writeFileSync(svgPath, svg);
  execFileSync(process.execPath, [tauriCli, 'icon', svgPath, '-o', out], { stdio: 'ignore' });
  return { svg, out };
}

try {
  for (const theme of themes) {
    const { svg, out } = render(theme);
    const dir = join(iconsDir, 'themes', theme.name);
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, 'icon.svg'), svg);
    copyFileSync(join(out, '64x64.png'), join(dir, '64x64.png'));
    copyFileSync(join(out, '128x128@2x.png'), join(dir, '256x256.png')); // tauri names its 256 px file "128x128@2x"

    if (theme.name === defaultName) {
      writeFileSync(join(iconsDir, 'icon.svg'), svg);
      for (const file of ['icon.png', '32x32.png', '128x128.png', '128x128@2x.png', 'icon.ico', 'icon.icns']) {
        copyFileSync(join(out, file), join(iconsDir, file));
      }
    }
    console.log(
      `${theme.name.padEnd(8)} ${theme.accent}${theme.name === defaultName ? '  (default: bundle icons)' : ''}`,
    );
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
