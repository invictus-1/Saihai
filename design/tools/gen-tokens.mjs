// Generates design/project/tokens.json (and .harness/tokens.css for local previews) from the
// palettes below. Tints and text colours are derived, then every pair is checked for contrast.
// node design/tools/gen-tokens.mjs
import { writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));

// ---------- colour maths ----------
const rgb = (h) => [0, 2, 4].map((i) => parseInt(h.slice(1 + i, 3 + i), 16));
const toHex = (c) => '#' + c.map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0')).join('');
const mix = (a, b, wa) => { const x = rgb(a), y = rgb(b); return toHex(x.map((v, i) => v * wa + y[i] * (1 - wa))); };
const lum = (h) => { const [r, g, b] = rgb(h).map((v) => v / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
// Nudge `fg` toward `toward` until it reaches `min` on every ground.
const ensure = (fg, grounds, min, toward) => { let c = fg; for (let i = 0; i < 40 && grounds.some((g) => ratio(c, g) < min); i++) c = mix(toward, c, 0.06); return c; };
// A tint of `hue` in `ground`, weakened until `ink` still reads on it.
const tint = (hue, ground, w, ink, min) => { let c = mix(hue, ground, w); for (let i = 0; i < 40 && ratio(ink, c) < min; i++) { w *= 0.9; c = mix(hue, ground, w); } return c; };
const on = (fill, dark, light) => (ratio(dark, fill) >= ratio(light, fill) ? dark : light);

// ---------- palettes ----------
// Four working themes first (the ones you leave on all day), four for fun, then two more of each.
const T = [
  { id: 'jin', name: 'Jin', dark: true,
    bg: '#121110', surface: '#191816', raised: '#24221f', sunken: '#0b0a09', line: '#302d28', ink: '#f2ecdf',
    accent: '#e6c15a', focus: '#fff1c2', graph: '#0b0a09',
    cpu: '#62b6f0', mem: '#b896f5', disk: '#6fd39a', net: '#f0915a', gpu: '#f284ae',
    heat: '#e6a03c', heatMax: '#e8553a', ok: '#6fd3c0', warn: '#f0c05a', danger: '#ff8a78', dangerFill: '#d9442c',
    kSystem: '#8fb8e8', kService: '#c9a3f0', kPackaged: '#7fd6c8', kManaged: '#e8b77a',
    scrim: 'rgba(6, 5, 4, 0.72)', shadow: '0 12px 32px rgba(0, 0, 0, 0.55)' },
  { id: 'washi', name: 'Washi', dark: false,
    bg: '#f3eee3', surface: '#faf6ec', raised: '#ffffff', sunken: '#e9e2d2', line: '#ddd4c1', ink: '#1f1b16',
    accent: '#2f4a8a', focus: '#1f1b16', graph: '#fffdf7',
    cpu: '#1f6fb5', mem: '#7a4fc0', disk: '#2f7d4f', net: '#b85a14', gpu: '#b83a6a',
    heat: '#e0a030', heatMax: '#c9361e', ok: '#136f63', warn: '#8a5a00', danger: '#b0241c', dangerFill: '#b0241c',
    kSystem: '#2a5c96', kService: '#6a3fb0', kPackaged: '#136f63', kManaged: '#8a4f12',
    scrim: 'rgba(31, 27, 22, 0.45)', shadow: '0 8px 24px rgba(31, 27, 22, 0.16)' },
  { id: 'graphite', name: 'Graphite', dark: true,
    bg: '#16181b', surface: '#1c1f23', raised: '#272b30', sunken: '#0f1113', line: '#30353b', ink: '#e9ecef',
    accent: '#57c7b8', focus: '#ffffff', graph: '#0f1113',
    cpu: '#5aa9ff', mem: '#b08cff', disk: '#63d28a', net: '#f2a65a', gpu: '#ff86b0',
    heat: '#f2c14e', heatMax: '#f2793d', ok: '#57c7b8', warn: '#f2c14e', danger: '#ff8e8e', dangerFill: '#d64545',
    kSystem: '#8ab4f8', kService: '#c3a6ff', kPackaged: '#7fd6c8', kManaged: '#f0b77a',
    scrim: 'rgba(5, 6, 8, 0.7)', shadow: '0 12px 32px rgba(0, 0, 0, 0.5)' },
  { id: 'contrast', name: 'High contrast', dark: true, aaa: true,
    bg: '#000000', surface: '#000000', raised: '#101010', sunken: '#000000', line: '#8a8a8a', ink: '#ffffff',
    accent: '#ffe600', focus: '#00e5ff', graph: '#000000',
    cpu: '#6cc7ff', mem: '#d3b3ff', disk: '#7dff9a', net: '#ffb86b', gpu: '#ff9ec4',
    heat: '#ffe600', heatMax: '#ffe600', ok: '#7df2ff', warn: '#ffe600', danger: '#ffb3a8', dangerFill: '#ff6a55',
    kSystem: '#a8d4ff', kService: '#dcc4ff', kPackaged: '#9af2e4', kManaged: '#ffd3a1',
    scrim: 'rgba(0, 0, 0, 0.85)', shadow: '0 0 0 2px rgba(255, 255, 255, 0.9)' },
  { id: 'netrunner', name: 'Netrunner', dark: true,
    bg: '#070d14', surface: '#0b1520', raised: '#13212f', sunken: '#04080d', line: '#1b3345', ink: '#dff6ff',
    accent: '#f7f36a', focus: '#ffffff', graph: '#04080d',
    cpu: '#2de2e6', mem: '#ff5fa2', disk: '#7dffb0', net: '#ff9a3c', gpu: '#b79cff',
    heat: '#2de2e6', heatMax: '#ff3d7f', ok: '#7dffd8', warn: '#f7f36a', danger: '#ff7a8a', dangerFill: '#ff3d5e',
    kSystem: '#6fc8ff', kService: '#c9a6ff', kPackaged: '#7dffd8', kManaged: '#ffb870',
    scrim: 'rgba(2, 6, 10, 0.78)', shadow: '0 0 0 1px rgba(45, 226, 230, 0.4), 0 0 20px rgba(45, 226, 230, 0.18)' },
  { id: 'synthwave', name: 'Synthwave', dark: true,
    bg: '#120a24', surface: '#1a1033', raised: '#261946', sunken: '#0b0618', line: '#37265e', ink: '#fbefff',
    accent: '#ff3ea5', focus: '#7af6ff', graph: '#0b0618',
    cpu: '#4fd8ff', mem: '#c58bff', disk: '#72f2b0', net: '#ff9a4d', gpu: '#ffe66d',
    heat: '#ff8a3d', heatMax: '#ff3ea5', ok: '#72f2e0', warn: '#ffe66d', danger: '#ff8a8a', dangerFill: '#e83a5a',
    kSystem: '#8fd0ff', kService: '#d3a8ff', kPackaged: '#72f2e0', kManaged: '#ffc078',
    scrim: 'rgba(8, 4, 18, 0.78)', shadow: '0 0 0 1px rgba(255, 62, 165, 0.4), 0 0 24px rgba(255, 62, 165, 0.22)' },
  { id: 'phosphor', name: 'Phosphor', dark: true,
    bg: '#040a05', surface: '#07120a', raised: '#0d1f12', sunken: '#020503', line: '#184023', ink: '#b8ffc4',
    accent: '#4dff7a', focus: '#eaffea', graph: '#020503',
    cpu: '#4dff7a', mem: '#d8ff5c', disk: '#5cffd6', net: '#ffc94d', gpu: '#c8d8ff',
    heat: '#4dff7a', heatMax: '#ffc94d', ok: '#5cffd6', warn: '#ffc94d', danger: '#ff9a7a', dangerFill: '#ff6a4d',
    kSystem: '#8fe8ff', kService: '#d8ff5c', kPackaged: '#5cffd6', kManaged: '#ffc94d',
    scrim: 'rgba(0, 4, 1, 0.8)', shadow: '0 0 0 1px rgba(77, 255, 122, 0.45), 0 0 18px rgba(77, 255, 122, 0.16)' },
  { id: 'beige', name: 'Beige box', dark: false,
    bg: '#cfc9b6', surface: '#ddd8c8', raised: '#eeeadd', sunken: '#fbf9f1', line: '#aaa392', ink: '#161512',
    accent: '#16307a', focus: '#161512', graph: '#050805',
    cpu: '#39ff6a', mem: '#ffe14d', disk: '#5cd6ff', net: '#ff9a4d', gpu: '#ff8ad6',
    heat: '#e8b400', heatMax: '#b3261a', ok: '#005f5f', warn: '#6e4a00', danger: '#a11a12', dangerFill: '#a11a12',
    kSystem: '#16307a', kService: '#5a2a8a', kPackaged: '#005f5f', kManaged: '#7a3d00',
    scrim: 'rgba(22, 21, 18, 0.5)', shadow: '4px 4px 0 rgba(22, 21, 18, 0.35)' },
  { id: 'yoru', name: 'Yoru', dark: true,
    bg: '#0c1020', surface: '#12172a', raised: '#1c2340', sunken: '#070a16', line: '#262e50', ink: '#e6eaf8',
    accent: '#a9b8ff', focus: '#ffffff', graph: '#070a16',
    cpu: '#6cb8ff', mem: '#c09cff', disk: '#6fe0c0', net: '#ffb070', gpu: '#ff90c0',
    heat: '#7a8cff', heatMax: '#ff8a70', ok: '#70dccc', warn: '#f0cc70', danger: '#ff9490', dangerFill: '#d84858',
    kSystem: '#90c0ff', kService: '#cca8ff', kPackaged: '#78dcd0', kManaged: '#f0bc88',
    scrim: 'rgba(4, 6, 14, 0.74)', shadow: '0 12px 32px rgba(0, 0, 0, 0.55)' },
  { id: 'matcha', name: 'Matcha', dark: true,
    bg: '#10150e', surface: '#161d14', raised: '#212b1d', sunken: '#0a0e08', line: '#2c3828', ink: '#eef2e2',
    accent: '#b4d472', focus: '#f6ffdc', graph: '#0a0e08',
    cpu: '#b4d472', mem: '#e0b878', disk: '#74d0b0', net: '#f09c68', gpu: '#d0a0e8',
    heat: '#b4c850', heatMax: '#f08848', ok: '#70d0b8', warn: '#e8c860', danger: '#ff9880', dangerFill: '#cc4a34',
    kSystem: '#98c4e0', kService: '#d0a8e8', kPackaged: '#78d4bc', kManaged: '#e4b880',
    scrim: 'rgba(5, 8, 4, 0.72)', shadow: '0 12px 32px rgba(0, 0, 0, 0.5)' },
  { id: 'sakura', name: 'Sakura', dark: false,
    bg: '#fbeaee', surface: '#fff6f7', raised: '#ffffff', sunken: '#f5dde3', line: '#efcdd6', ink: '#33161f',
    accent: '#b02a5c', focus: '#33161f', graph: '#fffafb',
    cpu: '#b8326a', mem: '#7c4cb8', disk: '#3a7a4c', net: '#b05c10', gpu: '#1c74a8',
    heat: '#f48cac', heatMax: '#b8244c', ok: '#106c60', warn: '#855400', danger: '#a81c24', dangerFill: '#a81c24',
    kSystem: '#2a5890', kService: '#6c3ca8', kPackaged: '#106c60', kManaged: '#84480c',
    scrim: 'rgba(51, 22, 31, 0.42)', shadow: '0 8px 24px rgba(120, 40, 70, 0.16)' },
  { id: 'blueprint', name: 'Blueprint', dark: true,
    bg: '#0e3a6e', surface: '#114178', raised: '#1a4f8c', sunken: '#0a2f5c', line: '#3a6ca6', ink: '#f4f9ff',
    accent: '#ffffff', focus: '#ffe27a', graph: '#0a2f5c',
    cpu: '#ffffff', mem: '#ffe27a', disk: '#8af0c8', net: '#ffb888', gpu: '#ffb0dc',
    heat: '#8cc4ff', heatMax: '#ffe27a', ok: '#98f4e0', warn: '#ffe27a', danger: '#ffc0b4', dangerFill: '#c03a30',
    kSystem: '#b4d8ff', kService: '#e0ccff', kPackaged: '#98f4e0', kManaged: '#ffd0a0',
    scrim: 'rgba(4, 20, 42, 0.7)', shadow: '0 0 0 1px rgba(244, 249, 255, 0.6)' },
];

const U = {
  bg: 'Window ground: behind the navigation rail, the command bar and empty space.',
  surface: 'Tables, panels and the lower detail pane: one step off `bg`.',
  'surface-raised': 'Column headers, hovered rows, menus, tooltips and dialogs. Never nest raised in raised.',
  'surface-sunken': 'Input wells (the filter box), switch tracks and scrollbar troughs.',
  line: 'Hairlines between rows, columns and panes. Decorative only: never the sole edge of a control.',
  'line-strong': 'Control edges (inputs, switch tracks, checkboxes, column resize grips): at least 3:1 on `bg`, `surface` and `surface-raised`.',
  ink: 'Primary text and icons on `bg`, `surface`, `surface-raised`, `surface-sunken`, `accent-soft`, `heat-1` to `heat-3`, `flash-new` and `flash-gone`.',
  'ink-muted': 'Secondary text (publisher, user, descriptions, column titles) on `bg`, `surface`, `surface-raised` and `accent-soft`.',
  'ink-faint': 'Zero values, units, disabled labels and placeholders. Still 4.5:1 on `bg`, `surface`, `surface-raised` and `surface-sunken`.',
  accent: 'The one brand fill: primary button, the Deep switch when on, the active page marker, the sort arrow. At most one large accent fill per view.',
  'accent-ink': 'Accent as text (links, the active tab label, the sorted column title) on `bg`, `surface`, `surface-raised` and `accent-soft`.',
  'accent-soft': 'Selected row, active rail item and accent chips.',
  'on-accent': 'Text and icons on an `accent` fill.',
  focus: 'Keyboard focus ring: 2px solid, 1px offset inside rows, 2px outside controls. 3:1 on every surface.',
  'graph-bg': 'The ground of every graph, sparkline, meter track and core tile. The five resource colours are only ever drawn on it.',
  'graph-grid': 'Grid lines inside graphs. Decorative.',
  'graph-ink': 'Scale and time labels drawn on `graph-bg`.',
  cpu: 'CPU series: lines, areas and meter fills on `graph-bg` (3:1). Never as text; label it with the word CPU in `ink`.',
  mem: 'Memory series on `graph-bg`. Never as text.',
  disk: 'Disk series on `graph-bg`. Never as text.',
  net: 'Network series on `graph-bg`. Never as text.',
  gpu: 'GPU series on `graph-bg`. Never as text.',
  'heat-1': 'Heat cell, light load (5 to 25% of the column scale). Text on it is `ink`.',
  'heat-2': 'Heat cell, moderate load (25 to 50%). Text on it is `ink`.',
  'heat-3': 'Heat cell, heavy load (50 to 80%). Text on it is `ink`.',
  'heat-4': 'Heat cell, saturated (80% and up) and the column-header total when a resource is nearly exhausted. Text on it is `on-heat`.',
  'on-heat': 'Text on `heat-4`.',
  ok: 'Running, signed, verified. Text on `bg`, `surface`, `surface-raised`; always with a word or icon. Leans teal so it is not told from `danger` by red against green.',
  warn: 'Not responding, unsigned, high impact. Text on `bg`, `surface`, `surface-raised`; always with a word or icon.',
  danger: 'Errors and destructive actions as text on `bg`, `surface`, `surface-raised`; always with a word or icon.',
  'danger-fill': 'The End task / End process tree confirm button only.',
  'on-danger': 'Text on `danger-fill`.',
  'flash-new': 'Deep mode: row ground for a process that just started (held 1 s, then fades). Text on it is `ink`.',
  'flash-gone': 'Deep mode: row ground for a process that just exited (held 1 s, then the row leaves). Text on it is `ink`.',
  'kind-system': 'Deep mode: tag text for Windows system processes, on `bg`, `surface`, `surface-raised`.',
  'kind-service': 'Deep mode: tag text for processes hosting services.',
  'kind-packaged': 'Deep mode: tag text for packaged (Store) apps.',
  'kind-managed': 'Deep mode: tag text for .NET processes.',
  scrim: 'Overlay behind dialogs.',
};

const build = (t) => {
  const min = t.aaa ? 7 : 4.5;
  const g3 = [t.bg, t.surface, t.raised];
  const far = t.dark ? '#ffffff' : '#000000';
  const c = {};
  c.bg = t.bg; c.surface = t.surface; c['surface-raised'] = t.raised; c['surface-sunken'] = t.sunken; c.line = t.line;
  c.ink = t.ink;
  c['accent-soft'] = tint(t.accent, t.surface, 0.2, t.ink, min);
  c['line-strong'] = ensure(mix(t.ink, t.surface, 0.36), g3, 3, t.ink);
  c['ink-muted'] = ensure(mix(t.ink, t.surface, 0.66), [...g3, c['accent-soft']], min, t.ink);
  c['ink-faint'] = ensure(mix(t.ink, t.surface, 0.5), [...g3, t.sunken, c['accent-soft']], t.aaa ? 7 : 4.5, t.ink);
  c.accent = t.accent;
  c['accent-ink'] = ensure(t.accent, [...g3, c['accent-soft']], min, far);
  c['on-accent'] = on(t.accent, mix(t.accent, '#000000', 0.12), '#ffffff');
  c.focus = t.focus;
  c['graph-bg'] = t.graph;
  const gInk = lum(t.graph) < 0.2 ? '#ffffff' : '#000000';
  c['graph-grid'] = mix(gInk, t.graph, t.aaa ? 0.34 : 0.13);
  c['graph-ink'] = ensure(mix(gInk, t.graph, 0.6), [t.graph], min, gInk);
  for (const k of ['cpu', 'mem', 'disk', 'net', 'gpu']) c[k] = ensure(t[k], [t.graph], 3, gInk);
  c['heat-1'] = tint(t.heat, t.surface, 0.16, t.ink, min);
  c['heat-2'] = tint(t.heat, t.surface, 0.32, t.ink, min);
  c['heat-3'] = tint(mix(t.heat, t.heatMax, 0.55), t.surface, 0.5, t.ink, min);
  c['heat-4'] = t.heatMax;
  c['on-heat'] = on(t.heatMax, mix(t.heatMax, '#000000', 0.1), '#ffffff');
  const g4 = [...g3, c['accent-soft']];
  for (const k of ['ok', 'warn', 'danger']) c[k] = ensure(t[k], g4, min, far);
  c['danger-fill'] = t.dangerFill;
  c['on-danger'] = on(t.dangerFill, mix(t.dangerFill, '#000000', 0.1), '#ffffff');
  c['flash-new'] = tint(t.ok, t.surface, 0.3, t.ink, min);
  c['flash-gone'] = tint(t.danger, t.surface, 0.3, t.ink, min);
  c['kind-system'] = ensure(t.kSystem, g4, min, far);
  c['kind-service'] = ensure(t.kService, g4, min, far);
  c['kind-packaged'] = ensure(t.kPackaged, g4, min, far);
  c['kind-managed'] = ensure(t.kManaged, g4, min, far);
  c.scrim = t.scrim;
  return c;
};

const built = Object.fromEntries(T.map((t) => [t.id, build(t)]));

// ---------- checks ----------
let fails = 0;
const need = (t, f, g, min) => { const r = ratio(built[t][f], built[t][g]); if (r < min) { fails++; console.log(`FAIL ${t}: ${f} on ${g} = ${r.toFixed(2)} (< ${min})`); } };
for (const t of T) {
  const m = t.aaa ? 7 : 4.5, id = t.id;
  for (const g of ['bg', 'surface', 'surface-raised', 'accent-soft']) {
    for (const f of ['ink', 'ink-muted', 'ink-faint', 'accent-ink', 'ok', 'warn', 'danger', 'kind-system', 'kind-service', 'kind-packaged', 'kind-managed']) need(id, f, g, m);
    if (g !== 'accent-soft') { need(id, 'line-strong', g, 3); need(id, 'focus', g, 3); }
  }
  for (const g of ['surface-sunken', 'accent-soft', 'heat-1', 'heat-2', 'heat-3', 'flash-new', 'flash-gone']) need(id, 'ink', g, m);
  need(id, 'ink-muted', 'accent-soft', m); need(id, 'accent-ink', 'accent-soft', m); need(id, 'ink-faint', 'surface-sunken', 4.5);
  need(id, 'on-accent', 'accent', m > 4.5 ? 7 : 4.5); need(id, 'on-heat', 'heat-4', 4.5); need(id, 'on-danger', 'danger-fill', 4.5);
  need(id, 'graph-ink', 'graph-bg', m);
  for (const s of ['cpu', 'mem', 'disk', 'net', 'gpu']) need(id, s, 'graph-bg', 3);
  need(id, 'accent', 'surface', 3); need(id, 'accent', 'bg', 3);
}
console.log(fails ? `${fails} failing pairs` : 'all pairs pass');

// ---------- write ----------
const themes = T.map(({ id, name }) => ({ id, name }));
const colorTokens = Object.keys(U).map((name) => ({ name, value: Object.fromEntries(T.map((t) => [t.id, built[t.id][name]])), usage: U[name] }));

const tokens = {
  name: 'Saihai',
  version: 1,
  color: {
    note: 'Twelve themes, one token set. Six to work in (Jin, Washi, Graphite, High contrast, Yoru, Matcha) and six for fun (Netrunner, Synthwave, Phosphor, Beige box, Sakura, Blueprint).',
    themes,
    tokens: colorTokens,
  },
  type: {
    fonts: [],
    families: {
      sans: '"IBM Plex Sans", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif',
      mono: '"IBM Plex Mono", "Cascadia Mono", Consolas, monospace',
      display: '"Shippori Mincho B1", "Yu Mincho", "IBM Plex Sans", serif',
      tech: '"Chakra Petch", "IBM Plex Sans", "Segoe UI", system-ui, sans-serif',
      retro: '"Audiowide", "IBM Plex Sans", system-ui, sans-serif',
      term: '"VT323", "IBM Plex Mono", Consolas, monospace',
    },
    groups: [
      { name: 'Display', family: 'display', styles: [
        { name: 'display', fontSize: '28px', lineHeight: '32px', fontWeight: 700, sample: '采配 Saihai', usage: 'The wordmark, the About page and first-run. Never inside tables. Each theme may swap the face (see Themes).' },
        { name: 'page-title', fontSize: '18px', lineHeight: '24px', fontWeight: 600, sample: 'Processes', usage: 'The page name in the command bar. One per window.' },
      ] },
      { name: 'Interface', family: 'sans', styles: [
        { name: 'title', fontSize: '15px', lineHeight: '20px', fontWeight: 600, sample: 'End process tree?', usage: 'Dialog titles, the resource name above a graph, detail-pane headings.' },
        { name: 'body', fontSize: '13px', lineHeight: '18px', fontWeight: 400, sample: 'Desktop Window Manager', usage: 'Default UI text: process names, menu items, settings.' },
        { name: 'body-strong', fontSize: '13px', lineHeight: '18px', fontWeight: 600, sample: 'Katsudō', usage: 'App names in the Apps group, selected tab, emphasised values.' },
        { name: 'caption', fontSize: '12px', lineHeight: '16px', fontWeight: 400, sample: 'Background process · 3 services', usage: 'Second lines, tag text, hints, tooltips.' },
        { name: 'overline', fontSize: '11px', lineHeight: '14px', fontWeight: 600, letterSpacing: '0.06em', sample: 'APPS (6)', usage: 'Column titles and group labels, set in capitals.' },
      ] },
      { name: 'Numerals', family: 'mono', styles: [
        { name: 'num', fontSize: '12px', lineHeight: '16px', fontWeight: 400, sample: '1,284.6 MB', usage: 'Every number in a table cell. Tabular, right-aligned, so digits never jitter between updates.' },
        { name: 'num-strong', fontSize: '12px', lineHeight: '16px', fontWeight: 600, sample: '37%', usage: 'Column-header totals and the selected row.' },
        { name: 'num-l', fontSize: '20px', lineHeight: '24px', fontWeight: 500, sample: '4.21 GHz', usage: 'Stat values under a graph.' },
        { name: 'num-xl', fontSize: '34px', lineHeight: '38px', fontWeight: 500, letterSpacing: '-0.02em', sample: '37%', usage: 'The one headline figure of a performance page.' },
        { name: 'code', fontSize: '12px', lineHeight: '18px', fontWeight: 400, sample: '"C:\\Program Files\\Tenki\\tenki.exe" --tray', usage: 'Command lines, paths, handle names, addresses, environment values.' },
      ] },
    ],
  },
  spacing: { tokens: [
    { name: 'space-0.5', value: '2px', usage: 'Gap between a heat cell and its neighbour; tag inner gap.' },
    { name: 'space-1', value: '4px', usage: 'Icon-to-label gap, tag padding.' },
    { name: 'space-2', value: '8px', usage: 'Cell side padding, gaps inside control groups.' },
    { name: 'space-3', value: '12px', usage: 'Button side padding, command bar gaps, tree indent per level is 16px (see `indent`).' },
    { name: 'space-4', value: '16px', usage: 'Panel padding, gap between a graph and its stats.' },
    { name: 'space-5', value: '24px', usage: 'Page padding on Performance and Settings.' },
    { name: 'space-6', value: '32px', usage: 'Space between page sections.' },
  ] },
  radius: { tokens: [
    { name: 'radius-xs', value: '2px', usage: 'Heat cells, tags, core tiles, checkboxes.' },
    { name: 'radius-sm', value: '4px', usage: 'Buttons, inputs, rail items, hovered rows.' },
    { name: 'radius-md', value: '6px', usage: 'Menus, tooltips, graph wells, panels.' },
    { name: 'radius-lg', value: '10px', usage: 'Dialogs.' },
    { name: 'radius-pill', value: '999px', usage: 'Switch tracks and thumbs only.' },
  ] },
  size: { note: 'Fixed sizes keep every list virtualizable and the layout still while numbers change.', tokens: [
    { name: 'row-h', value: '28px', usage: 'Table row height at Regular density.' },
    { name: 'row-h-compact', value: '22px', usage: 'Compact density, the default in Deep mode.' },
    { name: 'row-h-cozy', value: '34px', usage: 'Cozy density, for touch.' },
    { name: 'header-h', value: '30px', usage: 'Column header row; 44px when it shows totals.' },
    { name: 'titlebar-h', value: '36px', usage: 'Custom title bar.' },
    { name: 'commandbar-h', value: '44px', usage: 'Command bar under the title bar.' },
    { name: 'statusbar-h', value: '24px', usage: 'Status bar at the window foot.' },
    { name: 'rail-w', value: '48px', usage: 'Navigation rail, icons only.' },
    { name: 'rail-w-open', value: '208px', usage: 'Navigation rail with labels.' },
    { name: 'indent', value: '16px', usage: 'One level of the process tree.' },
    { name: 'hit-min', value: '24px', usage: 'Smallest click target for a mouse; 32px at Cozy density.' },
  ] },
  shadow: { tokens: [
    { name: 'shadow-pop', value: Object.fromEntries(T.map((t) => [t.id, t.shadow])), usage: 'Menus, tooltips and dialogs only. Panes separate by surface step and hairline, not shadow.' },
  ] },
};
writeFileSync(join(here, '..', 'project', 'tokens.json'), JSON.stringify(tokens, null, 2) + '\n');

// ---------- local preview stylesheet (same layout the page compiles) ----------
const esc = (n) => n.replace(/\./g, '\\.');
let css = '/* local harness copy; the page generates the real one from tokens.json */\n';
T.forEach((t, i) => {
  const sel = i === 0 ? ':root, [data-theme="' + t.id + '"]' : '[data-theme="' + t.id + '"]';
  css += sel + ' {\n' + Object.keys(U).map((k) => `  --${k}: ${built[t.id][k]};`).join('\n') + `\n  --shadow-pop: ${t.shadow};\n}\n`;
});
css += ':root {\n';
for (const fam of ['spacing', 'radius', 'size']) for (const k of tokens[fam].tokens) css += `  --${esc(k.name)}: ${k.value};\n`;
for (const [k, v] of Object.entries(tokens.type.families)) css += `  --font-${k}: ${v};\n`;
css += '}\n';
for (const g of tokens.type.groups) for (const s of g.styles) css += `.${s.name} { font-family: var(--font-${g.family}); font-size: ${s.fontSize}; line-height: ${s.lineHeight}; font-weight: ${s.fontWeight};${s.letterSpacing ? ` letter-spacing: ${s.letterSpacing};` : ''} }\n`;
mkdirSync(join(here, '..', '.harness'), { recursive: true });
writeFileSync(join(here, '..', '.harness', 'tokens.css'), css);
