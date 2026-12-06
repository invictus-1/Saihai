import type * as React from 'react';

export interface LogoProps { variant?: 'lockup' | 'short' | 'kanji' | 'mark'; size?: number; mono?: boolean }
export declare function Logo(props: LogoProps): React.ReactElement;

export interface IconProps { name: string; size?: number; label?: string; className?: string }
export declare function Icon(props: IconProps): React.ReactElement;

export interface ButtonProps { variant?: 'primary' | 'secondary' | 'ghost' | 'danger'; size?: 'sm' | 'md'; icon?: string; kbd?: string; disabled?: boolean; title?: string; onClick?: () => void; children?: React.ReactNode }
export declare function Button(props: ButtonProps): React.ReactElement;

export interface IconButtonProps { icon: string; label: string; size?: 'sm' | 'md'; active?: boolean; tone?: 'danger'; disabled?: boolean; onClick?: () => void }
export declare function IconButton(props: IconButtonProps): React.ReactElement;

export interface DeepSwitchProps { checked: boolean; onChange: (checked: boolean) => void }
export declare function DeepSwitch(props: DeepSwitchProps): React.ReactElement;

export interface ToggleProps { label: string; description?: string; checked: boolean; onChange?: (checked: boolean) => void; disabled?: boolean }
export declare function Toggle(props: ToggleProps): React.ReactElement;

export interface CheckboxProps { label: string; checked: boolean; onChange?: (checked: boolean) => void; disabled?: boolean }
export declare function Checkbox(props: CheckboxProps): React.ReactElement;

export interface SegmentedProps<V = string> { label: string; options: { value: V; label: string; icon?: string }[]; value: V; onChange?: (value: V) => void }
export declare function Segmented<V = string>(props: SegmentedProps<V>): React.ReactElement;

export interface TabItem { id: string; label: string; icon?: string; count?: number }
export interface TabsProps { label: string; tabs: TabItem[]; value: string; onChange?: (id: string) => void }
export declare function Tabs(props: TabsProps): React.ReactElement;

export interface SearchFieldProps { value: string; onChange?: (value: string) => void; placeholder?: string; label?: string; kbd?: string }
export declare function SearchField(props: SearchFieldProps): React.ReactElement;

export interface KbdProps { children?: React.ReactNode }
export declare function Kbd(props: KbdProps): React.ReactElement;

export type TagKind = 'eco' | 'suspended' | 'hung' | 'elevated' | 'signed' | 'unsigned' | 'running' | 'stopped' | 'enabled' | 'disabled' | 'danger' | 'system' | 'service' | 'packaged' | 'managed';
export interface TagProps { kind?: TagKind; tone?: 'muted' | 'ok' | 'warn' | 'danger' | 'accent'; icon?: string; title?: string; children?: React.ReactNode }
export declare function Tag(props: TagProps): React.ReactElement;

export interface HeatCellProps { value: number; share?: number; level?: 0 | 1 | 2 | 3 | 4; dec?: number; unit?: string; heat?: boolean; blankZero?: boolean }
export declare function HeatCell(props: HeatCellProps): React.ReactElement;

export type Resource = 'cpu' | 'mem' | 'disk' | 'net' | 'gpu';
export interface MeterProps { value: number; tone?: Resource; label?: string; text?: string; showValue?: boolean }
export declare function Meter(props: MeterProps): React.ReactElement;

export interface SparklineProps { data: number[]; tone?: Resource; max?: number; width?: number; height?: number }
export declare function Sparkline(props: SparklineProps): React.ReactElement;

export interface GraphSeries { tone: Resource; data: number[]; lineOnly?: boolean; dashed?: boolean }
export interface GraphProps { series: GraphSeries[]; label: string; max?: number; caption?: string; scale?: string; span?: string; height?: number; gridX?: number; gridY?: number }
export declare function Graph(props: GraphProps): React.ReactElement;

export interface CoreGridProps { values: number[]; columns?: number; tone?: Resource; label?: string }
export declare function CoreGrid(props: CoreGridProps): React.ReactElement;

export interface PerfCardProps { name: string; value: string; sub?: string; tone: Resource; data: number[]; max?: number; active?: boolean; onClick?: () => void }
export declare function PerfCard(props: PerfCardProps): React.ReactElement;

export interface StatItem { label: string; value: string; unit?: string }
export interface StatGridProps { items: StatItem[]; columns?: number; dense?: boolean }
export declare function StatGrid(props: StatGridProps): React.ReactElement;

export interface ProcessRow { id: string; name: string; exe?: string; pid: number; group?: 'app' | 'bg' | 'win'; kind?: 'system' | 'service' | 'packaged' | 'managed'; status?: 'eco' | 'suspended' | 'hung' | ''; cpu: number; mem: number; disk?: number; net?: number; gpu?: number; threads?: number; handles?: number; user?: string; integrity?: string; publisher?: string; signed?: boolean; elevated?: boolean; cmd?: string; flash?: 'new' | 'gone' | null; children?: ProcessRow[] }
export type ColumnId = 'name' | 'status' | 'pid' | 'cpu' | 'mem' | 'disk' | 'net' | 'gpu' | 'threads' | 'handles' | 'user' | 'integrity' | 'publisher' | 'cmd';
export interface Sort { col: ColumnId; dir: 'asc' | 'desc' }
export interface ProcessTableProps { rows: ProcessRow[]; deep?: boolean; grouped?: boolean; columns?: ColumnId[]; totals?: Partial<Record<Resource, number>> | null; scales?: Partial<Record<Resource, number>>; sort?: Sort; onSort?: (sort: Sort) => void; selected?: string; onSelect?: (id: string) => void; onEnd?: (row: ProcessRow, tree: boolean) => void; onMenu?: (row: ProcessRow, event: React.MouseEvent) => void; filter?: string; density?: 'compact' | 'regular' | 'cozy'; heat?: boolean; units?: boolean; defaultExpanded?: Record<string, boolean>; maxHeight?: number; label?: string }
export declare function ProcessTable(props: ProcessTableProps): React.ReactElement;

export interface DataColumn { key: string; title: string; w?: string; num?: boolean; raw?: boolean; dec?: number; code?: boolean; muted?: boolean; tag?: boolean; heat?: boolean; scale?: number; unit?: string }
export interface DataTableProps { label: string; columns: DataColumn[]; rows: Record<string, any>[]; selected?: number; onSelect?: (index: number) => void; density?: 'compact' | 'regular' | 'cozy'; maxHeight?: number }
export declare function DataTable(props: DataTableProps): React.ReactElement;

export interface PropertyItem { label: string; value: React.ReactNode; code?: boolean; copy?: boolean; tag?: TagKind; tone?: 'ok' | 'warn' | 'danger' | 'muted' }
export interface PropertyListProps { items: PropertyItem[] }
export declare function PropertyList(props: PropertyListProps): React.ReactElement;

export interface DetailPaneProps { title: string; subtitle?: string; tab: string; onTab?: (id: string) => void; tabs?: TabItem[]; height?: number; children?: React.ReactNode }
export declare function DetailPane(props: DetailPaneProps): React.ReactElement;

export interface TitleBarProps { elevated?: boolean; children?: React.ReactNode }
export declare function TitleBar(props: TitleBarProps): React.ReactElement;

export interface NavItem { id: string; icon: string; label: string }
export interface NavRailProps { value: string; onChange?: (id: string) => void; open?: boolean; items?: NavItem[] }
export declare function NavRail(props: NavRailProps): React.ReactElement;

export interface CommandBarProps { title: string; deep?: boolean; onDeep?: (deep: boolean) => void; children?: React.ReactNode }
export declare function CommandBar(props: CommandBarProps): React.ReactElement;

export interface StatusItem { label: string; value: string }
export interface StatusBarProps { left?: StatusItem[]; right?: StatusItem[]; paused?: boolean }
export declare function StatusBar(props: StatusBarProps): React.ReactElement;

export interface MenuItem { label?: string; icon?: string; kbd?: string; danger?: boolean; disabled?: boolean; checked?: boolean; submenu?: boolean; separator?: boolean }
export interface MenuProps { label: string; items: MenuItem[]; onPick?: (item: MenuItem) => void; style?: React.CSSProperties }
export declare function Menu(props: MenuProps): React.ReactElement;

export interface DialogProps { title: string; icon?: string; tone?: 'ok' | 'warn' | 'danger'; actions: React.ReactNode; inline?: boolean; children?: React.ReactNode }
export declare function Dialog(props: DialogProps): React.ReactElement;

export interface TipProps { title: string; path?: string; lines?: string[]; style?: React.CSSProperties; children?: React.ReactNode }
export declare function Tip(props: TipProps): React.ReactElement;

export interface ThemePickerProps { value: string; onChange?: (id: string) => void; themes?: { id: string; name: string }[] }
export declare function ThemePicker(props: ThemePickerProps): React.ReactElement;

export interface TrayMeterProps { value: number; size?: number; variant?: 'bar' | 'graph' | 'digits'; tone?: Resource; data?: number[] }
export declare function TrayMeter(props: TrayMeterProps): React.ReactElement;

export interface InstallerProps { step?: 'welcome' | 'options' | 'installing' | 'done'; progress?: number; frozen?: boolean; version?: string }
export declare function Installer(props: InstallerProps): React.ReactElement;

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
