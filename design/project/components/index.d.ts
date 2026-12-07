import type * as React from 'react';

export interface Paste { text: string; /** Control characters that were removed. */ broken: number; /** Invisible characters that were kept. */ hidden: number }
export interface NoteItem { id: string; title: string; text: string; when?: string; pinned?: boolean }
export interface FileItem { id?: string; name: string; lang?: string; dir?: boolean; depth?: number }
export interface OutlineItem { name: string; line: number; depth?: number }

export interface LogoProps { variant?: 'lockup' | 'kanji' | 'tile'; size?: number }
export declare function Logo(props: LogoProps): React.ReactElement;

export interface IconProps { name: string; size?: number; label?: string }
export declare function Icon(props: IconProps): React.ReactElement;

export interface ButtonProps { variant?: 'primary' | 'secondary' | 'ghost' | 'danger'; size?: 'sm' | 'md'; icon?: string; kbd?: string; disabled?: boolean; onClick?: () => void; children?: React.ReactNode }
export declare function Button(props: ButtonProps): React.ReactElement;

export interface IconButtonProps { icon?: string; text?: string; label: string; active?: boolean; dot?: boolean; size?: number; disabled?: boolean; onClick?: () => void }
export declare function IconButton(props: IconButtonProps): React.ReactElement;

export interface ToggleProps { label: string; description?: string; checked: boolean; disabled?: boolean; onChange?: (on: boolean) => void }
export declare function Toggle(props: ToggleProps): React.ReactElement;

export interface SegmentedProps { label: string; value: string; options: { value: string; label?: string; icon?: string; title?: string }[]; onChange?: (value: string) => void }
export declare function Segmented(props: SegmentedProps): React.ReactElement;

export interface KbdProps { children: React.ReactNode }
export declare function Kbd(props: KbdProps): React.ReactElement;

export interface EditorProps { value: string; lang?: string; height?: number; line?: number; find?: string; at?: number; changed?: number[]; added?: number[]; bookmarks?: number[]; carets?: [line: number, col: number][]; readOnly?: boolean; label?: string; onChange?: (text: string) => void; onCaret?: (at: { line: number; col: number; selected: number }) => void; onPaste?: (paste: Paste) => void }
export declare function Editor(props: EditorProps): React.ReactElement;

export interface NotePageProps { value: string; paper?: 'plain' | 'ruled' | 'grid'; height?: number; label?: string; onChange?: (text: string) => void; onOpen?: (note: string) => void; onPaste?: (paste: Paste) => void }
export declare function NotePage(props: NotePageProps): React.ReactElement;

export interface DocMapProps { value: string; lang?: string; top?: number; visible?: number; height?: number }
export declare function DocMap(props: DocMapProps): React.ReactElement;

export interface QuickNoteProps { value?: string; onClose?: () => void }
export declare function QuickNote(props: QuickNoteProps): React.ReactElement;

export interface FindBarProps { find: string; replace?: string; count: number; at?: number; options?: { case?: boolean; word?: boolean; regex?: boolean }; scope?: 'file' | 'open' | 'notes' | 'folder'; autoFocus?: boolean; onFind?: (text: string) => void; onReplace?: (text: string) => void; onOptions?: (options: object) => void; onScope?: (scope: string) => void; onStep?: (by: 1 | -1) => void; onReplaceAll?: () => void; onClose?: () => void }
export declare function FindBar(props: FindBarProps): React.ReactElement;

export interface PaletteProps { items: { id: string | number; title: string; sub?: string; icon?: string; kbd?: string; kind?: 'command' }[]; query?: string; max?: number; autoFocus?: boolean; onPick?: (item: object) => void }
export declare function Palette(props: PaletteProps): React.ReactElement;

export interface TabStripProps { tabs: { id: string; name: string; lang: string; path?: string; dirty?: boolean; pinned?: boolean }[]; value: string; onChange?: (id: string) => void; onClose?: (id: string) => void; onNew?: () => void }
export declare function TabStrip(props: TabStripProps): React.ReactElement;

export interface SidebarProps { view?: 'notes' | 'folder' | 'outline'; notes?: NoteItem[]; files?: FileItem[]; outline?: OutlineItem[]; selected?: string; height?: number; onView?: (view: string) => void; onOpen?: (id: string) => void; onLine?: (line: number) => void }
export declare function Sidebar(props: SidebarProps): React.ReactElement;

export interface StatusBarProps { lang: string; detected?: boolean; saved?: string; words?: number; line?: number; col?: number; selected?: number; indent?: string; eol?: string; encoding?: string; zoom?: number; overtype?: boolean; onLang?: () => void }
export declare function StatusBar(props: StatusBarProps): React.ReactElement;

export interface MenuProps { label: string; items: { label?: string; icon?: string; kbd?: string; checked?: boolean; disabled?: boolean; sep?: boolean; head?: string; onClick?: () => void }[] }
export declare function Menu(props: MenuProps): React.ReactElement;

export interface NoticeProps { tone?: 'info' | 'warn'; icon?: string; actions?: { label: string; onClick?: () => void }[]; onClose?: () => void; children: React.ReactNode }
export declare function Notice(props: NoticeProps): React.ReactElement;

export interface DialogProps { title: string; confirm: string; cancel?: string; danger?: boolean; inline?: boolean; onConfirm?: () => void; onCancel?: () => void; children?: React.ReactNode }
export declare function Dialog(props: DialogProps): React.ReactElement;

export interface ThemePickerProps { value: string; onChange?: (id: string) => void }
export declare function ThemePicker(props: ThemePickerProps): React.ReactElement;

export interface UpdatesProps { state?: 'newest' | 'checking' | 'found' | 'loading' | 'ready' | 'failed'; progress?: number; frozen?: boolean; onRestart?: () => void }
export declare function Updates(props: UpdatesProps): React.ReactElement;

export interface UpdateOfferProps { version?: string; news?: string[]; onUpdate?: () => void; onLater?: () => void }
export declare function UpdateOffer(props: UpdateOfferProps): React.ReactElement;

export interface SettingsProps { tab?: 'look' | 'typing' | 'windows' | 'updates'; theme?: string; paper?: string; updateState?: string; onTheme?: (id: string) => void; onPaper?: (paper: string) => void; onRestart?: () => void }
export declare function Settings(props: SettingsProps): React.ReactElement;

export interface InstallerProps { mode?: 'install' | 'update' | 'uninstall'; step?: 'hello' | 'work' | 'done'; progress?: number; duration?: number; frozen?: boolean; onClose?: () => void }
export declare function Installer(props: InstallerProps): React.ReactElement;

export interface AppProps { open?: 'weekend' | 'main' | 'laptop' | 'config'; tabs?: string[]; sidebar?: boolean; map?: boolean; pop?: 'find' | 'palette' | 'commands' | 'menu' | 'settings'; find?: string; settings?: string; offer?: boolean; theme?: string; paper?: string; height?: number }
/** The whole window with invented files, for mock-ups. */
export declare function App(props: AppProps): React.ReactElement;
/** Progress as squares of manuscript paper. */
export declare function Cells(props: { value: number; count?: number; label?: string }): React.ReactElement;

export declare const icons: string[];
export declare const themes: { id: string; name: string; kanji: string; line: string }[];
export declare function detect(text: string): string;
export declare function readPaste(text: string): Paste;
export declare function outlineOf(text: string, lang: string): OutlineItem[];
