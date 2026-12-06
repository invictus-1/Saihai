/* @ds-bundle: {"format":4,"namespace":"Saihai","components":[{"name":"Logo"},{"name":"Icon"},{"name":"Button"},{"name":"IconButton"},{"name":"Toggle"},{"name":"DeepSwitch"},{"name":"Checkbox"},{"name":"Segmented"},{"name":"Tabs"},{"name":"SearchField"},{"name":"Kbd"},{"name":"Tag"},{"name":"Meter"},{"name":"HeatCell"},{"name":"Sparkline"},{"name":"Graph"},{"name":"CoreGrid"},{"name":"PerfCard"},{"name":"StatGrid"},{"name":"ProcessTable"},{"name":"DataTable"},{"name":"PropertyList"},{"name":"DetailPane"},{"name":"TitleBar"},{"name":"NavRail"},{"name":"CommandBar"},{"name":"StatusBar"},{"name":"Menu"},{"name":"Dialog"},{"name":"Tip"},{"name":"ThemePicker"},{"name":"TrayMeter"},{"name":"Installer"},{"name":"App"}]} */
(function () {
  'use strict';
  var React = window.React;
  var h = React.createElement;
  var useState = React.useState, useEffect = React.useEffect, useMemo = React.useMemo, useRef = React.useRef;

  function cx() { var o = []; for (var i = 0; i < arguments.length; i++) if (arguments[i]) o.push(arguments[i]); return o.join(' '); }
  function fmt(n, d) { return Number(n).toLocaleString('en-US', { minimumFractionDigits: d || 0, maximumFractionDigits: d || 0 }); }
  function clamp(v, a, b) { return Math.max(a, Math.min(b, v)); }
  // Load share (0..100 of the column scale) to a heat step. 0 = no fill.
  function heatLevel(p) { return p >= 80 ? 4 : p >= 50 ? 3 : p >= 25 ? 2 : p >= 5 ? 1 : 0; }
  function noise(i, t) { var x = Math.sin(i * 12.9898 + t * 78.233) * 43758.5453; return x - Math.floor(x); }

  // ---------- icons: 24 grid, 1.75 stroke, round joins ----------
  var ICONS = {
    processes: 'M3 5h18v14H3zM3 10h18M9 10v9', performance: 'M3 12h4l2.5-6 4 12 2.5-6H21', history: 'M3 12a9 9 0 1 0 3-6.7M3 4v5h5M12 7v5l3 2',
    startup: 'M12 3v9M6.3 6.3a8 8 0 1 0 11.4 0', users: 'M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21v-1a6 6 0 0 1 6-6h2a6 6 0 0 1 6 6v1M16 3.5a4 4 0 0 1 0 7M22 21v-1a6 6 0 0 0-4-5.6',
    details: 'M4 6h2M10 6h10M4 12h2M10 12h10M4 18h2M10 18h10', services: 'M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3M4.9 19.1 7 17M17 7l2.1-2.1',
    settings: 'M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4', search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4', close: 'M6 6l12 12M18 6 6 18', min: 'M5 12h14', max: 'M5 5h14v14H5z',
    'chevron-right': 'M9 6l6 6-6 6', 'chevron-down': 'M6 9l6 6 6-6', 'chevron-up': 'M6 15l6-6 6 6', plus: 'M12 5v14M5 12h14',
    run: 'M4 5h16v14H4zM7.5 10l3 2.5-3 2.5M13 15h4', end: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9 9l6 6M15 9l-6 6',
    eco: 'M5 19c0-8 5-13 15-14 0 9-4 15-12 15-1.5 0-3-.4-3-1zM5 19c3-5 6-8 10-10', deep: 'M12 3 3 8l9 5 9-5zM3 12l9 5 9-5M3 16l9 5 9-5',
    pause: 'M8 5v14M16 5v14', play: 'M7 5v14l12-7z', refresh: 'M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7', more: 'M5 12h.01M12 12h.01M19 12h.01',
    copy: 'M9 9h11v11H9zM5 15H4V4h11v1', folder: 'M3 6h6l2 2h10v11H3z', shield: 'M12 3l8 3v6c0 4.5-3.2 7.8-8 9-4.8-1.2-8-4.5-8-9V6z',
    'shield-check': 'M12 3l8 3v6c0 4.5-3.2 7.8-8 9-4.8-1.2-8-4.5-8-9V6zM9 12l2 2 4-4', warn: 'M12 3 2 20h20zM12 10v5M12 17.5v.5', info: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v6M12 7.5v.5',
    cpu: 'M7 7h10v10H7zM10 2v3M14 2v3M10 19v3M14 19v3M2 10h3M2 14h3M19 10h3M19 14h3', memory: 'M3 7h18v9H3zM7 16v3M12 16v3M17 16v3M7 10v3M11 10v3M15 10v3',
    disk: 'M4 5h16v14H4zM4 14h16M8 16.5h3', network: 'M9 3h6v5H9zM3 16h6v5H3zM15 16h6v5h-6zM12 8v4M6 16v-4h12v4',
    gpu: 'M3 7h16v10H3zM19 10h2M19 14h2M8.5 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5zM14 10v4', thread: 'M8 3c6 3-6 6 0 9s-6 6 0 9M16 3c6 3-6 6 0 9s-6 6 0 9',
    handle: 'M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM11 12.5 20 4M16 8l3 3', module: 'M12 3 4 7.5v9L12 21l8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9',
    tree: 'M5 4v13h6M5 9h6M14 7h6v4h-6zM14 15h6v4h-6z', suspend: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM10 9v6M14 9v6', dump: 'M12 3v12M7 10l5 5 5-5M4 20h16',
    open: 'M14 4h6v6M20 4l-9 9M18 14v6H4V6h6', palette: 'M12 3a9 9 0 0 0 0 18c1.7 0 2-1 2-2s-.5-2 1-2h2a4 4 0 0 0 4-4c0-5-4-8-9-8zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01',
    target: 'M12 5a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM12 2v6M12 16v6M2 12h6M16 12h6', check: 'M5 12.5l4.5 4.5L19 7', lock: 'M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3',
    pin: 'M9 3h6l-1 6 3 3H7l3-3zM12 12v9', globe: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18', window: 'M3 5h18v14H3zM3 9h18'
  };
  function Icon(p) {
    var d = ICONS[p.name] || ICONS.info, s = p.size || 16;
    return h('svg', { className: cx('sh-icon', p.className), width: s, height: s, viewBox: '0 0 24 24', fill: p.name === 'play' ? 'currentColor' : 'none', stroke: 'currentColor', strokeWidth: p.name === 'more' ? 2.6 : 1.75, strokeLinecap: 'round', strokeLinejoin: 'round', role: p.label ? 'img' : undefined, 'aria-label': p.label, 'aria-hidden': p.label ? undefined : true },
      h('path', { d: d }));
  }

  // ---------- logo: the saihai, a commander's baton; its paper tassel hangs as a bar chart ----------
  function Mark(p) {
    var s = p.size || 24;
    return h('svg', { className: 'sh-mark', width: s, height: s, viewBox: '0 0 32 32', role: 'img', 'aria-label': 'Saihai' },
      h('path', { className: 'sh-mark-stick', d: 'M5 28 14.5 8.5', fill: 'none', strokeWidth: 3, strokeLinecap: 'round' }),
      h('circle', { className: 'sh-mark-fill', cx: 14.8, cy: 7.2, r: 2.6 }),
      h('rect', { className: 'sh-mark-fill', x: 17, y: 6, width: 2.6, height: 17, rx: 0.6 }),
      h('rect', { className: 'sh-mark-fill', x: 20.8, y: 6, width: 2.6, height: 11, rx: 0.6 }),
      h('rect', { className: 'sh-mark-fill', x: 24.6, y: 6, width: 2.6, height: 21, rx: 0.6 }),
      h('rect', { className: 'sh-mark-fill', x: 28.4, y: 6, width: 2.6, height: 8, rx: 0.6 }));
  }
  function Logo(p) {
    var variant = p.variant || 'lockup', s = p.size || 24;
    if (variant === 'kanji') return h('span', { className: cx('sh-logo is-kanji', p.mono && 'is-mono'), role: 'img', 'aria-label': 'Saihai' }, h('span', { className: 'sh-logo-kanji', 'aria-hidden': true, style: { fontSize: s } }, '采配'));
    if (variant === 'mark') return h('span', { className: cx('sh-logo', p.mono && 'is-mono') }, h(Mark, { size: s }));
    return h('span', { className: cx('sh-logo', p.mono && 'is-mono') }, h(Mark, { size: s }),
      h('span', { className: 'sh-logo-kanji', style: { fontSize: Math.round(s * 0.82) } }, '采配'),
      variant === 'lockup' && h('span', { className: 'sh-logo-name', style: { fontSize: Math.round(s * 0.54) } }, 'Saihai'));
  }

  // ---------- controls ----------
  function Button(p) {
    var variant = p.variant || 'secondary';
    return h('button', { type: 'button', className: cx('sh-btn', 'sh-btn-' + variant, p.size === 'sm' && 'sh-btn-sm', p.className), disabled: p.disabled, onClick: p.onClick, title: p.title },
      p.icon && h(Icon, { name: p.icon, size: p.size === 'sm' ? 14 : 16 }), p.children && h('span', null, p.children), p.kbd && h('span', { className: 'sh-btn-kbd' }, p.kbd));
  }
  function IconButton(p) {
    return h('button', { type: 'button', className: cx('sh-iconbtn', p.active && 'is-active', p.tone === 'danger' && 'is-danger', p.size === 'sm' && 'sh-iconbtn-sm', p.className), 'aria-label': p.label, title: p.label, 'aria-pressed': p.active == null ? undefined : !!p.active, disabled: p.disabled, onClick: p.onClick },
      h(Icon, { name: p.icon, size: p.size === 'sm' ? 14 : 16 }));
  }
  function Toggle(p) {
    return h('label', { className: cx('sh-toggle', p.disabled && 'is-disabled') },
      h('span', { className: 'sh-toggle-text' }, h('span', { className: 'body' }, p.label), p.description && h('span', { className: 'caption sh-muted' }, p.description)),
      h('button', { type: 'button', role: 'switch', 'aria-checked': !!p.checked, 'aria-label': p.label, disabled: p.disabled, className: cx('sh-switch', p.checked && 'is-on'), onClick: function () { p.onChange && p.onChange(!p.checked); } }, h('span', { className: 'sh-switch-thumb' })));
  }
  // The signature control: Standard <-> Deep.
  function DeepSwitch(p) {
    return h('button', { type: 'button', role: 'switch', 'aria-checked': !!p.checked, className: cx('sh-deep', p.checked && 'is-on'), title: 'Deep mode (Ctrl+D)', onClick: function () { p.onChange && p.onChange(!p.checked); } },
      h(Icon, { name: 'deep', size: 16 }), h('span', { className: 'sh-deep-label' }, 'Deep'), h('span', { className: 'sh-deep-state' }, p.checked ? 'On' : 'Off'));
  }
  function Checkbox(p) {
    return h('label', { className: cx('sh-check', p.disabled && 'is-disabled') },
      h('input', { type: 'checkbox', checked: !!p.checked, disabled: p.disabled, onChange: function (e) { p.onChange && p.onChange(e.target.checked); } }),
      h('span', { className: 'sh-check-box' }, p.checked && h(Icon, { name: 'check', size: 12 })), h('span', { className: 'body' }, p.label));
  }
  function Segmented(p) {
    return h('div', { className: 'sh-seg', role: 'radiogroup', 'aria-label': p.label }, p.options.map(function (o) {
      return h('button', { key: o.value, type: 'button', role: 'radio', 'aria-checked': p.value === o.value, className: cx('sh-seg-item', p.value === o.value && 'is-on'), onClick: function () { p.onChange && p.onChange(o.value); } }, o.icon && h(Icon, { name: o.icon, size: 14 }), o.label);
    }));
  }
  function Tabs(p) {
    return h('div', { className: 'sh-tabs', role: 'tablist', 'aria-label': p.label }, p.tabs.map(function (t) {
      return h('button', { key: t.id, type: 'button', role: 'tab', 'aria-selected': p.value === t.id, className: cx('sh-tab', p.value === t.id && 'is-on'), onClick: function () { p.onChange && p.onChange(t.id); } }, t.icon && h(Icon, { name: t.icon, size: 14 }), t.label, t.count != null && h('span', { className: 'sh-tab-count' }, t.count));
    }));
  }
  function SearchField(p) {
    return h('label', { className: cx('sh-search', p.className) }, h(Icon, { name: 'search', size: 14 }),
      h('input', { type: 'text', value: p.value || '', placeholder: p.placeholder || 'Filter by name, PID or publisher', 'aria-label': p.label || 'Filter', onChange: function (e) { p.onChange && p.onChange(e.target.value); } }),
      p.value ? h('button', { type: 'button', className: 'sh-search-clear', 'aria-label': 'Clear filter', onClick: function () { p.onChange && p.onChange(''); } }, h(Icon, { name: 'close', size: 12 })) : h(Kbd, null, p.kbd || 'Ctrl+F'));
  }
  function Kbd(p) { return h('kbd', { className: 'sh-kbd' }, p.children); }

  var TAGS = {
    eco: { icon: 'eco', text: 'Efficiency', tone: 'ok' }, suspended: { icon: 'suspend', text: 'Suspended', tone: 'muted' }, hung: { icon: 'warn', text: 'Not responding', tone: 'warn' },
    elevated: { icon: 'shield', text: 'Elevated', tone: 'accent' }, signed: { icon: 'shield-check', text: 'Verified', tone: 'ok' }, unsigned: { icon: 'warn', text: 'Unsigned', tone: 'warn' },
    system: { text: 'SYS', tone: 'kind-system' }, service: { text: 'SVC', tone: 'kind-service' }, packaged: { text: 'APPX', tone: 'kind-packaged' }, managed: { text: '.NET', tone: 'kind-managed' },
    running: { icon: 'check', text: 'Running', tone: 'ok' }, stopped: { text: 'Stopped', tone: 'muted' }, enabled: { icon: 'check', text: 'Enabled', tone: 'ok' }, disabled: { text: 'Disabled', tone: 'muted' },
    danger: { icon: 'warn', text: 'Error', tone: 'danger' }
  };
  function Tag(p) {
    var t = TAGS[p.kind] || {}, tone = p.tone || t.tone || 'muted', icon = p.icon || t.icon;
    return h('span', { className: cx('sh-tag', 'sh-tag-' + tone, p.solid && 'is-solid'), title: p.title }, icon && h(Icon, { name: icon, size: 12 }), h('span', null, p.children || t.text));
  }

  // ---------- data marks ----------
  function Meter(p) {
    var v = clamp(p.value || 0, 0, 100);
    return h('div', { className: cx('sh-meter', 'sh-tone-' + (p.tone || 'cpu')), role: 'meter', 'aria-valuenow': Math.round(v), 'aria-valuemin': 0, 'aria-valuemax': 100, 'aria-label': p.label },
      p.label && h('span', { className: 'sh-meter-label caption' }, p.label),
      h('span', { className: 'sh-meter-track' }, h('span', { className: 'sh-meter-fill', style: { width: v + '%' } })),
      p.showValue !== false && h('span', { className: 'sh-meter-value num' }, p.text || fmt(v, 0) + '%'));
  }
  function HeatCell(p) {
    var lvl = p.level != null ? p.level : heatLevel(p.share != null ? p.share : p.value);
    var zero = !p.value;
    return h('span', { className: cx('sh-heat', 'sh-heat-' + lvl, zero && 'is-zero', p.heat === false && 'is-flat') }, h('span', { className: 'num' }, zero && p.blankZero ? '' : fmt(p.value, p.dec == null ? 1 : p.dec)), p.unit && !(zero && p.blankZero) && h('span', { className: 'sh-heat-unit' }, p.unit));
  }
  function line(data, max, W, H) {
    var n = data.length, o = '';
    for (var i = 0; i < n; i++) { var x = n < 2 ? W : (i / (n - 1)) * W, y = H - clamp(data[i] / max, 0, 1) * (H - 2) - 1; o += (i ? 'L' : 'M') + x.toFixed(1) + ' ' + y.toFixed(1); }
    return o;
  }
  function Sparkline(p) {
    var W = 100, H = 32, max = p.max || 100, d = line(p.data || [], max, W, H);
    return h('svg', { className: cx('sh-spark', 'sh-tone-' + (p.tone || 'cpu')), viewBox: '0 0 ' + W + ' ' + H, preserveAspectRatio: 'none', width: p.width || 56, height: p.height || 28, 'aria-hidden': true },
      h('path', { className: 'sh-series-area', d: d + 'L' + W + ' ' + H + 'L0 ' + H + 'Z' }), h('path', { className: 'sh-series-line', d: d }));
  }
  function Graph(p) {
    var W = 600, H = 200, max = p.max || 100, gx = p.gridX || 12, gy = p.gridY || 4, grid = [], i;
    for (i = 1; i < gx; i++) grid.push(h('path', { key: 'x' + i, d: 'M' + (W * i / gx) + ' 0V' + H }));
    for (i = 1; i < gy; i++) grid.push(h('path', { key: 'y' + i, d: 'M0 ' + (H * i / gy) + 'H' + W }));
    return h('figure', { className: 'sh-graph', style: { height: p.height || 200 }, role: 'img', 'aria-label': p.label },
      h('svg', { viewBox: '0 0 ' + W + ' ' + H, preserveAspectRatio: 'none' }, h('g', { className: 'sh-graph-grid' }, grid),
        (p.series || []).map(function (s, k) { var d = line(s.data, max, W, H); return h('g', { key: k, className: 'sh-tone-' + s.tone }, !s.lineOnly && h('path', { className: 'sh-series-area', d: d + 'L' + W + ' ' + H + 'L0 ' + H + 'Z' }), h('path', { className: cx('sh-series-line', s.dashed && 'is-dashed'), d: d })); })),
      h('figcaption', null, h('span', { className: 'sh-graph-tl' }, p.caption || ''), h('span', { className: 'sh-graph-tr' }, p.scale || '100%'), h('span', { className: 'sh-graph-bl' }, p.span || '60 seconds'), h('span', { className: 'sh-graph-br' }, '0')));
  }
  function CoreGrid(p) {
    var cols = p.columns || Math.min(8, p.values.length);
    return h('div', { className: cx('sh-cores', 'sh-tone-' + (p.tone || 'cpu')), style: { gridTemplateColumns: 'repeat(' + cols + ', 1fr)' }, role: 'group', 'aria-label': p.label || 'Logical processors' }, p.values.map(function (v, i) {
      return h('div', { key: i, className: 'sh-core', title: 'CPU ' + i + ': ' + Math.round(v) + '%' }, h('span', { className: 'sh-core-well' }, h('span', { className: 'sh-core-fill', style: { height: clamp(v, 0, 100) + '%' } })), h('span', { className: 'sh-core-cap' }, h('span', { className: 'sh-core-id' }, i), h('span', { className: 'num' }, Math.round(v))));
    }));
  }
  function PerfCard(p) {
    return h('button', { type: 'button', className: cx('sh-perfcard', p.active && 'is-active'), 'aria-pressed': !!p.active, onClick: p.onClick },
      h('span', { className: 'sh-perfcard-well' }, h(Sparkline, { data: p.data, tone: p.tone, max: p.max, width: 64, height: 36 })),
      h('span', { className: 'sh-perfcard-text' }, h('span', { className: 'body-strong' }, p.name), h('span', { className: 'num sh-muted' }, p.value), p.sub && h('span', { className: 'caption sh-faint' }, p.sub)));
  }
  function StatGrid(p) {
    return h('dl', { className: cx('sh-stats', p.dense && 'is-dense'), style: p.columns ? { gridTemplateColumns: 'repeat(' + p.columns + ', minmax(0, 1fr))' } : undefined }, p.items.map(function (s, i) {
      return h('div', { key: i, className: 'sh-stat' }, h('dt', { className: 'caption sh-muted' }, s.label), h('dd', { className: p.dense ? 'num' : 'num-l' }, s.value, s.unit && h('span', { className: 'sh-stat-unit' }, s.unit)));
    }));
  }

  // ---------- the process table ----------
  var COLS = {
    name: { title: 'Name', w: 'minmax(240px, 1.6fr)', kind: 'name' },
    status: { title: 'Status', w: '124px', kind: 'status' },
    pid: { title: 'PID', w: '64px', kind: 'num', raw: true },
    cpu: { title: 'CPU', w: '76px', kind: 'heat', unit: '%', dec: 1, scale: 100 },
    mem: { title: 'Memory', w: '104px', kind: 'heat', unit: 'MB', dec: 1, scale: 2048 },
    disk: { title: 'Disk', w: '92px', kind: 'heat', unit: 'MB/s', dec: 1, scale: 40 },
    net: { title: 'Network', w: '92px', kind: 'heat', unit: 'Mbps', dec: 1, scale: 40 },
    gpu: { title: 'GPU', w: '64px', kind: 'heat', unit: '%', dec: 0, scale: 100 },
    threads: { title: 'Threads', w: '72px', kind: 'num' },
    handles: { title: 'Handles', w: '76px', kind: 'num' },
    user: { title: 'User', w: '96px', kind: 'text' },
    integrity: { title: 'Integrity', w: '84px', kind: 'text' },
    publisher: { title: 'Verified signer', w: '168px', kind: 'signer' },
    cmd: { title: 'Command line', w: 'minmax(220px, 2fr)', kind: 'code' }
  };
  var STANDARD_COLS = ['name', 'status', 'cpu', 'mem', 'disk', 'net', 'gpu'];
  var DEEP_COLS = ['name', 'pid', 'status', 'cpu', 'mem', 'disk', 'net', 'gpu'];
  var DETAILS_COLS = ['name', 'pid', 'cpu', 'mem', 'threads', 'handles', 'user', 'integrity', 'publisher', 'cmd'];
  var GROUPS = [{ id: 'app', label: 'Apps' }, { id: 'bg', label: 'Background processes' }, { id: 'win', label: 'Windows processes' }];

  function sortRows(rows, sort) {
    if (!sort) return rows;
    var k = sort.col, dir = sort.dir === 'asc' ? 1 : -1;
    return rows.slice().sort(function (a, b) { var x = a[k], y = b[k]; if (k === 'name') { x = a.name.toLowerCase(); y = b.name.toLowerCase(); } return (x > y ? 1 : x < y ? -1 : 0) * dir; });
  }
  function flatten(rows, expanded, sort, depth, out) {
    sortRows(rows, sort).forEach(function (r) {
      var kids = r.children && r.children.length, open = kids && expanded[r.id];
      out.push({ row: r, depth: depth, kids: !!kids, open: !!open });
      if (open) flatten(r.children, expanded, sort, depth + 1, out);
    });
    return out;
  }
  function matches(r, q) { return (r.name + ' ' + (r.exe || '') + ' ' + r.pid + ' ' + (r.publisher || '')).toLowerCase().indexOf(q) >= 0 || (r.children || []).some(function (c) { return matches(c, q); }); }

  function ProcessTable(p) {
    var deep = !!p.deep, cols = p.columns || (!deep ? STANDARD_COLS : p.grouped ? DEEP_COLS : DETAILS_COLS), scales = p.scales || {};
    function width(c) { return c === 'name' && deep ? 'minmax(260px, 1.6fr)' : COLS[c].w; }
    var ex = useState(p.defaultExpanded || {}), expanded = ex[0], setExpanded = ex[1];
    var q = (p.filter || '').trim().toLowerCase();
    var rows = q ? p.rows.filter(function (r) { return matches(r, q); }) : p.rows;
    var items = useMemo(function () {
      var out = [];
      if (p.grouped) GROUPS.forEach(function (g) { var rs = rows.filter(function (r) { return r.group === g.id; }); if (rs.length) { out.push({ group: g, count: rs.length }); flatten(rs, expanded, p.sort, 0, out); } });
      else flatten(rows, expanded, p.sort, 0, out);
      return out;
    }, [rows, expanded, p.sort, p.grouped]);
    var template = cols.map(width).join(' ');
    function toggle(id) { var n = Object.assign({}, expanded); n[id] = !n[id]; setExpanded(n); }
    function key(e) {
      var list = items.filter(function (i) { return i.row; }), idx = list.findIndex(function (i) { return i.row.id === p.selected; }), cur = list[idx];
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); var n = list[clamp(idx + (e.key === 'ArrowDown' ? 1 : -1), 0, list.length - 1)]; n && p.onSelect && p.onSelect(n.row.id); }
      else if (cur && e.key === 'ArrowRight' && cur.kids && !cur.open) toggle(cur.row.id);
      else if (cur && e.key === 'ArrowLeft' && cur.open) toggle(cur.row.id);
      else if (cur && e.key === 'Delete') p.onEnd && p.onEnd(cur.row, e.shiftKey);
    }
    function head(c) {
      var col = COLS[c], sorted = p.sort && p.sort.col === c, total = p.totals && p.totals[c];
      return h('button', { key: c, type: 'button', role: 'columnheader', 'aria-sort': sorted ? (p.sort.dir === 'asc' ? 'ascending' : 'descending') : 'none', className: cx('sh-th', col.kind !== 'name' && col.kind !== 'text' && col.kind !== 'status' && col.kind !== 'signer' && col.kind !== 'code' && 'is-num', sorted && 'is-sorted', total != null && total >= 80 && 'is-hot'),
        onClick: function () { p.onSort && p.onSort({ col: c, dir: sorted && p.sort.dir === 'desc' ? 'asc' : 'desc' }); } },
        p.totals && h('span', { className: 'sh-th-total num-strong' }, total != null ? Math.round(total) + '%' : '\u00a0'),
        h('span', { className: 'sh-th-title overline' }, col.title, sorted && h(Icon, { name: p.sort.dir === 'asc' ? 'chevron-up' : 'chevron-down', size: 12 })));
    }
    function cell(c, r, it) {
      var col = COLS[c], v = r[c];
      if (col.kind === 'name') return h('span', { key: c, className: 'sh-td sh-td-name', role: 'gridcell', style: { paddingLeft: 8 + it.depth * 16 } },
        it.kids ? h('button', { type: 'button', className: 'sh-twisty', 'aria-label': it.open ? 'Collapse' : 'Expand', tabIndex: -1, onClick: function (e) { e.stopPropagation(); toggle(r.id); } }, h(Icon, { name: it.open ? 'chevron-down' : 'chevron-right', size: 12 })) : h('span', { className: 'sh-twisty-gap' }),
        h('span', { className: cx('sh-glyph', r.group === 'app' && 'is-app') }, (r.exe || r.name).charAt(0).toUpperCase()),
        h('span', { className: cx('sh-name', r.group === 'app' && it.depth === 0 && 'body-strong') }, r.name, p.grouped && it.kids && !it.open && h('span', { className: 'sh-faint' }, ' (' + (r.children.length + 1) + ')')),
        deep && r.exe && h('span', { className: 'sh-exe' }, r.exe),
        deep && !p.grouped && r.kind && h(Tag, { kind: r.kind }), deep && !p.grouped && r.elevated && h('span', { className: 'sh-mini sh-tone-text-accent', title: 'Elevated' }, h(Icon, { name: 'shield', size: 12, label: 'Elevated' })));
      if (col.kind === 'status') return h('span', { key: c, className: 'sh-td', role: 'gridcell' }, r.status && h(Tag, { kind: r.status }));
      if (col.kind === 'heat') return h('span', { key: c, className: 'sh-td sh-td-heat', role: 'gridcell' }, h(HeatCell, { value: v || 0, share: ((v || 0) / (scales[c] || col.scale)) * 100, dec: col.dec, unit: p.units ? col.unit : null, heat: p.heat }));
      if (col.kind === 'num') return h('span', { key: c, className: 'sh-td is-num num', role: 'gridcell' }, v == null ? '' : col.raw ? v : fmt(v));
      if (col.kind === 'signer') return h('span', { key: c, className: 'sh-td sh-td-signer', role: 'gridcell' }, r.publisher ? [h(Icon, { key: 'i', name: r.signed === false ? 'warn' : 'shield-check', size: 12, className: r.signed === false ? 'sh-warn' : 'sh-ok' }), h('span', { key: 't', className: 'sh-clip' }, (r.signed === false ? '(Unsigned) ' : '') + r.publisher)] : null);
      if (col.kind === 'code') return h('span', { key: c, className: 'sh-td sh-td-code code sh-clip', role: 'gridcell', title: v }, v);
      return h('span', { key: c, className: 'sh-td sh-muted sh-clip', role: 'gridcell' }, v);
    }
    return h('div', { className: cx('sh-table', 'sh-density-' + (p.density || (deep && !p.grouped ? 'compact' : 'regular')), deep && 'is-deep'), role: 'treegrid', 'aria-label': p.label || 'Processes', tabIndex: 0, onKeyDown: key, style: { '--sh-cols': template, maxHeight: p.maxHeight } },
      h('div', { className: cx('sh-tr sh-thead', p.totals && 'has-totals'), role: 'row' }, cols.map(head)),
      items.map(function (it) {
        if (it.group) return h('div', { key: 'g-' + it.group.id, className: 'sh-tr sh-group', role: 'row' }, h('span', { className: 'overline', role: 'gridcell' }, it.group.label + ' (' + it.count + ')'));
        var r = it.row;
        return h('div', { key: r.id, role: 'row', 'aria-selected': p.selected === r.id, 'aria-level': it.depth + 1, 'aria-expanded': it.kids ? it.open : undefined, className: cx('sh-tr', p.selected === r.id && 'is-selected', r.flash && 'is-' + r.flash, r.status === 'suspended' && 'is-suspended'),
          onClick: function () { p.onSelect && p.onSelect(r.id); }, onDoubleClick: function () { it.kids && toggle(r.id); }, onContextMenu: p.onMenu ? function (e) { e.preventDefault(); p.onSelect && p.onSelect(r.id); p.onMenu(r, e); } : undefined },
          cols.map(function (c) { return cell(c, r, it); }));
      }),
      !items.length && h('div', { className: 'sh-empty body sh-muted' }, 'Nothing matches \u201c' + p.filter + '\u201d.'));
  }

  function DataTable(p) {
    var template = p.columns.map(function (c) { return c.w || '1fr'; }).join(' ');
    return h('div', { className: cx('sh-table', 'sh-density-' + (p.density || 'compact')), role: 'grid', 'aria-label': p.label, style: { '--sh-cols': template, maxHeight: p.maxHeight } },
      h('div', { className: 'sh-tr sh-thead', role: 'row' }, p.columns.map(function (c) { return h('span', { key: c.key, role: 'columnheader', className: cx('sh-th', c.num && 'is-num') }, h('span', { className: 'sh-th-title overline' }, c.title)); })),
      p.rows.map(function (r, i) {
        return h('div', { key: i, role: 'row', className: cx('sh-tr', p.selected === i && 'is-selected'), 'aria-selected': p.selected === i, onClick: function () { p.onSelect && p.onSelect(i); } }, p.columns.map(function (c) {
          var v = r[c.key];
          return h('span', { key: c.key, role: 'gridcell', className: cx('sh-td', c.num && 'is-num num', c.code && 'code', c.muted && 'sh-muted', 'sh-clip'), title: typeof v === 'string' ? v : undefined }, c.tag && v ? h(Tag, { kind: v }) : c.heat ? h(HeatCell, { value: v, share: c.scale ? (v / c.scale) * 100 : v, dec: c.dec, unit: c.unit }) : c.num && !c.raw && typeof v === 'number' ? fmt(v, c.dec) : v);
        }));
      }));
  }
  function PropertyList(p) {
    return h('dl', { className: 'sh-props' }, p.items.map(function (it, i) {
      return h('div', { key: i, className: 'sh-prop' }, h('dt', { className: 'caption sh-muted' }, it.label),
        h('dd', { className: cx(it.code ? 'code' : 'body', it.tone && 'sh-' + it.tone) }, it.tag ? h(Tag, { kind: it.tag }, it.value) : it.value, it.copy && h(IconButton, { icon: 'copy', label: 'Copy ' + it.label, size: 'sm' })));
    }));
  }
  var DETAIL_TABS = [{ id: 'overview', label: 'Overview' }, { id: 'threads', label: 'Threads' }, { id: 'modules', label: 'Modules' }, { id: 'handles', label: 'Handles' }, { id: 'network', label: 'Network' }];
  function DetailPane(p) {
    return h('section', { className: 'sh-detail', style: { height: p.height }, 'aria-label': 'Details for ' + p.title },
      h('header', { className: 'sh-detail-head' }, h('span', { className: 'sh-detail-tile', 'aria-hidden': true }, p.title.charAt(0)), h('span', { className: 'sh-detail-title' }, h('span', { className: 'title' }, p.title), p.subtitle && h('span', { className: 'caption sh-muted' }, p.subtitle))),
      h(Tabs, { label: 'Detail', tabs: p.tabs || DETAIL_TABS, value: p.tab, onChange: p.onTab }),
      h('div', { className: 'sh-detail-body' }, p.children));
  }

  // ---------- window chrome ----------
  function TitleBar(p) {
    return h('header', { className: 'sh-titlebar' }, h(Logo, { variant: 'kanji', size: 17 }),
      h('span', { className: 'sh-titlebar-mid' }, p.children), p.elevated && h(Tag, { kind: 'elevated' }, 'Administrator'),
      h('span', { className: 'sh-caption-btns' }, h('button', { type: 'button', 'aria-label': 'Minimize' }, h(Icon, { name: 'min', size: 14 })), h('button', { type: 'button', 'aria-label': 'Maximize' }, h(Icon, { name: 'max', size: 12 })), h('button', { type: 'button', className: 'is-close', 'aria-label': 'Close' }, h(Icon, { name: 'close', size: 14 }))));
  }
  var PAGES = [{ id: 'processes', icon: 'processes', label: 'Processes' }, { id: 'performance', icon: 'performance', label: 'Performance' }, { id: 'history', icon: 'history', label: 'App history' }, { id: 'startup', icon: 'startup', label: 'Startup apps' }, { id: 'users', icon: 'users', label: 'Users' }, { id: 'details', icon: 'details', label: 'Details' }, { id: 'services', icon: 'services', label: 'Services' }];
  function NavRail(p) {
    var items = p.items || PAGES;
    return h('nav', { className: cx('sh-rail', p.open && 'is-open'), 'aria-label': 'Pages' },
      h('div', { className: 'sh-rail-items' }, items.map(function (it) {
        return h('button', { key: it.id, type: 'button', className: cx('sh-rail-item', p.value === it.id && 'is-on'), 'aria-current': p.value === it.id ? 'page' : undefined, title: it.label, onClick: function () { p.onChange && p.onChange(it.id); } }, h(Icon, { name: it.icon, size: 18 }), h('span', { className: 'sh-rail-label body' }, it.label));
      })),
      h('button', { type: 'button', className: cx('sh-rail-item', p.value === 'settings' && 'is-on'), title: 'Settings', onClick: function () { p.onChange && p.onChange('settings'); } }, h(Icon, { name: 'settings', size: 18 }), h('span', { className: 'sh-rail-label body' }, 'Settings')));
  }
  function CommandBar(p) {
    return h('div', { className: 'sh-cmdbar', role: 'toolbar', 'aria-label': p.title }, h('h1', { className: 'page-title sh-cmdbar-title' }, p.title), h('span', { className: 'sh-cmdbar-actions' }, p.children), p.onDeep && h(DeepSwitch, { checked: p.deep, onChange: p.onDeep }));
  }
  function StatusBar(p) {
    return h('footer', { className: 'sh-status' }, h('span', { className: 'sh-status-side' }, (p.left || []).map(function (s, i) { return h('span', { key: i, className: 'sh-status-item' }, h('span', { className: 'sh-faint' }, s.label), h('span', { className: 'num' }, s.value)); })),
      h('span', { className: 'sh-status-side' }, p.paused && h(Tag, { tone: 'warn', icon: 'pause' }, 'Paused'), (p.right || []).map(function (s, i) { return h('span', { key: i, className: 'sh-status-item' }, h('span', { className: 'sh-faint' }, s.label), h('span', { className: 'num' }, s.value)); })));
  }

  // ---------- overlays ----------
  function Menu(p) {
    return h('div', { className: 'sh-menu', role: 'menu', 'aria-label': p.label, style: p.style }, p.items.map(function (it, i) {
      if (it.separator) return h('div', { key: i, className: 'sh-menu-sep', role: 'separator' });
      return h('button', { key: i, type: 'button', role: it.checked != null ? 'menuitemcheckbox' : 'menuitem', 'aria-checked': it.checked != null ? !!it.checked : undefined, disabled: it.disabled, className: cx('sh-menu-item', it.danger && 'is-danger'), onClick: function () { p.onPick && p.onPick(it); } },
        h('span', { className: 'sh-menu-icon' }, it.checked ? h(Icon, { name: 'check', size: 14 }) : it.icon && h(Icon, { name: it.icon, size: 14 })), h('span', { className: 'sh-menu-label body' }, it.label), it.kbd && h('span', { className: 'sh-menu-kbd' }, it.kbd), it.submenu && h(Icon, { name: 'chevron-right', size: 12 }));
    }));
  }
  function Dialog(p) {
    return h('div', { className: cx('sh-scrim', p.inline && 'is-inline') }, h('div', { className: 'sh-dialog', role: 'alertdialog', 'aria-modal': true, 'aria-label': p.title },
      h('h2', { className: 'title' }, p.icon && h(Icon, { name: p.icon, size: 18, className: p.tone ? 'sh-' + p.tone : '' }), p.title), h('div', { className: 'sh-dialog-body body' }, p.children), h('div', { className: 'sh-dialog-actions' }, p.actions)));
  }
  function Tip(p) {
    return h('div', { className: 'sh-tip', role: 'tooltip', style: p.style }, h('div', { className: 'body-strong' }, p.title), p.path && h('div', { className: 'code sh-muted' }, p.path), p.lines && h('ul', { className: 'caption' }, p.lines.map(function (l, i) { return h('li', { key: i }, l); })), p.children);
  }
  var THEMES = [{ id: 'jin', name: 'Jin' }, { id: 'washi', name: 'Washi' }, { id: 'graphite', name: 'Graphite' }, { id: 'contrast', name: 'High contrast' }, { id: 'netrunner', name: 'Netrunner' }, { id: 'synthwave', name: 'Synthwave' }, { id: 'phosphor', name: 'Phosphor' }, { id: 'beige', name: 'Beige box' }];
  function ThemePicker(p) {
    return h('div', { className: 'sh-themes', role: 'radiogroup', 'aria-label': 'Theme' }, (p.themes || THEMES).map(function (t) {
      return h('button', { key: t.id, type: 'button', role: 'radio', 'aria-checked': p.value === t.id, 'data-theme': t.id, className: cx('sh-theme', p.value === t.id && 'is-on'), onClick: function () { p.onChange && p.onChange(t.id); } },
        h('span', { className: 'sh-theme-well' }, ['cpu', 'mem', 'disk', 'net', 'gpu'].map(function (s, i) { return h('span', { key: s, className: 'sh-tone-' + s, style: { height: [70, 45, 30, 55, 20][i] + '%' } }); })),
        h('span', { className: 'sh-theme-name caption' }, t.name), h('span', { className: 'sh-theme-dot' }));
    }));
  }
  function TrayMeter(p) {
    var s = p.size || 16, v = clamp(p.value || 0, 0, 100);
    if (p.variant === 'digits') return h('span', { className: 'sh-tray is-digits', style: { width: s, height: s, fontSize: Math.round(s * 0.62) }, role: 'img', 'aria-label': 'CPU ' + Math.round(v) + '%' }, Math.round(v) >= 100 ? '99' : Math.round(v));
    if (p.variant === 'graph') return h('span', { className: 'sh-tray', style: { width: s, height: s }, role: 'img', 'aria-label': 'CPU ' + Math.round(v) + '%' }, h(Sparkline, { data: p.data || [v], tone: p.tone, width: s - 2, height: s - 2 }));
    return h('span', { className: cx('sh-tray', 'sh-tone-' + (p.tone || 'cpu')), style: { width: s, height: s }, role: 'img', 'aria-label': 'CPU ' + Math.round(v) + '%' }, h('span', { className: 'sh-tray-fill', style: { height: v + '%' } }));
  }

  // ---------- the installer ----------
  var SETUP_STEPS = [{ label: 'Copying files', file: 'saihai.exe' }, { label: 'Registering as Task Manager', file: 'Image File Execution Options\\taskmgr.exe' }, { label: 'Creating shortcuts', file: 'Start Menu\\Saihai.lnk' }, { label: 'Warming the first launch', file: 'themes.bin' }];
  function SetupMark(p) {
    var bars = [[17, 17, 'cpu'], [20.8, 11, 'mem'], [24.6, 21, 'disk'], [28.4, 8, 'net']];
    return h('svg', { className: cx('sh-setup-mark', p.swing && 'is-swing', p.done && 'is-done'), viewBox: '0 0 36 34', role: 'img', 'aria-label': 'Saihai' },
      h('g', { className: 'sh-setup-baton' }, h('path', { className: 'sh-setup-stick', d: 'M5 28 14.5 8.5', fill: 'none', strokeWidth: 3, strokeLinecap: 'round' }), h('circle', { className: 'sh-setup-stick-fill', cx: 14.8, cy: 7.2, r: 2.6 }),
        bars.map(function (b, i) { var f = clamp(p.progress * 4 - i, 0, 1); return h('g', { key: i, className: 'sh-tone-' + b[2] }, h('rect', { className: 'sh-setup-ghost', x: b[0], y: 6, width: 2.6, height: b[1], rx: 0.6 }), h('rect', { className: 'sh-setup-bar', x: b[0], y: 6, width: 2.6, height: (b[1] * f).toFixed(2), rx: 0.6 })); })));
  }
  function Installer(p) {
    var s = useState(p.step || 'welcome'), step = s[0], setStep = s[1];
    var pr = useState(p.progress != null ? p.progress : (p.step === 'done' ? 1 : 0)), prog = pr[0], setProg = pr[1];
    var o = useState({ replace: true, shortcut: true, startup: false }), opt = o[0], setOpt = o[1];
    useEffect(function () { if (step !== 'installing' || p.frozen) return; var id = setInterval(function () { setProg(function (v) { return Math.min(1, v + 0.012 + Math.random() * 0.03); }); }, 90); return function () { clearInterval(id); }; }, [step, p.frozen]);
    useEffect(function () { if (step === 'installing' && prog >= 1 && !p.frozen) { var t = setTimeout(function () { setStep('done'); }, 450); return function () { clearTimeout(t); }; } }, [prog, step, p.frozen]);
    function set(k) { return function (v) { var n = Object.assign({}, opt); n[k] = v; setOpt(n); }; }
    function start() { setProg(0); setStep('installing'); }
    var at = Math.min(SETUP_STEPS.length - 1, Math.floor(prog * SETUP_STEPS.length)), pane;
    if (step === 'welcome') pane = [h('div', { key: 'k', className: 'sh-setup-kanji' }, '采配'), h('h2', { key: 't', className: 'display' }, 'Saihai'), h('p', { key: 'b', className: 'body sh-muted' }, 'A task manager that is open before you finish pressing the keys.'),
      h('div', { key: 'a', className: 'sh-setup-actions' }, h(Button, { variant: 'ghost', onClick: function () { setStep('options'); } }, 'Options'), h(Button, { variant: 'primary', onClick: start }, 'Install'))];
    else if (step === 'options') pane = [h('h2', { key: 't', className: 'title' }, 'Options'), h(Checkbox, { key: 'r', label: 'Replace Task Manager (Ctrl+Shift+Esc opens Saihai)', checked: opt.replace, onChange: set('replace') }), h(Checkbox, { key: 's', label: 'Start Menu and desktop shortcuts', checked: opt.shortcut, onChange: set('shortcut') }), h(Checkbox, { key: 'u', label: 'Keep a tray meter running at sign-in', checked: opt.startup, onChange: set('startup') }),
      h('div', { key: 'p', className: 'sh-setup-path' }, h('span', { className: 'caption sh-muted' }, 'Install to'), h('span', { className: 'code' }, 'C:\\Program Files\\Saihai')),
      h('div', { key: 'a', className: 'sh-setup-actions' }, h(Button, { variant: 'ghost', onClick: function () { setStep('welcome'); } }, 'Back'), h(Button, { variant: 'primary', onClick: start }, 'Install'))];
    else if (step === 'installing') pane = [h('h2', { key: 't', className: 'title' }, 'Installing'), h('ol', { key: 'l', className: 'sh-setup-steps' }, SETUP_STEPS.map(function (x, i) { var done = i < at || prog >= 1; return h('li', { key: i, className: cx(done && 'is-done', i === at && prog < 1 && 'is-now') }, h('span', { className: 'sh-setup-tick' }, done ? h(Icon, { name: 'check', size: 12 }) : null), x.label); })),
      h('div', { key: 'p', className: 'sh-setup-progress', role: 'progressbar', 'aria-valuenow': Math.round(prog * 100), 'aria-valuemin': 0, 'aria-valuemax': 100, 'aria-label': 'Installing' }, h('span', { style: { width: prog * 100 + '%' } })),
      h('div', { key: 'f', className: 'sh-setup-file' }, h('span', { className: 'code sh-muted sh-clip' }, SETUP_STEPS[at].file), h('span', { className: 'num' }, Math.round(prog * 100) + '%'))];
    else pane = [h('h2', { key: 't', className: 'display' }, 'Ready.'), h('p', { key: 'b', className: 'body sh-muted' }, 'Press ', h(Kbd, null, 'Ctrl'), ' ', h(Kbd, null, 'Shift'), ' ', h(Kbd, null, 'Esc'), ' any time.'),
      h('div', { key: 'a', className: 'sh-setup-actions' }, h(Button, { variant: 'ghost', onClick: function () { setProg(0); setStep('welcome'); } }, 'Close'), h(Button, { variant: 'primary', icon: 'play' }, 'Open Saihai'))];
    return h('div', { className: cx('sh-setup', 'is-' + step) },
      h('div', { className: 'sh-setup-stage' }, h(SetupMark, { progress: step === 'installing' ? prog : 1, swing: step === 'installing' && prog < 1, done: step === 'done' }), h('span', { className: 'sh-setup-ver' }, 'v' + (p.version || '0.1.0'))),
      h('div', { className: 'sh-setup-pane', key: step }, pane, h('p', { className: 'caption sh-faint sh-setup-foot' }, 'Setup asks for administrator once. Replacing Task Manager can be undone in Settings.')));
  }

  // ---------- demo data (invented; process names are generic Windows ones) ----------
  function P(id, name, exe, pid, group, cpu, mem, o) { return Object.assign({ id: id, name: name, exe: exe, pid: pid, group: group, cpu: cpu, mem: mem, disk: 0, net: 0, gpu: 0, threads: 12, handles: 320, user: 'user', integrity: 'Medium', publisher: 'Example Software', signed: true, cmd: '"C:\\Program Files\\' + name + '\\' + exe + '"' }, o || {}); }
  var MS = 'Microsoft Windows';
  var demo = {
    processes: [
      P('ong', 'Ongaku', 'ongaku.exe', 4312, 'app', 2.1, 142.0, { gpu: 3, threads: 24, handles: 612, net: 0, publisher: 'invictus-1', cmd: '"C:\\Users\\user\\AppData\\Local\\Programs\\Ongaku\\Ongaku.exe"' }),
      P('kat', 'Katsud\u014d', 'katsudo.exe', 9124, 'app', 0.4, 38.6, { threads: 18, handles: 402, publisher: 'invictus-1', children: [
        P('kat1', 'WebView2 Manager', 'msedgewebview2.exe', 9188, 'app', 0.2, 96.4, { publisher: 'Microsoft Corporation', threads: 41, handles: 1180 }),
        P('kat2', 'WebView2 GPU Process', 'msedgewebview2.exe', 9240, 'app', 0.0, 61.2, { publisher: 'Microsoft Corporation', gpu: 1, threads: 19, handles: 540 }) ] }),
      P('term', 'Terminal', 'WindowsTerminal.exe', 12044, 'app', 0.3, 71.8, { kind: 'packaged', publisher: 'Microsoft Corporation', threads: 22, handles: 780, children: [
        P('pwsh', 'PowerShell 7', 'pwsh.exe', 12180, 'app', 0.1, 88.0, { kind: 'managed', publisher: 'Microsoft Corporation', threads: 27, handles: 690, cmd: '"C:\\Program Files\\PowerShell\\7\\pwsh.exe" -NoLogo', children: [
          P('cargo', 'Cargo', 'cargo.exe', 15532, 'app', 0.6, 44.1, { publisher: 'The Rust Project', signed: false, cmd: 'cargo build --release -p saihai', children: [
            P('rustc', 'rustc', 'rustc.exe', 15860, 'app', 61.4, 1482.3, { disk: 18.2, threads: 34, handles: 410, publisher: 'The Rust Project', signed: false, flash: 'new', cmd: 'rustc --crate-name saihai --edition=2024 crates\\saihai\\src\\main.rs -C opt-level=3' }) ] }) ] }) ] }),
      P('kit', 'Kitsune Browser', 'kitsune.exe', 7720, 'app', 4.8, 412.5, { net: 6.4, gpu: 12, threads: 96, handles: 2840, publisher: 'Kitsune Labs', children: [
        P('kit1', 'Kitsune: Tab', 'kitsune.exe', 7811, 'app', 3.1, 688.2, { net: 2.1, publisher: 'Kitsune Labs', threads: 31, handles: 720 }),
        P('kit2', 'Kitsune: Tab', 'kitsune.exe', 7902, 'app', 0.0, 214.7, { status: 'eco', publisher: 'Kitsune Labs', threads: 22, handles: 512 }),
        P('kit3', 'Kitsune: GPU', 'kitsune.exe', 7764, 'app', 1.9, 302.9, { gpu: 11, publisher: 'Kitsune Labs', threads: 28, handles: 866 }) ] }),
      P('sho', 'Shorui', 'shorui.exe', 6408, 'app', 0.0, 118.4, { status: 'hung', gpu: 0, threads: 16, handles: 388, publisher: 'invictus-1' }),
      P('exp', 'Windows Explorer', 'explorer.exe', 5240, 'app', 0.7, 164.9, { publisher: MS, threads: 88, handles: 3320, cmd: 'C:\\Windows\\explorer.exe' }),
      P('ten', 'Tenki', 'tenki.exe', 8816, 'bg', 0.0, 22.4, { status: 'eco', publisher: 'invictus-1', cmd: '"C:\\Program Files\\Tenki\\tenki.exe" --tray' }),
      P('def', 'Antimalware Service Executable', 'MsMpEng.exe', 3964, 'bg', 1.2, 286.1, { kind: 'service', disk: 2.4, user: 'SYSTEM', integrity: 'System', publisher: MS, threads: 43, handles: 980, elevated: true, cmd: '"C:\\ProgramData\\Microsoft\\Windows Defender\\Platform\\MsMpEng.exe"' }),
      P('idx', 'Search Indexer', 'SearchIndexer.exe', 6012, 'bg', 0.3, 48.7, { kind: 'service', disk: 0.6, user: 'SYSTEM', integrity: 'System', publisher: MS, elevated: true, cmd: 'C:\\Windows\\system32\\SearchIndexer.exe /Embedding' }),
      P('rtb', 'Runtime Broker', 'RuntimeBroker.exe', 10112, 'bg', 0.0, 14.2, { status: 'suspended', publisher: MS, cmd: 'C:\\Windows\\System32\\RuntimeBroker.exe -Embedding' }),
      P('sv1', 'Service Host: Network Service', 'svchost.exe', 2148, 'bg', 0.2, 31.6, { kind: 'service', net: 0.3, user: 'NETWORK SERVICE', integrity: 'System', publisher: MS, elevated: true, cmd: 'C:\\Windows\\system32\\svchost.exe -k NetworkService -p' }),
      P('sys', 'System', 'System', 4, 'win', 0.9, 0.2, { kind: 'system', disk: 0.4, user: 'SYSTEM', integrity: 'System', publisher: MS, threads: 312, handles: 8420, elevated: true, cmd: '' }),
      P('dwm', 'Desktop Window Manager', 'dwm.exe', 1684, 'win', 1.6, 92.3, { kind: 'system', gpu: 7, user: 'DWM-1', integrity: 'System', publisher: MS, threads: 26, handles: 1410, elevated: true, cmd: 'dwm.exe' }),
      P('lsa', 'Local Security Authority', 'lsass.exe', 1012, 'win', 0.0, 19.8, { kind: 'system', user: 'SYSTEM', integrity: 'System', publisher: MS, elevated: true, cmd: 'C:\\Windows\\system32\\lsass.exe' }),
      P('svc', 'Services and Controller app', 'services.exe', 968, 'win', 0.0, 8.4, { kind: 'system', user: 'SYSTEM', integrity: 'System', publisher: MS, elevated: true, cmd: 'C:\\Windows\\system32\\services.exe' })
    ],
    threads: [{ tid: 15864, cpu: 24.8, cycles: '18,402,118,330', start: 'rustc_driver.dll!main+0x2c', state: 'Running', prio: 8 }, { tid: 15912, cpu: 12.6, cycles: '9,114,820,004', start: 'rustc_driver.dll!codegen+0x1a0', state: 'Running', prio: 8 }, { tid: 15920, cpu: 12.1, cycles: '8,870,333,912', start: 'rustc_driver.dll!codegen+0x1a0', state: 'Running', prio: 8 }, { tid: 15931, cpu: 11.9, cycles: '8,611,204,770', start: 'rustc_driver.dll!codegen+0x1a0', state: 'Ready', prio: 8 }, { tid: 15870, cpu: 0.0, cycles: '2,118,040', start: 'ntdll.dll!TppWorkerThread', state: 'Wait: WrQueue', prio: 8 }, { tid: 15871, cpu: 0.0, cycles: '1,804,112', start: 'ntdll.dll!TppWorkerThread', state: 'Wait: WrQueue', prio: 8 }],
    handles: [{ type: 'File', name: 'C:\\Users\\user\\src\\saihai\\target\\release\\deps\\saihai.o', handle: '0x2A4', access: 'Read/Write' }, { type: 'File', name: 'C:\\Users\\user\\src\\saihai\\crates\\saihai\\src\\main.rs', handle: '0x1F8', access: 'Read' }, { type: 'Key', name: 'HKLM\\SYSTEM\\ControlSet001\\Control\\Nls\\Sorting', handle: '0x0B0', access: 'Read' }, { type: 'Section', name: '\\Sessions\\1\\BaseNamedObjects\\rustc-jobserver', handle: '0x31C', access: 'Map' }, { type: 'Mutant', name: '\\Sessions\\1\\BaseNamedObjects\\cargo-lock-7f3a', handle: '0x144', access: 'Synchronize' }, { type: 'Thread', name: 'rustc.exe (15860): 15912', handle: '0x3D0', access: 'All' }],
    modules: [{ name: 'rustc.exe', base: '0x00007FF6A2D10000', size: '0.1 MB', company: 'The Rust Project', signed: 'unsigned', path: 'C:\\Users\\user\\.rustup\\toolchains\\stable\\bin\\rustc.exe' }, { name: 'rustc_driver.dll', base: '0x00007FFB10440000', size: '148.2 MB', company: 'The Rust Project', signed: 'unsigned', path: 'C:\\Users\\user\\.rustup\\toolchains\\stable\\bin\\rustc_driver.dll' }, { name: 'ntdll.dll', base: '0x00007FFC3A1D0000', size: '2.2 MB', company: 'Microsoft Corporation', signed: 'signed', path: 'C:\\Windows\\System32\\ntdll.dll' }, { name: 'kernel32.dll', base: '0x00007FFC38F20000', size: '0.8 MB', company: 'Microsoft Corporation', signed: 'signed', path: 'C:\\Windows\\System32\\kernel32.dll' }, { name: 'bcryptprimitives.dll', base: '0x00007FFC37A80000', size: '0.5 MB', company: 'Microsoft Corporation', signed: 'signed', path: 'C:\\Windows\\System32\\bcryptprimitives.dll' }],
    connections: [{ proto: 'TCP', local: '192.168.1.20:52114', remote: '203.0.113.40:443', state: 'Established', sent: 1.2, recv: 6.4 }, { proto: 'TCP', local: '192.168.1.20:52130', remote: '198.51.100.7:443', state: 'Established', sent: 0.1, recv: 2.1 }, { proto: 'UDP', local: '0.0.0.0:5353', remote: '*:*', state: '', sent: 0, recv: 0 }],
    startup: [{ name: 'Katsud\u014d', publisher: 'invictus-1', status: 'enabled', impact: 'Low', source: 'HKCU\\...\\Run', cmd: '"C:\\Users\\user\\AppData\\Local\\Katsudo\\katsudo.exe" --tray' }, { name: 'Tenki', publisher: 'invictus-1', status: 'enabled', impact: 'Low', source: 'HKCU\\...\\Run', cmd: '"C:\\Program Files\\Tenki\\tenki.exe" --tray' }, { name: 'Kitsune Browser Updater', publisher: 'Kitsune Labs', status: 'disabled', impact: 'High', source: 'Task Scheduler', cmd: '"C:\\Program Files\\Kitsune\\updater.exe" /silent' }, { name: 'Audio Console', publisher: 'Example Audio', status: 'enabled', impact: 'Medium', source: 'Startup folder', cmd: '"C:\\Program Files\\Example Audio\\console.exe" -min' }],
    services: [{ name: 'Dnscache', pid: 2148, desc: 'DNS Client', status: 'running', group: 'NetworkService', start: 'Automatic' }, { name: 'WinDefend', pid: 3964, desc: 'Antivirus Service', status: 'running', group: '', start: 'Automatic' }, { name: 'WSearch', pid: 6012, desc: 'Windows Search', status: 'running', group: '', start: 'Automatic (Delayed)' }, { name: 'Spooler', pid: '', desc: 'Print Spooler', status: 'stopped', group: '', start: 'Manual' }, { name: 'Audiosrv', pid: 2890, desc: 'Windows Audio', status: 'running', group: 'LocalServiceNetworkRestricted', start: 'Automatic' }],
    history: function (seed, n, base, amp) { var o = [], v = base; for (var i = 0; i < n; i++) { v = clamp(v + (noise(seed, i) - 0.5) * amp, 2, 98); o.push(v); } return o; }
  };

  // ---------- the whole window, for mock-ups ----------
  function mapTree(rows, fn) { return rows.map(function (r) { var n = fn(r); if (r.children) n.children = mapTree(r.children, fn); return n; }); }
  function find(rows, id) { for (var i = 0; i < rows.length; i++) { if (rows[i].id === id) return rows[i]; var f = rows[i].children && find(rows[i].children, id); if (f) return f; } return null; }
  function parentOf(rows, id) { for (var i = 0; i < rows.length; i++) { var c = rows[i].children || []; if (c.some(function (x) { return x.id === id; })) return rows[i]; var f = parentOf(c, id); if (f) return f; } return null; }
  function sum(rows, k) { return rows.reduce(function (a, r) { return a + (r[k] || 0) + (r.children ? sum(r.children, k) : 0); }, 0); }
  function count(rows) { return rows.reduce(function (a, r) { return a + 1 + (r.children ? count(r.children) : 0); }, 0); }

  function App(p) {
    var st = useState(p.page || 'processes'), page = st[0], setPage = st[1];
    var ds = useState(!!p.deep), deep = ds[0], setDeep = ds[1];
    var ss = useState({ col: 'cpu', dir: 'desc' }), sort = ss[0], setSort = ss[1];
    var sl = useState(p.selected || 'kit'), sel = sl[0], setSel = sl[1];
    var fs = useState(''), filter = fs[0], setFilter = fs[1];
    var ts = useState('overview'), tab = ts[0], setTab = ts[1];
    var ps = useState('cpu'), perf = ps[0], setPerf = ps[1];
    var ks = useState(0), tick = ks[0], setTick = ks[1];
    var pz = useState(false), paused = pz[0], setPaused = pz[1];
    var dl = useState(false), dialog = dl[0], setDialog = dl[1];
    var hist = useRef(null);
    if (!hist.current) hist.current = { cpu: demo.history(1, 60, 66, 14), mem: demo.history(2, 60, 62, 3), disk: demo.history(3, 60, 12, 20), net: demo.history(4, 60, 18, 16), gpu: demo.history(5, 60, 22, 14) };
    useEffect(function () { if (p.live === false || paused) return; var id = setInterval(function () { setTick(function (t) { return t + 1; }); }, 1000); return function () { clearInterval(id); }; }, [paused, p.live]);
    useEffect(function () { if (!tick) return; var H = hist.current; Object.keys(H).forEach(function (k, i) { var a = H[k], amp = k === 'mem' ? 3 : 18; a.push(clamp(a[a.length - 1] + (noise(i + 1, tick + 60) - 0.5) * amp, 2, 98)); a.shift(); }); }, [tick]);
    var rows = useMemo(function () { var i = 0; return mapTree(demo.processes, function (r) { i++; var n = Object.assign({}, r); if (r.cpu > 0) n.cpu = Math.max(0, r.cpu * (0.75 + noise(i, tick) * 0.5)); n.mem = r.mem * (0.99 + noise(i + 40, tick) * 0.02); if (r.net) n.net = r.net * (0.5 + noise(i + 80, tick)); if (r.disk) n.disk = r.disk * (0.5 + noise(i + 90, tick)); if (tick > 1) n.flash = null; return n; }); }, [tick]);
    var H = hist.current, last = function (k) { return H[k][H[k].length - 1]; };
    var totals = { cpu: last('cpu'), mem: last('mem'), disk: last('disk'), net: last('net'), gpu: last('gpu') };
    var cur = find(rows, sel) || rows[0];
    useEffect(function () { function k(e) { if (e.ctrlKey && (e.key === 'd' || e.key === 'D')) { e.preventDefault(); setDeep(function (d) { return !d; }); } } window.addEventListener('keydown', k); return function () { window.removeEventListener('keydown', k); }; }, []);

    var body;
    if (page === 'processes' || page === 'details') {
      var table = h(ProcessTable, { rows: rows, deep: deep || page === 'details', grouped: page === 'processes', totals: page === 'processes' ? totals : null, sort: sort, onSort: setSort, selected: sel, onSelect: setSel, filter: filter, onEnd: function () { setDialog(true); }, defaultExpanded: {} });
      body = h('div', { className: 'sh-split' }, h('div', { className: 'sh-split-main' }, table), deep && page === 'processes' && h(DetailPane, { title: cur.name, subtitle: cur.exe + ' \u00b7 PID ' + cur.pid, tab: tab, onTab: setTab }, detail(cur, tab, parentOf(rows, cur.id))));
    } else if (page === 'performance') {
      var R = { cpu: { name: 'CPU', sub: '16 cores \u00b7 32 threads', val: fmt(totals.cpu, 0) + '%  4.21 GHz', scale: '100%' }, mem: { name: 'Memory', sub: '64.0 GB DDR5', val: fmt(totals.mem * 0.64, 1) + ' / 64.0 GB', scale: '64.0 GB' }, disk: { name: 'Disk 0 (C:)', sub: 'NVMe SSD', val: fmt(totals.disk, 0) + '%', scale: '100%' }, net: { name: 'Ethernet', sub: '2.5 Gbps', val: 'S ' + fmt(totals.net * 0.08, 1) + '  R ' + fmt(totals.net * 0.9, 1) + ' Mbps', scale: '100 Mbps' }, gpu: { name: 'GPU 0', sub: 'Discrete graphics', val: fmt(totals.gpu, 0) + '%  54 \u00b0C', scale: '100%' } };
      var r = R[perf];
      var kv = function (items) { return h(PropertyList, { items: items.map(function (x) { return { label: x[0], value: x[1] }; }) }); };
      var more = { cpu: [['Programs', '22.4%'], ['Windows', '4.2%'], ['Drivers', '0.3% (interrupts and DPCs)'], ['Switches', fmt(48210 + Math.round(noise(3, tick) * 9000)) + ' a second'], ['Interrupts', fmt(21044 + Math.round(noise(4, tick) * 4000)) + ' a second']], mem: [['Committed', '48.1 GB'], ['Limit', '74.0 GB with the page file'], ['Compressed', '0.9 GB held in less space'], ['Slot 2', '32 GB'], ['Slot 4', '32 GB']], disk: [['Reads', '1,840 a second'], ['Writes', '312 a second'], ['Waiting', '2 right now'], ['C:', '412 GB free of 931 GB']], net: [['IPv4', '192.0.2.10'], ['Router', '192.0.2.1'], ['DNS', '192.0.2.1'], ['Problems', 'None']], gpu: [['3D', '31.2%'], ['Video decode', '8.0%'], ['Copy', '2.1%'], ['Power', '38% of its limit']] };
      body = h('div', { className: 'sh-split' }, h('div', { className: 'sh-perf' }, h('div', { className: 'sh-perf-list' }, Object.keys(R).map(function (k) { return h(PerfCard, { key: k, name: R[k].name, value: R[k].val, tone: k, data: H[k].slice(), active: perf === k, onClick: function () { setPerf(k); } }); })),
        h('div', { className: 'sh-perf-main' }, h('div', { className: 'sh-perf-head' }, h('span', { className: 'title' }, r.name), h('span', { className: 'caption sh-muted' }, r.sub), h('span', { className: 'num-xl sh-perf-big' }, fmt(totals[perf], 0) + '%')),
          h(Graph, { label: r.name + ' use over 60 seconds', caption: 'Use', scale: r.scale, height: 220, series: [{ tone: perf, data: H[perf].slice() }].concat(deep && perf === 'cpu' ? [{ tone: 'cpu', data: H.cpu.map(function (v) { return v * 0.28; }), lineOnly: true, dashed: true }] : []) }),
          h(StatGrid, { columns: 4, items: [{ label: 'Use', value: fmt(totals[perf], 0), unit: '%' }, { label: 'Speed', value: '4.21', unit: 'GHz' }, { label: 'Processes', value: fmt(count(rows) + 168) }, { label: 'Up time', value: '2:14:07:55' }] }))),
        deep && h('section', { className: 'sh-detail', 'aria-label': 'Details for ' + r.name }, h('header', { className: 'sh-detail-head' }, h('span', { className: 'sh-detail-title' }, h('span', { className: 'title' }, r.name), h('span', { className: 'caption sh-muted' }, r.sub))),
          h('div', { className: 'sh-detail-body' }, perf === 'cpu' && h(CoreGrid, { columns: 8, values: Array.from({ length: 32 }, function (_, i) { return clamp(totals.cpu * (0.3 + noise(i + 7, tick) * 1.6), 1, 100); }) }), kv(more[perf]))));
    } else if (page === 'startup') {
      body = h(DataTable, { label: 'Startup apps', density: 'regular', columns: [{ key: 'name', title: 'Name', w: 'minmax(180px, 1.2fr)' }, { key: 'publisher', title: 'Publisher', w: '140px', muted: true }, { key: 'status', title: 'Status', w: '110px', tag: true }, { key: 'impact', title: 'Start-up impact', w: '120px' }].concat(deep ? [{ key: 'source', title: 'Source', w: '140px', code: true }, { key: 'cmd', title: 'Command line', w: 'minmax(220px, 2fr)', code: true }] : []), rows: demo.startup });
    } else if (page === 'services') {
      body = h(DataTable, { label: 'Services', columns: [{ key: 'name', title: 'Name', w: 'minmax(140px, 1fr)' }, { key: 'pid', title: 'PID', w: '64px', num: true, raw: true }, { key: 'desc', title: 'Description', w: 'minmax(160px, 1.4fr)', muted: true }, { key: 'status', title: 'Status', w: '110px', tag: true }, { key: 'group', title: 'Group', w: 'minmax(120px, 1fr)', muted: true }].concat(deep ? [{ key: 'start', title: 'Start type', w: '160px' }] : []), rows: demo.services });
    } else if (page === 'settings') {
      body = h('div', { className: 'sh-settings' }, h('div', { className: 'title' }, 'Theme'), h(ThemePicker, { value: p.theme, onChange: p.onTheme }), h(Toggle, { label: 'Replace Task Manager', description: 'Ctrl+Shift+Esc, Ctrl+Alt+Del and the taskbar menu open Saihai. Asks for administrator once.', checked: true }), h(Toggle, { label: 'Start in Deep mode', description: 'Otherwise Saihai opens the way you left it.', checked: deep, onChange: setDeep }));
    } else {
      body = h('div', { className: 'sh-empty body sh-muted' }, page === 'history' ? 'App history lists CPU time and network use per app since the last reset.' : 'Users lists each signed-in session with the processes it owns.');
    }
    var title = (PAGES.filter(function (x) { return x.id === page; })[0] || { label: 'Settings' }).label;
    return h('div', { className: cx('sh-window', deep && 'is-deep', deep && (page === 'processes' || page === 'performance') && 'has-inspector'), style: { height: p.height || 620 } },
      h(TitleBar, { elevated: deep }, h(SearchField, { value: filter, onChange: setFilter })),
      h('div', { className: 'sh-window-body' }, h(NavRail, { value: page, onChange: setPage, open: p.railOpen }),
        h('main', { className: 'sh-window-main' },
          h(CommandBar, { title: title, deep: deep, onDeep: setDeep },
            h(Button, { icon: 'run', size: 'sm', kbd: 'Alt+N' }, 'Run new task'),
            (page === 'processes' || page === 'details') && h(Button, { icon: 'end', size: 'sm', kbd: 'Del', onClick: function () { setDialog(true); } }, 'End task'),
            (page === 'processes' || page === 'details') && h(Button, { icon: 'eco', size: 'sm', variant: 'ghost' }, 'Efficiency mode'),
            deep && h(IconButton, { icon: 'target', label: 'Find the process that owns a window', size: 'sm' }), deep && h(IconButton, { icon: 'handle', label: 'Find a handle or DLL (Ctrl+Shift+F)', size: 'sm' }),
            h(IconButton, { icon: paused ? 'play' : 'pause', label: paused ? 'Resume updates (Space)' : 'Pause updates (Space)', size: 'sm', active: paused, onClick: function () { setPaused(!paused); } })),
          h('div', { className: 'sh-window-content' }, body))),
      h(StatusBar, { paused: paused, left: [{ label: 'Processes', value: fmt(count(rows) + 168) }, { label: 'CPU', value: fmt(totals.cpu, 0) + '%' }, { label: 'Memory', value: fmt(totals.mem, 0) + '%' }].concat(deep ? [{ label: 'Commit', value: '41.2 / 73.9 GB' }, { label: 'Threads', value: fmt(3412) }, { label: 'Handles', value: fmt(118204) }] : []), right: [{ label: 'Update', value: '1.0 s' }, { label: 'Saihai', value: '0.2%  11 MB' }] }),
      dialog && h(Dialog, { inline: true, icon: 'warn', tone: 'warn', title: 'End ' + cur.name + '?', actions: [h(Button, { key: 'c', variant: 'ghost', onClick: function () { setDialog(false); } }, 'Cancel'), h(Button, { key: 'e', variant: 'danger', icon: 'end', onClick: function () { setDialog(false); } }, 'End task')] }, 'Unsaved work in ', h('span', { className: 'code' }, cur.exe), ' (PID ' + cur.pid + ') will be lost.'));
  }
  // One entry in the inspector: the name first, what it means beneath, one figure at the right.
  function Two(a, b, c, k) { return h('li', { key: k, className: 'sh-two' }, h('span', { className: 'sh-two-name body' }, a), c && h('span', { className: 'num' }, c), h('span', { className: 'sh-two-sub caption sh-muted' }, b)); }
  function listOf(title, rows) { return h('section', { key: title }, h('h4', { className: 'body-strong sh-insp-head' }, title + ' (' + rows.length + ')'), h('ul', { className: 'sh-two-list' }, rows)); }
  function detail(cur, tab, parent) {
    var fold = function (p) { var i = p.lastIndexOf('\\'); return [p.slice(i + 1), p.slice(0, i)]; };
    if (tab === 'threads') {
      var th = function (busy) { return demo.threads.filter(function (t) { return (t.cpu > 0) === busy; }).map(function (t) { return Two('Started in ' + t.start.split('!')[0], (busy ? 'Running' : 'Waiting for work') + ' \u00b7 ID ' + t.tid, busy && fmt(t.cpu, 1) + '%', t.tid); }); };
      return [listOf('Busy', th(true)), listOf('Idle', th(false))];
    }
    if (tab === 'modules') {
      var md = function (win) { return demo.modules.filter(function (m) { return (m.path.indexOf('C:\\Windows') === 0) === win; }).map(function (m) { return Two(m.name, fold(m.path)[1], m.size, m.name); }); };
      return [listOf('From the app and others', md(false)), listOf('From Windows', md(true))];
    }
    if (tab === 'handles') {
      var hd = function (t) { return demo.handles.filter(function (x) { return t.indexOf(x.type) >= 0; }).map(function (x) { var f = fold(x.name); return Two(f[0], f[1] || x.type, null, x.handle); }); };
      return [listOf('Files and folders', hd(['File'])), listOf('Registry keys', hd(['Key'])), listOf('Shared objects', hd(['Section', 'Mutant', 'Thread'])), h('p', { key: 'n', className: 'body sh-muted' }, '212 more have no name, so there is nothing to show for them.')];
    }
    if (tab === 'network') {
      var port = function (a) { return a.slice(a.lastIndexOf(':') + 1); };
      return [listOf('Connections', demo.connections.filter(function (c) { return c.state; }).map(function (c) { return Two(c.remote, 'Connected \u00b7 ' + c.proto + ' \u00b7 from port ' + port(c.local), null, c.local); })),
        listOf('Waiting for connections', demo.connections.filter(function (c) { return !c.state; }).map(function (c) { return Two('Port ' + port(c.local), c.proto + ' \u00b7 any address', null, c.local); }))];
    }
    var hist = demo.history(cur.pid % 97, 60, clamp(cur.cpu, 4, 60), 12);
    return [h('div', { key: 's', className: 'sh-insp-say body' }, h('p', null, 'Started 2 minutes ago' + (parent ? ' by ' + parent.exe : '') + '.'), h('p', null, (cur.user === 'SYSTEM' ? 'Runs as SYSTEM, with' : 'Runs as you, ' + (cur.elevated ? 'with' : 'without')) + ' administrator rights.'),
        h('p', { className: 'sh-insp-sign' }, h(Icon, { name: cur.signed === false ? 'warn' : 'shield-check', size: 16, className: cur.signed === false ? 'sh-warn' : 'sh-ok' }), cur.signed === false ? 'Not signed, so nothing proves who made it.' : 'Signed by ' + cur.publisher + '.')),
      h(StatGrid, { key: 'f', columns: 4, items: [{ label: 'CPU', value: fmt(cur.cpu, 1) + '%' }, { label: 'Memory', value: fmt(cur.mem, 0), unit: 'MB' }, { label: 'Threads', value: fmt(cur.threads || 8) }, { label: 'Handles', value: fmt(cur.handles || 240) }] }),
      h(Graph, { key: 'g', label: 'CPU of ' + cur.name + ' over the last minute', caption: 'CPU, last minute', scale: '100%', height: 84, series: [{ tone: 'cpu', data: hist }] }),
      h('h4', { key: 'h', className: 'body-strong sh-insp-head' }, 'File'),
      h(PropertyList, { key: 'p', items: [{ label: 'Made by', value: cur.publisher }, { label: 'Trust level', value: cur.integrity }, { label: 'Started with', value: cur.cmd || 'Windows does not say', code: !!cur.cmd }] })];
  }

  window.Saihai = { Logo: Logo, Icon: Icon, Button: Button, IconButton: IconButton, Toggle: Toggle, DeepSwitch: DeepSwitch, Checkbox: Checkbox, Segmented: Segmented, Tabs: Tabs, SearchField: SearchField, Kbd: Kbd, Tag: Tag, Meter: Meter, HeatCell: HeatCell, Sparkline: Sparkline, Graph: Graph, CoreGrid: CoreGrid, PerfCard: PerfCard, StatGrid: StatGrid, ProcessTable: ProcessTable, DataTable: DataTable, PropertyList: PropertyList, DetailPane: DetailPane, TitleBar: TitleBar, NavRail: NavRail, CommandBar: CommandBar, StatusBar: StatusBar, Menu: Menu, Dialog: Dialog, Tip: Tip, ThemePicker: ThemePicker, TrayMeter: TrayMeter, Installer: Installer, App: App,
    icons: Object.keys(ICONS), themes: THEMES, pages: PAGES, columns: COLS, standardColumns: STANDARD_COLS, deepColumns: DEEP_COLS, detailsColumns: DETAILS_COLS, detail: detail, detailTabs: DETAIL_TABS, heatLevel: heatLevel, demo: demo };
})();
