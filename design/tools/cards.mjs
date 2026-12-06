// Writes each component's preview.html and README.md, plus components/index.d.ts.
// node design/tools/cards.mjs
import { writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', 'project', 'components');

// name, group, height, demo (body of Demo()), types, guide. `page` marks a full-window mock-up.
const C = [
  { name: 'Logo', group: 'Brand', height: 120,
    demo: `return h('div',{className:'sh-row',style:{gap:32}}, h(S.Logo,{size:40}), h(S.Logo,{variant:'short',size:28}), h(S.Logo,{variant:'kanji',size:26}), h(S.Logo,{variant:'mark',size:32}), h(S.Logo,{variant:'mark',size:16}), h('span',{className:'sh-muted'}, h(S.Logo,{variant:'mark',size:24,mono:true})));`,
    types: `export interface LogoProps { variant?: 'lockup' | 'short' | 'kanji' | 'mark'; size?: number; mono?: boolean }`,
    guide: `The Saihai mark and wordmark: a commander's baton whose paper tassel hangs as four bars.

Provide \`variant\` (\`lockup\` = mark, 采配 and Saihai; \`short\` = mark and 采配; \`kanji\` = 采配 alone, in \`accent-ink\`; \`mark\` alone), \`size\` in px (the mark's height) and \`mono\` to draw it in the current text colour.

- Use \`kanji\` at 17px in the title bar, with nothing beside it, \`mark\` at 16px for the tray and taskbar, \`lockup\` on About and the installer.
- The stick is \`ink\`, the tassel is \`accent\`. Use \`mono\` on any fill that is not \`bg\`, \`surface\` or \`surface-raised\`.
- Keep the four bar lengths as drawn (17, 11, 21, 8). Do not animate them outside the installer.
- Never set the name in a theme's title face; the wordmark is always \`font-display\`.` },
  { name: 'Icon', group: 'Brand', height: 230,
    demo: `return h('div',{style:{display:'grid',gridTemplateColumns:'repeat(auto-fill, minmax(104px, 1fr))',gap:10}}, S.icons.map(function(n){ return h('span',{key:n,className:'sh-row',style:{gap:6,flexWrap:'nowrap'}}, h(S.Icon,{name:n,size:16}), h('span',{className:'caption sh-muted'},n)); }));`,
    types: `export interface IconProps { name: string; size?: number; label?: string; className?: string }`,
    guide: `One of Saihai's own line icons, drawn on a 24 grid with a 1.75 stroke and round joins.

Provide \`name\` (see \`Saihai.icons\`), \`size\` (16 in rows and buttons, 18 in the rail, 12 inside tags) and \`label\` when the icon stands alone.

- Icons take the text colour. Never fill them with a resource colour.
- An icon that carries meaning alone (elevated, unsigned) needs \`label\`; next to its word, leave it out.
- No emoji and no second icon set. A missing glyph is drawn in the same grid and added to the bundle.` },
  { name: 'Button', group: 'Controls', height: 110,
    demo: `return h('div',{className:'sh-stack'}, h('div',{className:'sh-row'}, h(S.Button,{variant:'primary',icon:'run'},'Run new task'), h(S.Button,{icon:'end',kbd:'Del'},'End task'), h(S.Button,{variant:'ghost',icon:'eco'},'Efficiency mode'), h(S.Button,{variant:'danger',icon:'end'},'End process tree'), h(S.Button,{disabled:true},'Disabled')), h('div',{className:'sh-row'}, h(S.Button,{size:'sm',icon:'run',kbd:'Alt+N'},'Run new task'), h(S.Button,{size:'sm',icon:'dump'},'Create dump file'), h(S.Button,{size:'sm',variant:'ghost',icon:'open'},'Open file location')));`,
    types: `export interface ButtonProps { variant?: 'primary' | 'secondary' | 'ghost' | 'danger'; size?: 'sm' | 'md'; icon?: string; kbd?: string; disabled?: boolean; title?: string; onClick?: () => void; children?: React.ReactNode }`,
    guide: `A text button, with an optional icon and shortcut hint.

Provide the label as children, a \`variant\`, and \`kbd\` when the action has a key.

- \`sm\` (26px) in the command bar and panes, \`md\` (30px) in dialogs and Settings.
- One \`primary\` per view at most. \`danger\` only on the confirm button of a destructive dialog, never in the command bar.
- Labels are verbs in sentence case: “End task”, “Run new task”. No ellipsis unless a dialog follows.` },
  { name: 'IconButton', group: 'Controls', height: 80,
    demo: `var s=useState(false); return h('div',{className:'sh-row'}, h(S.IconButton,{icon:'pause',label:'Pause updates (Space)',active:s[0],onClick:function(){s[1](!s[0]);}}), h(S.IconButton,{icon:'target',label:'Find the process that owns a window'}), h(S.IconButton,{icon:'handle',label:'Find a handle or DLL'}), h(S.IconButton,{icon:'refresh',label:'Refresh now (F5)'}), h(S.IconButton,{icon:'end',label:'End task',tone:'danger'}), h(S.IconButton,{icon:'copy',label:'Copy',size:'sm'}), h(S.IconButton,{icon:'more',label:'More',disabled:true}));`,
    types: `export interface IconButtonProps { icon: string; label: string; size?: 'sm' | 'md'; active?: boolean; tone?: 'danger'; disabled?: boolean; onClick?: () => void }`,
    guide: `A square button that shows only an icon.

Provide \`icon\` and \`label\`; the label is the tooltip and the accessible name, and it names the key in brackets.

- Use for actions people learn once: pause, refresh, find. A new or rare action gets a Button with a word.
- \`active\` marks a held state (updates paused). It is not a selection.` },
  { name: 'DeepSwitch', group: 'Controls', height: 80,
    demo: `var s=useState(false); return h('div',{className:'sh-row'}, h(S.DeepSwitch,{checked:s[0],onChange:s[1]}), h('span',{className:'caption sh-muted'}, s[0] ? 'Deep: the same list, with the inspector beside it.' : 'Standard: what Task Manager shows.'), h(S.Kbd,null,'Ctrl+D'));`,
    types: `export interface DeepSwitchProps { checked: boolean; onChange: (checked: boolean) => void }`,
    guide: `The switch between Standard and Deep mode, Saihai's signature control.

Provide \`checked\` and \`onChange\`. It sits at the right end of the command bar on every page and answers to Ctrl+D.

- Exactly one per window. Never hide it, never move it, never restyle it per page.
- On is the only \`accent\` fill in the command bar.
- Switching keeps the selection, the sort and the scroll position. See the Modes section for what each mode shows.` },
  { name: 'Toggle', group: 'Controls', height: 130,
    demo: `var a=useState(true), b=useState(false); return h('div',{className:'sh-stack',style:{maxWidth:520}}, h(S.Toggle,{label:'Replace Task Manager',description:'Ctrl+Shift+Esc opens Saihai. Asks for administrator once.',checked:a[0],onChange:a[1]}), h(S.Toggle,{label:'Always on top',checked:b[0],onChange:b[1]}), h(S.Toggle,{label:'Show kernel times',description:'Needs Deep mode.',checked:false,disabled:true}));`,
    types: `export interface ToggleProps { label: string; description?: string; checked: boolean; onChange?: (checked: boolean) => void; disabled?: boolean }`,
    guide: `A labelled on/off switch for a setting that applies at once.

Provide \`label\`, an optional \`description\`, \`checked\` and \`onChange\`.

- Settings only. A choice inside a menu is a checked menu item; a filter is a Checkbox.
- The description says what changes, in one sentence, and names any prompt it causes.` },
  { name: 'Checkbox', group: 'Controls', height: 70,
    demo: `var a=useState(true), b=useState(false); return h('div',{className:'sh-row'}, h(S.Checkbox,{label:'Show processes from all users',checked:a[0],onChange:a[1]}), h(S.Checkbox,{label:'Verify signatures',checked:b[0],onChange:b[1]}), h(S.Checkbox,{label:'Unavailable',checked:false,disabled:true}));`,
    types: `export interface CheckboxProps { label: string; checked: boolean; onChange?: (checked: boolean) => void; disabled?: boolean }`,
    guide: `A check box for a filter or an option in a list.

Provide \`label\`, \`checked\` and \`onChange\`.

- Use in the column chooser, the installer's options and filter rows.
- The label states the on condition (“Show processes from all users”).` },
  { name: 'Segmented', group: 'Controls', height: 70,
    demo: `var a=useState('regular'), b=useState('1'); return h('div',{className:'sh-row'}, h(S.Segmented,{label:'Density',value:a[0],onChange:a[1],options:[{value:'compact',label:'Compact'},{value:'regular',label:'Regular'},{value:'cozy',label:'Cozy'}]}), h(S.Segmented,{label:'Update speed',value:b[0],onChange:b[1],options:[{value:'0.5',label:'0.5 s'},{value:'1',label:'1 s'},{value:'2',label:'2 s'},{value:'5',label:'5 s'},{value:'0',label:'Paused',icon:'pause'}]}));`,
    types: `export interface SegmentedProps<V = string> { label: string; options: { value: V; label: string; icon?: string }[]; value: V; onChange?: (value: V) => void }`,
    guide: `A row of two to five exclusive choices.

Provide \`label\` (for assistive tech), \`options\`, \`value\` and \`onChange\`.

- Use for density, update speed and graph span. More than five choices is a menu.
- Options are nouns or values, never sentences.` },
  { name: 'Tabs', group: 'Controls', height: 70,
    demo: `var s=useState('threads'); return h(S.Tabs,{label:'Detail',value:s[0],onChange:s[1],tabs:S.detailTabs.map(function(t,i){ return Object.assign({},t,{count:[null,34,410,212,2,null,null][i]}); })});`,
    types: `export interface TabItem { id: string; label: string; icon?: string; count?: number }\nexport interface TabsProps { label: string; tabs: TabItem[]; value: string; onChange?: (id: string) => void }`,
    guide: `Tabs for the views of one object: the inspector in Deep mode and a process's property sheet.

Provide \`tabs\`, \`value\` and \`onChange\`; \`count\` shows how many items a tab holds.

- Pages of the app live in the NavRail, never in Tabs.
- Order is fixed (Image, Threads, Handles, Modules, Network, Security, Environment) so Ctrl+1 to Ctrl+7 stay put.` },
  { name: 'SearchField', group: 'Controls', height: 70,
    demo: `var s=useState(''), t=useState('rustc'); return h('div',{className:'sh-row',style:{flexWrap:'nowrap'}}, h(S.SearchField,{value:s[0],onChange:s[1]}), h(S.SearchField,{value:t[0],onChange:t[1]}));`,
    types: `export interface SearchFieldProps { value: string; onChange?: (value: string) => void; placeholder?: string; label?: string; kbd?: string }`,
    guide: `The filter box in the title bar.

Provide \`value\` and \`onChange\`. It filters the current page as you type; there is no submit.

- One per window, centred in the title bar, focused by Ctrl+F.
- It matches name, executable, PID and publisher. In Deep mode it also matches command line, handle names and module paths, and the placeholder says so.
- Esc clears it first, then leaves it.` },
  { name: 'Kbd', group: 'Controls', height: 60,
    demo: `return h('div',{className:'sh-row'}, h(S.Kbd,null,'Ctrl'), h(S.Kbd,null,'Shift'), h(S.Kbd,null,'Esc'), h('span',{className:'sh-muted'},'opens Saihai'), h(S.Kbd,null,'Ctrl+D'), h('span',{className:'sh-muted'},'Deep mode'));`,
    types: `export interface KbdProps { children?: React.ReactNode }`,
    guide: `A key cap for naming a shortcut in running text.

Provide the key name as children, written as on the keyboard: Ctrl, Shift, Esc, Del, F5.

- In menus and buttons use their own \`kbd\` prop instead; Kbd is for Settings, first-run and the installer.` },
  { name: 'Tag', group: 'Data', height: 100,
    demo: `return h('div',{className:'sh-stack'}, h('div',{className:'sh-row'}, ['eco','suspended','hung','elevated','signed','unsigned','running','stopped','enabled','disabled','danger'].map(function(k){ return h(S.Tag,{key:k,kind:k}); })), h('div',{className:'sh-row'}, ['system','service','packaged','managed'].map(function(k){ return h(S.Tag,{key:k,kind:k}); }), h('span',{className:'caption sh-muted'},'Deep mode kinds')));`,
    types: `export type TagKind = 'eco' | 'suspended' | 'hung' | 'elevated' | 'signed' | 'unsigned' | 'running' | 'stopped' | 'enabled' | 'disabled' | 'danger' | 'system' | 'service' | 'packaged' | 'managed';\nexport interface TagProps { kind?: TagKind; tone?: 'muted' | 'ok' | 'warn' | 'danger' | 'accent'; icon?: string; title?: string; children?: React.ReactNode }`,
    guide: `A small outlined label for a state or a kind of process.

Provide \`kind\` for a built-in tag, or \`tone\`, \`icon\` and children for your own.

- A state tag always carries its word; colour is never the only signal.
- Kind tags (SYS, SVC, APPX, .NET) appear on the Details page in Deep mode only, after the executable name.
- At most two tags on a row. Tags are outlined, never filled, so heat cells stay the loudest thing in the table.` },
  { name: 'HeatCell', group: 'Data', height: 90,
    demo: `return h('div',{style:{display:'grid',gridTemplateColumns:'repeat(6, 92px)',gap:2,height:28}}, [[0,0],[2.1,2],[14.6,15],[38.2,38],[61.4,61],[97.3,97]].map(function(v,i){ return h(S.HeatCell,{key:i,value:v[0],share:v[1],unit:'%'}); }));`,
    types: `export interface HeatCellProps { value: number; share?: number; level?: 0 | 1 | 2 | 3 | 4; dec?: number; unit?: string; heat?: boolean; blankZero?: boolean }`,
    guide: `A number in a table cell whose ground warms with load.

Provide \`value\` and \`share\` (the value as 0 to 100 of the column's scale); or set \`level\` yourself.

- Steps: under 5% no fill, then \`heat-1\` (5), \`heat-2\` (25), \`heat-3\` (50), \`heat-4\` (80 and up).
- Text is \`ink\` on steps 1 to 3 and \`on-heat\` on step 4. A zero is \`ink-faint\`.
- Heat can be turned off (\`heat={false}\`) in Settings; the numbers stay.
- Never use heat grounds outside table cells and column totals.` },
  { name: 'Meter', group: 'Data', height: 130,
    demo: `return h('div',{className:'sh-stack',style:{maxWidth:420,alignItems:'stretch'}}, h(S.Meter,{label:'CPU',tone:'cpu',value:37}), h(S.Meter,{label:'Memory',tone:'mem',value:62,text:'39.7 GB'}), h(S.Meter,{label:'Disk 0',tone:'disk',value:8}), h(S.Meter,{label:'GPU 0',tone:'gpu',value:91}));`,
    types: `export type Resource = 'cpu' | 'mem' | 'disk' | 'net' | 'gpu';\nexport interface MeterProps { value: number; tone?: Resource; label?: string; text?: string; showValue?: boolean }`,
    guide: `A horizontal bar for one share of a whole.

Provide \`value\` (0 to 100), \`tone\` (the resource) and a \`label\`; \`text\` replaces the percent.

- The fill is a resource colour on \`graph-bg\`; the label and value are \`ink\`.
- Use in the Users page, the mini view and tooltips. In tables use HeatCell.` },
  { name: 'Sparkline', group: 'Data', height: 80,
    demo: `return h('div',{className:'sh-row'}, ['cpu','mem','disk','net','gpu'].map(function(t,i){ return h('span',{key:t,style:{background:'var(--graph-bg)',border:'1px solid var(--line)',padding:1}}, h(S.Sparkline,{tone:t,data:S.demo.history(i+1,40,40,24),width:96,height:32})); }));`,
    types: `export interface SparklineProps { data: number[]; tone?: Resource; max?: number; width?: number; height?: number }`,
    guide: `A tiny line graph with no axes.

Provide \`data\` (oldest first), \`tone\` and \`max\` (default 100).

- Always place it in a \`graph-bg\` well with a \`line\` edge.
- It shows shape, not values: pair it with the current number in \`num\`.` },
  { name: 'Graph', group: 'Data', height: 260,
    demo: `return h(S.Graph,{label:'CPU use over 60 seconds',caption:'% Utilization',height:220,series:[{tone:'cpu',data:S.demo.history(1,60,38,22)},{tone:'cpu',data:S.demo.history(6,60,12,6),lineOnly:true,dashed:true}]});`,
    types: `export interface GraphSeries { tone: Resource; data: number[]; lineOnly?: boolean; dashed?: boolean }\nexport interface GraphProps { series: GraphSeries[]; label: string; max?: number; caption?: string; scale?: string; span?: string; height?: number; gridX?: number; gridY?: number }`,
    guide: `The performance graph: one or two series over time on a gridded well.

Provide \`series\`, a \`label\` for assistive tech, the \`caption\` (what is measured), \`scale\` (the top of the axis) and \`span\` (the time shown).

- Newest data is at the right edge. The graph scrolls one sample per update; it never eases between samples.
- A second series is \`lineOnly\` and \`dashed\` (kernel time under CPU, send under receive) so the two differ by more than colour.
- Corner labels sit on the well in \`graph-ink\`. Nothing else is written on a graph.` },
  { name: 'CoreGrid', group: 'Data', height: 130,
    demo: `return h(S.CoreGrid,{columns:16,values:Array.from({length:32},function(_,i){ return [12,8,64,97,33,5,18,41,72,9,3,26,88,14,7,51][i%16] * (i<16?1:0.6); })});`,
    types: `export interface CoreGridProps { values: number[]; columns?: number; tone?: Resource; label?: string }`,
    guide: `One small meter per logical processor.

Provide \`values\` (0 to 100 each) and \`columns\`.

- Deep mode only, under the CPU graph. Standard mode shows the overall graph alone.
- Use 8 columns up to 16 processors, 16 beyond that. Each tile names its index and its percent beneath the well.` },
  { name: 'PerfCard', group: 'Data', height: 150,
    demo: `var s=useState('cpu'); var R=[['cpu','CPU','37%  4.21 GHz'],['mem','Memory','39.7 / 64.0 GB'],['net','Ethernet','S 1.4  R 16.2 Mbps']]; return h('div',{style:{width:236}}, R.map(function(r,i){ return h(S.PerfCard,{key:r[0],name:r[1],value:r[2],tone:r[0],data:S.demo.history(i+1,40,40,20),active:s[0]===r[0],onClick:function(){s[1](r[0]);}}); }));`,
    types: `export interface PerfCardProps { name: string; value: string; sub?: string; tone: Resource; data: number[]; max?: number; active?: boolean; onClick?: () => void }`,
    guide: `One resource in the Performance page's left list: a sparkline, its name and its current value.

Provide \`name\`, \`value\`, \`tone\`, \`data\` and \`active\`; \`sub\` adds the hardware line in Deep mode.

- One card per device, in the order CPU, Memory, disks, network adapters, GPUs.
- The active card uses \`accent-soft\`; its sparkline keeps its resource colour.` },
  { name: 'StatGrid', group: 'Data', height: 170,
    demo: `return h('div',{className:'sh-stack',style:{alignItems:'stretch'}}, h(S.StatGrid,{columns:4,items:[{label:'Utilization',value:'37',unit:'%'},{label:'Speed',value:'4.21',unit:'GHz'},{label:'Processes',value:'183'},{label:'Up time',value:'2:14:07:55'}]}), h(S.StatGrid,{dense:true,columns:3,items:[{label:'Threads',value:'3,412'},{label:'Handles',value:'118,204'},{label:'Context switches / s',value:'48,210'},{label:'Kernel time',value:'4.2',unit:'%'},{label:'DPC time',value:'0.3',unit:'%'},{label:'Virtualization',value:'Enabled'}]}));`,
    types: `export interface StatItem { label: string; value: string; unit?: string }\nexport interface StatGridProps { items: StatItem[]; columns?: number; dense?: boolean }`,
    guide: `Labelled figures under a graph.

Provide \`items\`; \`dense\` switches to one-line rows in a bordered panel.

- The open form holds the four figures everyone reads. The \`dense\` form holds everything else and appears in Deep mode only.
- Values are strings you have already formatted; units go in \`unit\` so they set smaller.` },
  { name: 'ProcessTable', group: 'Tables', height: 420,
    demo: `var sel=useState('kit'), sort=useState({col:'cpu',dir:'desc'}); return h('div',{className:'sh-panel',style:{height:380,display:'flex',overflow:'hidden'}}, h(S.ProcessTable,{rows:S.demo.processes,grouped:true,totals:{cpu:71,mem:62,disk:12,net:18,gpu:86},sort:sort[0],onSort:sort[1],selected:sel[0],onSelect:sel[1],units:false}));`,
    types: `export interface ProcessRow { id: string; name: string; exe?: string; pid: number; group?: 'app' | 'bg' | 'win'; kind?: 'system' | 'service' | 'packaged' | 'managed'; status?: 'eco' | 'suspended' | 'hung' | ''; cpu: number; mem: number; disk?: number; net?: number; gpu?: number; threads?: number; handles?: number; user?: string; integrity?: string; publisher?: string; signed?: boolean; elevated?: boolean; cmd?: string; flash?: 'new' | 'gone' | null; children?: ProcessRow[] }\nexport type ColumnId = 'name' | 'status' | 'pid' | 'cpu' | 'mem' | 'disk' | 'net' | 'gpu' | 'threads' | 'handles' | 'user' | 'integrity' | 'publisher' | 'cmd';\nexport interface Sort { col: ColumnId; dir: 'asc' | 'desc' }\nexport interface ProcessTableProps { rows: ProcessRow[]; deep?: boolean; grouped?: boolean; columns?: ColumnId[]; totals?: Partial<Record<Resource, number>> | null; scales?: Partial<Record<Resource, number>>; sort?: Sort; onSort?: (sort: Sort) => void; selected?: string; onSelect?: (id: string) => void; onEnd?: (row: ProcessRow, tree: boolean) => void; onMenu?: (row: ProcessRow, event: React.MouseEvent) => void; filter?: string; density?: 'compact' | 'regular' | 'cozy'; heat?: boolean; units?: boolean; defaultExpanded?: Record<string, boolean>; maxHeight?: number; label?: string }`,
    guide: `The process list: sortable columns, heat cells, groups and trees, in the same places in both modes.

Provide \`rows\` (each with \`children\` for its tree), \`sort\`/\`onSort\`, \`selected\`/\`onSelect\`, and \`totals\` to show each resource's overall percent above its column title. Set \`grouped\` for Apps / Background processes / Windows processes, add \`deep\` for PIDs and executable names, or use \`deep\` without \`grouped\` for the flat Details page. Give it a container with a fixed height; it scrolls itself.

- Standard columns: Name, Status, CPU, Memory, Disk, Network, GPU. Deep adds PID at the end of the Name column and the executable after the name; nothing else moves. The wide columns (Threads, Handles, User, Integrity, Verified signer, Command line) are on the Details page. People may add, remove and reorder columns in either mode; each mode remembers its own set.
- Rows are a fixed height (\`row-h\` in both modes, \`row-h-compact\` on Details) so 2,000 processes virtualize. Never wrap a cell.
- Numbers are right-aligned \`num\`. Name is the only column that grows.
- A sort never moves the selected row out from under the pointer: while the pointer is over the table, order is held and re-applied when it leaves.
- Keys: Up/Down move, Right/Left open and close a tree, Del ends the task, Shift+Del ends the tree.
- Deep mode flashes a row \`flash-new\` when its process starts and \`flash-gone\` (struck through) for one second before it leaves.` },
  { name: 'DataTable', group: 'Tables', height: 200,
    demo: `return h('div',{className:'sh-panel',style:{overflow:'hidden'}}, h(S.DataTable,{label:'Services',columns:[{key:'name',title:'Name',w:'minmax(120px,1fr)'},{key:'pid',title:'PID',w:'64px',num:true,raw:true},{key:'desc',title:'Description',w:'minmax(140px,1.4fr)',muted:true},{key:'status',title:'Status',w:'110px',tag:true},{key:'start',title:'Start type',w:'170px'}],rows:S.demo.services}));`,
    types: `export interface DataColumn { key: string; title: string; w?: string; num?: boolean; raw?: boolean; dec?: number; code?: boolean; muted?: boolean; tag?: boolean; heat?: boolean; scale?: number; unit?: string }\nexport interface DataTableProps { label: string; columns: DataColumn[]; rows: Record<string, any>[]; selected?: number; onSelect?: (index: number) => void; density?: 'compact' | 'regular' | 'cozy'; maxHeight?: number }`,
    guide: `A flat table for everything that is not the process list: services, startup apps, threads, handles, modules, connections.

Provide \`label\`, \`columns\` (each with a \`key\`, a \`title\` and a CSS grid width \`w\`) and \`rows\`.

- Mark number columns \`num\`, paths and addresses \`code\`, state columns \`tag\` (the cell value is a Tag kind).
- Compact density by default, since these lists are long.
- It shares every rule of ProcessTable: fixed row height, no wrapping, right-aligned numbers.` },
  { name: 'PropertyList', group: 'Tables', height: 200,
    demo: `return h('div',{className:'sh-panel'}, h(S.PropertyList,{items:[{label:'Path',value:'C:\\\\Users\\\\user\\\\.rustup\\\\toolchains\\\\stable\\\\bin\\\\rustc.exe',code:true,copy:true},{label:'Command line',value:'rustc --crate-name saihai --edition=2024 crates\\\\saihai\\\\src\\\\main.rs -C opt-level=3',code:true,copy:true},{label:'Signer',value:'The Rust Project',tag:'unsigned'},{label:'Parent',value:'cargo.exe (15532)'},{label:'Started',value:'Today 14:02:11'}]}));`,
    types: `export interface PropertyItem { label: string; value: React.ReactNode; code?: boolean; copy?: boolean; tag?: TagKind; tone?: 'ok' | 'warn' | 'danger' | 'muted' }\nexport interface PropertyListProps { items: PropertyItem[] }`,
    guide: `Label and value pairs for one object, as in the Image and Security tabs.

Provide \`items\`; set \`code\` for paths and command lines and \`copy\` to add a copy button.

- Long values wrap here (the one place they may), so a full command line is always readable.
- Labels are nouns in sentence case with no colon.` },
  { name: 'DetailPane', group: 'Tables', height: 560,
    demo: `var t=useState('overview'); var cur=S.demo.processes[0]; return h('div',{className:'sh-panel',style:{overflow:'hidden',width:394}}, h(S.DetailPane,{title:cur.name,subtitle:cur.exe+' \\u00b7 PID '+cur.pid,tab:t[0],onTab:t[1],height:520}, S.detail(cur,t[0])));`,
    types: `export interface DetailPaneProps { title: string; subtitle?: string; tab: string; onTab?: (id: string) => void; tabs?: TabItem[]; height?: number; children?: React.ReactNode }`,
    guide: `The inspector of Deep mode: everything about the selected process, in plain words, to the right of the list.

Provide \`title\` and \`subtitle\` (the executable and PID), the current \`tab\`, \`onTab\`, and the tab's content as children. \`Saihai.detail(row, tab, parent)\` draws each tab with invented data.

- It exists in Deep mode only and follows the selection. It is 392px wide, and the window widens to make room for it, so the list stays where it was.
- **Overview answers in sentences first:** who started it, who it runs as, who signed it. Then four figures, a one-minute graph, and the file.
- **Lists are two lines, never a grid of columns:** the name, then what it means in muted ink, with one figure at the right. Group them by what people look for (Busy / Idle, From the app / From Windows, Files / Registry keys) with a count in each heading.
- Say states in words: “Waiting for work”, not “Wait: WrQueue”. Leave out what has no name, and say how many were left out.
- Shorten a long path in the middle; its end says the most.
- Tabs load on demand: a tab that is not showing costs nothing. See the Performance section.
- A tab that needs rights Saihai lacks says so in one line with a “Restart as administrator” button, never an empty table.` },
  { name: 'TitleBar', group: 'Window', height: 80,
    demo: `var s=useState(''); return h('div',{className:'sh-panel',style:{overflow:'hidden'}}, h(S.TitleBar,{elevated:true}, h(S.SearchField,{value:s[0],onChange:s[1]})));`,
    types: `export interface TitleBarProps { elevated?: boolean; children?: React.ReactNode }`,
    guide: `The custom title bar: 采配 alone at the left, the filter box and the caption buttons.

Provide the SearchField as children; set \`elevated\` when Saihai runs as administrator.

- Height is \`titlebar-h\`. The whole bar drags the window except the filter and the buttons.
- The Administrator tag is the only state shown here.
- Caption buttons follow Windows: minimize, maximize, close; close turns \`danger-fill\` on hover.` },
  { name: 'NavRail', group: 'Window', height: 340,
    demo: `var s=useState('processes'), o=useState(true); return h('div',{className:'sh-row',style:{alignItems:'stretch',height:300}}, h(S.NavRail,{value:s[0],onChange:s[1],open:o[0]}), h(S.NavRail,{value:s[0],onChange:s[1]}), h(S.Button,{size:'sm',variant:'ghost',onClick:function(){o[1](!o[0]);}}, o[0]?'Collapse':'Expand'));`,
    types: `export interface NavItem { id: string; icon: string; label: string }\nexport interface NavRailProps { value: string; onChange?: (id: string) => void; open?: boolean; items?: NavItem[] }`,
    guide: `The page list down the left edge.

Provide \`value\`, \`onChange\` and \`open\` (labels shown). The default items are Task Manager's seven pages in its order, with Settings pinned at the foot.

- Collapsed (\`rail-w\`) by default; it opens to \`rail-w-open\` and remembers.
- Ctrl+Tab and Ctrl+Shift+Tab walk the pages in this order.
- Do not add pages for Deep features: they live in the inspector and on the Details page.` },
  { name: 'CommandBar', group: 'Window', height: 80,
    demo: `var d=useState(false); return h('div',{className:'sh-panel'}, h(S.CommandBar,{title:'Processes',deep:d[0],onDeep:d[1]}, h(S.Button,{icon:'run',size:'sm',kbd:'Alt+N'},'Run new task'), h(S.Button,{icon:'end',size:'sm',kbd:'Del'},'End task'), h(S.Button,{icon:'eco',size:'sm',variant:'ghost'},'Efficiency mode'), h(S.IconButton,{icon:'pause',label:'Pause updates (Space)',size:'sm'})));`,
    types: `export interface CommandBarProps { title: string; deep?: boolean; onDeep?: (deep: boolean) => void; children?: React.ReactNode }`,
    guide: `The bar under the title bar: the page name, the page's actions and the Deep switch.

Provide \`title\`, the actions as children (small Buttons and IconButtons) and \`deep\`/\`onDeep\`.

- Actions keep Task Manager's names and order: Run new task, End task, Efficiency mode. Deep adds its tools after them as icon buttons.
- An action that cannot apply to the selection is disabled, never hidden, so the bar does not jump.` },
  { name: 'StatusBar', group: 'Window', height: 70,
    demo: `return h('div',{className:'sh-panel',style:{overflow:'hidden'}}, h(S.StatusBar,{paused:true,left:[{label:'Processes',value:'183'},{label:'CPU',value:'37%'},{label:'Memory',value:'62%'},{label:'Commit',value:'41.2 / 73.9 GB'}],right:[{label:'Update',value:'1.0 s'},{label:'Saihai',value:'0.2%  11 MB'}]}));`,
    types: `export interface StatusItem { label: string; value: string }\nexport interface StatusBarProps { left?: StatusItem[]; right?: StatusItem[]; paused?: boolean }`,
    guide: `The strip at the window foot with system totals and Saihai's own cost.

Provide \`left\` and \`right\` items and \`paused\`.

- The right end always shows what Saihai itself is using. It is a promise: see the Performance section.
- Deep mode adds Commit, Threads and Handles on the left.` },
  { name: 'Menu', group: 'Overlays', height: 380,
    demo: `return h('div',{className:'sh-row',style:{alignItems:'flex-start'}}, h(S.Menu,{label:'Process',items:[{label:'End task',icon:'end',kbd:'Del'},{label:'End process tree',icon:'tree',kbd:'Shift+Del',danger:true},{label:'Efficiency mode',icon:'eco',checked:false},{separator:true},{label:'Set priority',submenu:true},{label:'Set affinity'},{separator:true},{label:'Open file location',icon:'folder'},{label:'Search online',icon:'globe',kbd:'Ctrl+M'},{label:'Properties',icon:'info',kbd:'Alt+Enter'}]}), h(S.Menu,{label:'Deep',items:[{label:'Suspend',icon:'suspend'},{label:'Restart',icon:'refresh'},{label:'Create dump file',icon:'dump',submenu:true},{label:'Check signature',icon:'shield-check'},{separator:true},{label:'Copy command line',icon:'copy'},{label:'Debug',disabled:true}]}));`,
    types: `export interface MenuItem { label?: string; icon?: string; kbd?: string; danger?: boolean; disabled?: boolean; checked?: boolean; submenu?: boolean; separator?: boolean }\nexport interface MenuProps { label: string; items: MenuItem[]; onPick?: (item: MenuItem) => void; style?: React.CSSProperties }`,
    guide: `The right-click menu of a row.

Provide \`label\` and \`items\`; position it yourself with \`style\`.

- Standard mode shows Task Manager's items in its order. Deep mode appends its own group (Suspend, Restart, Create dump file, Check signature, Copy command line) below a separator.
- Only “End process tree” is \`danger\`. Every destructive item also has a key and a confirm dialog.
- Items that need rights Saihai lacks are disabled with the reason as their tooltip.` },
  { name: 'Dialog', group: 'Overlays', height: 250,
    demo: `return h('div',{style:{position:'relative',height:210}}, h(S.Dialog,{inline:true,icon:'warn',tone:'warn',title:'End process tree?',actions:[h(S.Button,{key:'c',variant:'ghost'},'Cancel'),h(S.Button,{key:'e',variant:'danger',icon:'end'},'End 4 processes')]}, 'Terminal and the 3 processes it started (pwsh.exe, cargo.exe, rustc.exe) will close. Unsaved work will be lost.'));`,
    types: `export interface DialogProps { title: string; icon?: string; tone?: 'ok' | 'warn' | 'danger'; actions: React.ReactNode; inline?: boolean; children?: React.ReactNode }`,
    guide: `A confirm dialog for an action that cannot be undone.

Provide \`title\` (the question), the consequence as children and two \`actions\`: Cancel first, the action second.

- The action button repeats the verb and the count (“End 4 processes”), never “OK” or “Yes”.
- Esc cancels; Enter does not confirm a \`danger\` action.
- Ending a single task from the Apps group needs no dialog. Trees, system processes and anything critical do.` },
  { name: 'Tip', group: 'Overlays', height: 160,
    demo: `return h(S.Tip,{title:'Service Host: Network Service',path:'C:\\\\Windows\\\\system32\\\\svchost.exe -k NetworkService -p',lines:['Dnscache: DNS Client','NlaSvc: Network Location Awareness','TermService: Remote Desktop Services']});`,
    types: `export interface TipProps { title: string; path?: string; lines?: string[]; style?: React.CSSProperties; children?: React.ReactNode }`,
    guide: `The rich tooltip of a row: its name, its full command line and what it hosts.

Provide \`title\`, \`path\` and \`lines\` (services hosted, or the tabs of a browser process).

- It appears after 500 ms over the Name cell, in both modes; this is where Standard mode already tells more than Task Manager.
- Never put actions in it.` },
  { name: 'ThemePicker', group: 'Overlays', height: 180,
    demo: `var s=useState(document.documentElement.getAttribute('data-theme')||'jin'); return h(S.ThemePicker,{value:s[0],onChange:function(t){ s[1](t); document.documentElement.setAttribute('data-theme',t); }});`,
    types: `export interface ThemePickerProps { value: string; onChange?: (id: string) => void; themes?: { id: string; name: string }[] }`,
    guide: `The grid of theme swatches in Settings.

Provide \`value\` and \`onChange\`. Each swatch draws itself in its own theme: its surface, its graph well, the five resource colours and its accent.

- Picking applies at once to the whole window; there is no Apply button.
- Order: the four working themes, then the four fun ones.` },
  { name: 'TrayMeter', group: 'Overlays', height: 90,
    demo: `return h('div',{className:'sh-row',style:{gap:20}}, [16,24,32].map(function(s){ return h('span',{key:s,className:'sh-row',style:{gap:6}}, h(S.TrayMeter,{value:37,size:s}), h(S.TrayMeter,{value:86,size:s,tone:'mem'}), h(S.TrayMeter,{variant:'graph',size:s,data:S.demo.history(1,16,40,30)}), h(S.TrayMeter,{variant:'digits',value:37,size:s})); }));`,
    types: `export interface TrayMeterProps { value: number; size?: number; variant?: 'bar' | 'graph' | 'digits'; tone?: Resource; data?: number[] }`,
    guide: `The notification-area icon: a live CPU meter in 16 pixels.

Provide \`value\` and \`size\` (16, 24 or 32 for the display scale); \`variant\` picks a bar, a mini graph or digits.

- It is optional and off by default; Saihai does not need to stay running to open fast.
- One square, \`graph-bg\` ground, one resource colour. No mark, no badge.` },
  { name: 'Installer', group: 'Screens', height: 440,
    demo: `var k=useState(0); return h('div',{className:'sh-stack'}, h(S.Installer,{key:k[0]}), h(S.Button,{size:'sm',variant:'ghost',icon:'refresh',onClick:function(){k[1](k[0]+1);}},'Replay'));`,
    types: `export interface InstallerProps { step?: 'welcome' | 'options' | 'installing' | 'done'; progress?: number; frozen?: boolean; version?: string }`,
    guide: `The setup window: Welcome, Options, Installing and Ready, with the baton as the progress.

Provide nothing to run it as a demo; in the real installer \`step\` and \`progress\` (0 to 1) come from the work and \`frozen\` stops the demo timer.

- The left stage is a \`graph-bg\` well. The tassel's four bars fill one after another in the CPU, memory, disk and network colours as the four steps complete; the baton sways while work runs and gives one flourish when it finishes.
- Each pane slides in from the right (260 ms). With reduced motion the bars still fill; nothing sways or slides.
- Two clicks from start to finish: Install, then Open Saihai. Options are optional.
- The foot always says what replacing Task Manager does and that it can be undone.` },
  { name: 'ProcessesScreen', group: 'Screens', height: 660, page: true,
    demo: `return h(S.App,{page:'processes',height:620});`,
    guide: `The Processes page in Standard mode: the window people get when they press Ctrl+Shift+Esc.

Composed from TitleBar, NavRail, CommandBar, ProcessTable and StatusBar via \`Saihai.App\`. Flip the Deep switch (or Ctrl+D) in the preview to see the same page in Deep mode.

- Default window 1040 × 620, minimum 720 × 420. Below 860 wide, GPU then Network columns drop first.
- Groups, heat and column totals are on; the inspector is absent.` },
  { name: 'DeepScreen', group: 'Screens', height: 760, page: true,
    demo: `return h(S.App,{page:'processes',deep:true,height:720});`,
    guide: `The Processes page in Deep mode: the same list in the same places, with the inspector beside it.

Composed via \`Saihai.App\` with \`deep\`. The inspector follows the selection; try its tabs.

- Same rows, groups and order as Standard, plus PIDs and executable names. Row heights do not change.
- The title bar shows Administrator when elevated; the status bar adds Commit, Threads and Handles.` },
  { name: 'PerformanceScreen', group: 'Screens', height: 660, page: true,
    demo: `return h(S.App,{page:'performance',deep:true,height:620});`,
    guide: `The Performance page: a card per device on the left, its graph and figures on the right.

Composed via \`Saihai.App\` with \`page="performance"\`. Deep mode adds the kernel-time line, and opens the same right-hand panel as on Processes with the rest: per-processor tiles, memory modules, drives, addresses or GPU engines.

- One headline figure in \`num-xl\`, top right of the graph.
- The page itself does not move when Deep opens. Rows in the panel keep their order; never sort them by load.
- A graph's second line uses \`graph-ink\` without an area, and its key sits on \`graph-bg\`.
- Graph, cards and figures update together on the same tick.` },
];

const html = (c) => `<!-- @dsCard group="${c.group}" height=${c.height}${c.page ? ' page width=' + (['DeepScreen', 'PerformanceScreen'].includes(c.name) ? 1340 : 1100) : ''} -->
<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>${c.name} — preview</title></head>
<body>
<div id="root" class="sh-root sh-pad"></div>
<script>
var S = window.Saihai, h = React.createElement, useState = React.useState;
function Demo(){ ${c.demo} }
ReactDOM.createRoot(document.getElementById('root')).render(h(Demo));
</script>
</body>
</html>
`;

for (const c of C) {
  const dir = join(root, c.name);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, 'preview.html'), html(c));
  writeFileSync(join(dir, 'README.md'), c.guide + '\n');
}

const dts = `import type * as React from 'react';

${C.filter((c) => c.types).map((c) => `${c.types}\nexport declare function ${c.name}${c.name === 'Segmented' ? '<V = string>' : ''}(props: ${c.name}Props${c.name === 'Segmented' ? '<V>' : ''}): React.ReactElement;`).join('\n\n')}

export interface AppProps { page?: 'processes' | 'performance' | 'history' | 'startup' | 'users' | 'details' | 'services' | 'settings'; deep?: boolean; live?: boolean; height?: number; railOpen?: boolean; selected?: string; theme?: string; onTheme?: (id: string) => void }
/** The whole window with invented data, for mock-ups and screens. */
export declare function App(props: AppProps): React.ReactElement;

export declare const icons: string[];
export declare const themes: { id: string; name: string }[];
export declare const pages: NavItem[];
export declare const standardColumns: ColumnId[];
export declare const deepColumns: ColumnId[];
export declare const detailsColumns: ColumnId[];
/** One inspector tab, drawn with invented data. */
export declare function detail(row: ProcessRow, tab: string, parent?: ProcessRow | null): React.ReactNode;
export declare const detailTabs: TabItem[];
/** Load share (0 to 100) to a heat step 0 to 4. */
export declare function heatLevel(share: number): 0 | 1 | 2 | 3 | 4;
`;
writeFileSync(join(root, 'index.d.ts'), dts);
console.log(`${C.length} cards written`);
export { C };
