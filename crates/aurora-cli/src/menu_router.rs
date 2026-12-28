// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Exact, collision-free `(menu_name, normalized_label)` menu action router
//! covering all 20 Aurora/32 pulldown menus (`MENU.AML` and `default_menus.rs`).

/// Normalized action resolved from a pulldown menu selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    // --- File (Edit & FMGR) ---
    NewFile,
    OpenPrompt,
    OpenBinaryPrompt,
    OpenAndInsertPrompt,
    OpenWordAtCursor,
    OpenLast,
    RenameCurrentFile,
    SaveBuffer,
    SaveBufferAs,
    CompareFiles,
    GitDiff,
    GitBlame,
    OpenFileManager,
    OpenTree,
    NextFile,
    PrevFile,
    FileList,
    CloseWindow,
    CloseAll,
    SaveAndClose,
    SaveAndCloseAll,
    About,
    // FMGR File specifics
    FmgrParentDir,
    FmgrRefresh,
    FmgrEditList,
    FmgrOpenList,
    FmgrReplaceList,
    FmgrSaveListAs,

    // --- Window ---
    WinRestore,
    WinMoveSize,
    WinPan,
    WinMinimize,
    WinMaximize,
    WinNext,
    WinPrev,
    WindowList,
    WinCopy,
    SplitHorz,
    SplitVert,
    Cascade,
    TileHorz,
    TileVert,
    ToggleToolBar,
    ToggleRuler,
    ToggleSynch,
    PromptStyleCycle,

    // --- Mark & Block ---
    MarkLine,
    MarkColumn,
    MarkChar,
    MarkWord,
    MarkToEol,
    MarkParagraph,
    Unmark,
    BlockCopy,
    BlockMove,
    BlockCopyOver,
    BlockMoveOver,
    BlockDelete,
    BlockIndent,
    BlockUnindent,
    BlockFillPrompt,
    BlockSavePrompt,
    BlockSortDialog,
    BlockLowercase,
    BlockUppercase,
    BlockCenter,
    BlockLeftJustify,
    BlockRightJustify,
    BlockReformat,
    BlockReformatRight,
    BlockQuote,

    // --- Search & Bookmarks ---
    FindDialog,
    ReplaceDialog,
    RepeatLastSearch,
    ScanFilesPrompt,
    IncrementalSearch,
    FindOccurrences,
    CountOccurrences,
    QuickBookmark,
    CycleBookmark,
    PlaceBookmarkPrompt,
    GotoBookmarkPrompt,
    GotoLinePrompt,
    GotoBlockStart,
    GotoBlockEnd,
    GotoNextFold,
    GotoMatch,
    GotoError,

    // --- Fold ---
    FoldNextLine,
    UnfoldNextLine,
    FoldCreate,
    FoldOpen,
    FoldClose,
    FoldRemove,
    FoldBlock,
    FoldBlockFlat,
    FoldOpenBlock,
    FoldCloseBlock,
    FoldRemoveBlock,
    FoldOpenAll,
    FoldCloseAll,
    FoldRemoveAll,
    ExportWithoutFolds,
    ExportBlockWithoutFolds,

    // --- Edit ---
    Undo,
    Redo,
    InsertLine,
    DeleteLine,
    JoinLine,
    JoinFixed,
    SplitLine,
    CenterLine,
    CommentLine,
    DeleteRightWord,
    DuplicateLine,
    EraseToEnd,
    SwapLines,
    CaseWord,
    CompleteWord,
    RepeatKeys,
    AsciiChart,
    DateTimeStamp,
    EnterLiteral,
    ExpandTabs,
    HighlightWord,

    // --- Clipboard ---
    ClipCut,
    ClipCutAppend,
    ClipCopy,
    ClipCopyAppend,
    ClipCopyWindows,
    ClipPaste,
    ClipPasteOver,
    ClipPasteWindows,
    ClipClear,
    ClipSelectCurrent,
    ClipView,

    // --- Print ---
    PrintBuffer,
    PrintBlock,
    PrintFormfeed,
    PrintHeaderFooter,
    PrintSettingsDialog,

    // --- Set ---
    ToggleSetting(char),
    LineStyle(char),
    MarginsAndTabsDialog,
    SyntaxLanguagePicker,
    AutoSaveIntervalPrompt,
    EditTranslations,
    LineDelimiterCycle,
    ColorPalettePicker,
    VideoOptionsInfo,
    ConfigSetupDialog,
    SaveConfiguration,
    RecompileEditor,
    FmgrOptionsDialog,

    // --- FMGR Mark / Command / Sort ---
    FmgrMarkToggle,
    FmgrMarkAll,
    FmgrUnmarkAll,
    FmgrOpenSelected,
    FmgrOpenBinarySelected,
    FmgrOpenFileListSelected,
    FmgrOpenKeyMacroSelected,
    FmgrMovePrompt,
    FmgrCopyPrompt,
    FmgrDeletePrompt,
    FmgrRenamePrompt,
    FmgrRunSelected,
    FmgrPrintSelected,
    FmgrRemoveLine,
    FmgrStatistics,
    FmgrTouch,
    FmgrAttributesDialog,
    FmgrCompareMarked,
    FmgrMakeDirPrompt,
    FmgrSortName,
    FmgrSortExt,
    FmgrSortSize,
    FmgrSortDate,
    FmgrSortDefault,

    // --- Macro ---
    MacroRecordToggle,
    MacroPlay,
    MacroErase,
    MacroEraseAll,
    MacroOpenPrompt,
    MacroSavePrompt,
    MacroAssignKeyPrompt,
    MacroList,
    MacroKeyAssignments,
    MacroAvailableKeys,
    MacroExpressionPrompt,
    MacroRunPrompt,
    MacroCompilePrompt,
    ClearPromptHistory,
    OsCommandPrompt,
    OsCapturePrompt,
    OsShellPrompt,
    SaveDesktop,
    OpenDesktop,

    // --- Help ---
    InfoDialog,
    HelpTopic(String),

    // --- Fallback to VM AML execution ---
    FallbackAml,
}

/// Extracts the clean text portion of an Aurora menu item label (stripping `&` hotkeys, shortcut hint `<...>`, and padding).
pub fn normalize_menu_label(display: &str) -> String {
    let cleaned = display.replace('&', "");
    let trimmed = cleaned.trim();
    // Strip trailing shortcut hint (`<ctrl ...>`, `<alt ...>`, `<f3>`, `►`, box drawing preview)
    let cut = trimmed
        .find('<')
        .or_else(|| trimmed.find('►'))
        .or_else(|| trimmed.find("  "))
        .unwrap_or(trimmed.len());
    trimmed[..cut]
        .trim()
        .trim_end_matches("..")
        .trim()
        .to_ascii_lowercase()
}

/// Exact, zero-collision route resolver for `(menu_name, display_label)`.
pub fn resolve_menu_action(menu_name: &str, display_label: &str) -> MenuAction {
    let key = normalize_menu_label(display_label);
    let m = menu_name.to_ascii_lowercase();

    match (m.as_str(), key.as_str()) {
        // ---- editFile ----
        ("editfile", "new") => MenuAction::NewFile,
        ("editfile", "open") => MenuAction::OpenPrompt,
        ("editfile", "open binary") => MenuAction::OpenBinaryPrompt,
        ("editfile", "open and insert") => MenuAction::OpenAndInsertPrompt,
        ("editfile", "open word at cursor") => MenuAction::OpenWordAtCursor,
        ("editfile", "open last") => MenuAction::OpenLast,
        ("editfile", "rename") => MenuAction::RenameCurrentFile,
        ("editfile", "save") => MenuAction::SaveBuffer,
        ("editfile", "save as") => MenuAction::SaveBufferAs,
        ("editfile", "compare files") => MenuAction::CompareFiles,
        ("editfile", "git diff") => MenuAction::GitDiff,
        ("editfile", "git blame") => MenuAction::GitBlame,
        ("editfile", "file manager") => MenuAction::OpenFileManager,
        ("editfile", "tree") => MenuAction::OpenTree,
        ("editfile", "next") => MenuAction::NextFile,
        ("editfile", "prev") => MenuAction::PrevFile,
        ("editfile", "list") | ("editfile", "file list") => MenuAction::FileList,
        ("editfile", "close") => MenuAction::CloseWindow,
        ("editfile", "close all") => MenuAction::CloseAll,
        ("editfile", "save and close") => MenuAction::SaveAndClose,
        ("editfile", "save and close all") => MenuAction::SaveAndCloseAll,
        ("editfile", "save desktop") => MenuAction::SaveDesktop,
        ("editfile", "open desktop") => MenuAction::OpenDesktop,
        ("editfile", "about") => MenuAction::About,

        // ---- fmgrFile ----
        ("fmgrfile", "new") => MenuAction::NewFile,
        ("fmgrfile", "open") => MenuAction::OpenPrompt,
        ("fmgrfile", "open binary") => MenuAction::OpenBinaryPrompt,
        ("fmgrfile", "open last") => MenuAction::OpenLast,
        ("fmgrfile", "parent") => MenuAction::FmgrParentDir,
        ("fmgrfile", "refresh") => MenuAction::FmgrRefresh,
        ("fmgrfile", "tree") => MenuAction::OpenTree,
        ("fmgrfile", "edit list") => MenuAction::FmgrEditList,
        ("fmgrfile", "open list") => MenuAction::FmgrOpenList,
        ("fmgrfile", "replace list") => MenuAction::FmgrReplaceList,
        ("fmgrfile", "save list as") => MenuAction::FmgrSaveListAs,
        ("fmgrfile", "close") => MenuAction::CloseWindow,
        ("fmgrfile", "close all") => MenuAction::CloseAll,
        ("fmgrfile", "about") => MenuAction::About,

        // ---- editWindow & fmgrWindow ----
        ("editwindow" | "fmgrwindow", "restore") => MenuAction::WinRestore,
        ("editwindow" | "fmgrwindow", "move/size") => MenuAction::WinMoveSize,
        ("editwindow" | "fmgrwindow", "pan") => MenuAction::WinPan,
        ("editwindow" | "fmgrwindow", "minimize") => MenuAction::WinMinimize,
        ("editwindow" | "fmgrwindow", "maximize") => MenuAction::WinMaximize,
        ("editwindow" | "fmgrwindow", "next") => MenuAction::WinNext,
        ("editwindow" | "fmgrwindow", "prev") => MenuAction::WinPrev,
        ("editwindow" | "fmgrwindow", "list") | ("editwindow" | "fmgrwindow", "window list") => {
            MenuAction::WindowList
        }
        ("editwindow", "copy") => MenuAction::WinCopy,
        ("editwindow", "split horz") => MenuAction::SplitHorz,
        ("editwindow", "split vert") => MenuAction::SplitVert,
        ("editwindow" | "fmgrwindow", "cascade") => MenuAction::Cascade,
        ("editwindow" | "fmgrwindow", "tile horz") => MenuAction::TileHorz,
        ("editwindow" | "fmgrwindow", "tile vert") => MenuAction::TileVert,
        ("editwindow" | "fmgrwindow", "tool bar") => MenuAction::ToggleToolBar,
        ("editwindow", "ruler") => MenuAction::ToggleRuler,
        ("editwindow", "synch") => MenuAction::ToggleSynch,
        ("editwindow" | "fmgrwindow", "prompt style") => MenuAction::PromptStyleCycle,

        // ---- editMark ----
        ("editmark", "mark line") => MenuAction::MarkLine,
        ("editmark", "mark column") => MenuAction::MarkColumn,
        ("editmark", "mark character") => MenuAction::MarkChar,
        ("editmark", "mark word") => MenuAction::MarkWord,
        ("editmark", "mark to eol") => MenuAction::MarkToEol,
        ("editmark", "mark paragraph") => MenuAction::MarkParagraph,
        ("editmark", "unmark") => MenuAction::Unmark,

        // ---- editBlock ----
        ("editblock", "copy") => MenuAction::BlockCopy,
        ("editblock", "move") => MenuAction::BlockMove,
        ("editblock", "copy over") => MenuAction::BlockCopyOver,
        ("editblock", "move over") => MenuAction::BlockMoveOver,
        ("editblock", "delete") => MenuAction::BlockDelete,
        ("editblock", "indent") => MenuAction::BlockIndent,
        ("editblock", "unindent") => MenuAction::BlockUnindent,
        ("editblock", "fill") => MenuAction::BlockFillPrompt,
        ("editblock", "save") => MenuAction::BlockSavePrompt,
        ("editblock", "sort") => MenuAction::BlockSortDialog,
        ("editblock", "lowercase") => MenuAction::BlockLowercase,
        ("editblock", "uppercase") => MenuAction::BlockUppercase,
        ("editblock", "center") => MenuAction::BlockCenter,
        ("editblock", "left justify") => MenuAction::BlockLeftJustify,
        ("editblock", "right justify") => MenuAction::BlockRightJustify,
        ("editblock", "reformat") => MenuAction::BlockReformat,
        ("editblock", "reformat right") => MenuAction::BlockReformatRight,
        ("editblock", "quote") => MenuAction::BlockQuote,

        // ---- editSearch ----
        ("editsearch", "find") => MenuAction::FindDialog,
        ("editsearch", "replace") => MenuAction::ReplaceDialog,
        ("editsearch", "repeat last find/repl") | ("editsearch", "repeat last find") => {
            MenuAction::RepeatLastSearch
        }
        ("editsearch", "scan files") => MenuAction::ScanFilesPrompt,
        ("editsearch", "incremental search") => MenuAction::IncrementalSearch,
        ("editsearch", "find occurrences") => MenuAction::FindOccurrences,
        ("editsearch", "count occurrences") => MenuAction::CountOccurrences,
        ("editsearch", "quick bookmark") => MenuAction::QuickBookmark,
        ("editsearch", "prev bookmark") | ("editsearch", "cycle bookmarks") => {
            MenuAction::CycleBookmark
        }
        ("editsearch", "place bookmark") => MenuAction::PlaceBookmarkPrompt,
        ("editsearch", "go to bookmark") => MenuAction::GotoBookmarkPrompt,
        ("editsearch", "go to line") => MenuAction::GotoLinePrompt,
        ("editsearch", "go to block start") => MenuAction::GotoBlockStart,
        ("editsearch", "go to block end") => MenuAction::GotoBlockEnd,
        ("editsearch", "go to next fold") => MenuAction::GotoNextFold,
        ("editsearch", "find matching char") => MenuAction::GotoMatch,
        ("editsearch", "go to compiler error") => MenuAction::GotoError,

        // ---- editFold ----
        ("editfold", "fold next line") => MenuAction::FoldNextLine,
        ("editfold", "unfold next line") => MenuAction::UnfoldNextLine,
        ("editfold", "create fold") => MenuAction::FoldCreate,
        ("editfold", "open fold") => MenuAction::FoldOpen,
        ("editfold", "close fold") => MenuAction::FoldClose,
        ("editfold", "remove fold") => MenuAction::FoldRemove,
        ("editfold", "fold block") => MenuAction::FoldBlock,
        ("editfold", "fold block flat") => MenuAction::FoldBlockFlat,
        ("editfold", "open block folds") => MenuAction::FoldOpenBlock,
        ("editfold", "close block folds") => MenuAction::FoldCloseBlock,
        ("editfold", "remove block folds") => MenuAction::FoldRemoveBlock,
        ("editfold", "open all folds") => MenuAction::FoldOpenAll,
        ("editfold", "close all folds") => MenuAction::FoldCloseAll,
        ("editfold", "remove all folds") => MenuAction::FoldRemoveAll,
        ("editfold", "export without folds") => MenuAction::ExportWithoutFolds,
        ("editfold", "export block without folds") => MenuAction::ExportBlockWithoutFolds,

        // ---- editEdit ----
        ("editedit", "undo") => MenuAction::Undo,
        ("editedit", "redo") => MenuAction::Redo,
        ("editedit", "insert line") => MenuAction::InsertLine,
        ("editedit", "delete line") => MenuAction::DeleteLine,
        ("editedit", "join line") => MenuAction::JoinLine,
        ("editedit", "join fixed") => MenuAction::JoinFixed,
        ("editedit", "split line") => MenuAction::SplitLine,
        ("editedit", "center line") => MenuAction::CenterLine,
        ("editedit", "comment line") => MenuAction::CommentLine,
        ("editedit", "delete right word") => MenuAction::DeleteRightWord,
        ("editedit", "duplicate line") => MenuAction::DuplicateLine,
        ("editedit", "erase to end") => MenuAction::EraseToEnd,
        ("editedit", "swap lines") => MenuAction::SwapLines,
        ("editedit", "toggle word case") => MenuAction::CaseWord,
        ("editedit", "complete word") => MenuAction::CompleteWord,
        ("editedit", "repeat keys") => MenuAction::RepeatKeys,
        ("editedit", "ascii chart") => MenuAction::AsciiChart,
        ("editedit", "date/time stamp") => MenuAction::DateTimeStamp,
        ("editedit", "enter literal") => MenuAction::EnterLiteral,
        ("editedit", "expand tabs") => MenuAction::ExpandTabs,
        ("editedit", "highlight word") => MenuAction::HighlightWord,

        // ---- editClip ----
        ("editclip", "cut") => MenuAction::ClipCut,
        ("editclip", "cut append") => MenuAction::ClipCutAppend,
        ("editclip", "copy") => MenuAction::ClipCopy,
        ("editclip", "copy append") => MenuAction::ClipCopyAppend,
        ("editclip", "copy to windows") => MenuAction::ClipCopyWindows,
        ("editclip", "paste") => MenuAction::ClipPaste,
        ("editclip", "paste over") => MenuAction::ClipPasteOver,
        ("editclip", "paste from windows") => MenuAction::ClipPasteWindows,
        ("editclip", "clear") => MenuAction::ClipClear,
        ("editclip", "current clipboard") => MenuAction::ClipSelectCurrent,
        ("editclip", "clipboard viewer") => MenuAction::ClipView,

        // ---- editPrint & fmgrPrint ----
        ("editprint", "print") => MenuAction::PrintBuffer,
        ("editprint", "print block") => MenuAction::PrintBlock,
        ("editprint" | "fmgrprint", "print formfeed") => MenuAction::PrintFormfeed,
        ("editprint", "header/footer") => MenuAction::PrintHeaderFooter,
        ("editprint" | "fmgrprint", "printer settings")
        | ("editprint" | "fmgrprint", "print settings") => MenuAction::PrintSettingsDialog,

        // ---- editSet & fmgrSet ----
        ("editset", "autoindent") => MenuAction::ToggleSetting('A'),
        ("editset", "backup") => MenuAction::ToggleSetting('B'),
        ("editset", "line draw") => MenuAction::ToggleSetting('D'),
        ("editset", "hex view") => MenuAction::ToggleSetting('H'),
        ("editset", "match character") => MenuAction::ToggleSetting('M'),
        ("editset", "smart tabs") => MenuAction::ToggleSetting('S'),
        ("editset", "syntax highlighting") => MenuAction::ToggleSetting('X'),
        ("editset", "translate") => MenuAction::ToggleSetting('T'),
        ("editset", "undo") => MenuAction::ToggleSetting('U'),
        ("editset", "variable tabs") => MenuAction::ToggleSetting('V'),
        ("editset", "word wrap") => MenuAction::ToggleSetting('W'),
        ("editset", "live word wrap") => MenuAction::ToggleSetting('L'),
        ("editset", "margins and tabs") => MenuAction::MarginsAndTabsDialog,
        ("editset", "syntax language") => MenuAction::SyntaxLanguagePicker,
        ("editset", "autosave interval") => MenuAction::AutoSaveIntervalPrompt,
        ("editset", "edit translations") => MenuAction::EditTranslations,
        ("editset" | "fmgrset", "line delimiter options") => MenuAction::LineDelimiterCycle,
        ("editset" | "fmgrset", "color palette") => MenuAction::ColorPalettePicker,
        ("editset" | "fmgrset", "video options") => MenuAction::VideoOptionsInfo,
        ("editset" | "fmgrset", "configuration and setup") => MenuAction::ConfigSetupDialog,
        ("editset" | "fmgrset", "save configuration") => MenuAction::SaveConfiguration,
        ("editset" | "fmgrset", "recompile the editor") => MenuAction::RecompileEditor,
        ("fmgrset", "file manager options") => MenuAction::FmgrOptionsDialog,

        // ---- LineStyle ----
        ("linestyle", "single") => MenuAction::LineStyle('s'),
        ("linestyle", "double horizontal") => MenuAction::LineStyle('h'),
        ("linestyle", "double vertical") => MenuAction::LineStyle('v'),
        ("linestyle", "double") => MenuAction::LineStyle('d'),
        ("linestyle", "eraser") => MenuAction::LineStyle('e'),

        // ---- fmgrMark ----
        ("fmgrmark", "mark toggle") => MenuAction::FmgrMarkToggle,
        ("fmgrmark", "mark all") => MenuAction::FmgrMarkAll,
        ("fmgrmark", "unmark all") => MenuAction::FmgrUnmarkAll,

        // ---- fmgrCommand ----
        ("fmgrcommand", "open") => MenuAction::FmgrOpenSelected,
        ("fmgrcommand", "open binary") => MenuAction::FmgrOpenBinarySelected,
        ("fmgrcommand", "open file list") => MenuAction::FmgrOpenFileListSelected,
        ("fmgrcommand", "open key macro") => MenuAction::FmgrOpenKeyMacroSelected,
        ("fmgrcommand", "move") => MenuAction::FmgrMovePrompt,
        ("fmgrcommand", "copy") => MenuAction::FmgrCopyPrompt,
        ("fmgrcommand", "delete") => MenuAction::FmgrDeletePrompt,
        ("fmgrcommand", "rename") => MenuAction::FmgrRenamePrompt,
        ("fmgrcommand", "run") => MenuAction::FmgrRunSelected,
        ("fmgrcommand", "print") => MenuAction::FmgrPrintSelected,
        ("fmgrcommand", "remove line") => MenuAction::FmgrRemoveLine,
        ("fmgrcommand", "statistics") => MenuAction::FmgrStatistics,
        ("fmgrcommand", "touch") => MenuAction::FmgrTouch,
        ("fmgrcommand", "attributes") => MenuAction::FmgrAttributesDialog,
        ("fmgrcommand", "scan files") => MenuAction::ScanFilesPrompt,
        ("fmgrcommand", "compare marked files") => MenuAction::FmgrCompareMarked,
        ("fmgrcommand", "create directory") => MenuAction::FmgrMakeDirPrompt,

        // ---- fmgrSort ----
        ("fmgrsort", "name") => MenuAction::FmgrSortName,
        ("fmgrsort", "extension") => MenuAction::FmgrSortExt,
        ("fmgrsort", "size") => MenuAction::FmgrSortSize,
        ("fmgrsort", "date-time") => MenuAction::FmgrSortDate,
        ("fmgrsort", "default order") => MenuAction::FmgrSortDefault,

        // ---- editMacro ----
        ("editmacro", "record toggle") => MenuAction::MacroRecordToggle,
        ("editmacro", "play") => MenuAction::MacroPlay,
        ("editmacro", "erase") => MenuAction::MacroErase,
        ("editmacro", "erase all") => MenuAction::MacroEraseAll,
        ("editmacro", "open") => MenuAction::MacroOpenPrompt,
        ("editmacro", "save") => MenuAction::MacroSavePrompt,
        ("editmacro", "assign to key") => MenuAction::MacroAssignKeyPrompt,
        ("editmacro", "macro list") => MenuAction::MacroList,
        ("editmacro", "key assignments") => MenuAction::MacroKeyAssignments,
        ("editmacro", "show available keys") => MenuAction::MacroAvailableKeys,
        ("editmacro", "macro expression") => MenuAction::MacroExpressionPrompt,
        ("editmacro", "run macro") => MenuAction::MacroRunPrompt,
        ("editmacro", "compile macro") => MenuAction::MacroCompilePrompt,
        ("editmacro", "clear history") => MenuAction::ClearPromptHistory,
        ("editmacro", "os command") => MenuAction::OsCommandPrompt,
        ("editmacro", "os capture") => MenuAction::OsCapturePrompt,
        ("editmacro", "os shell") => MenuAction::OsShellPrompt,

        // ---- editHelp ----
        ("edithelp", "user's guide topics") => MenuAction::HelpTopic("index".into()),
        ("edithelp", "user's guide") => MenuAction::HelpTopic("user".into()),
        ("edithelp", "user tips") => MenuAction::HelpTopic("tips".into()),
        ("edithelp", "language reference topics") => MenuAction::HelpTopic("lang".into()),
        ("edithelp", "language reference") => MenuAction::HelpTopic("lang".into()),
        ("edithelp", "function reference") => MenuAction::HelpTopic("func".into()),
        ("edithelp", "function quick reference") => MenuAction::HelpTopic("quickref".into()),
        ("edithelp", "info") | ("edithelp", "ordering information") => MenuAction::InfoDialog,

        _ => MenuAction::FallbackAml,
    }
}
