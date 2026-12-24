// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Complete built-in Aurora/32 menus reconstructed 1-to-1 from the Aurora/32 screenshots
//! (`browse.png`, `file.png`, `windows.png`, `mark.png`, `macro.png`) and `MENU.AML`.
//!
//! Ensures Aurora-RS displays the authentic `EditMen`, `FmgrMen`, and all 22 pulldown
//! menus even when launched standalone without an external `MENU.AML` file.

use crate::menu::{UiMenu, UiMenuItem};
use std::collections::HashMap;

fn menu_from(name: &str, entries: &[(&str, Option<&str>)]) -> UiMenu {
    let items = entries
        .iter()
        .enumerate()
        .map(|(idx, &(label, sub))| UiMenuItem::new(label, sub.map(str::to_string), idx))
        .collect();
    UiMenu::new(name, items)
}

/// Default `EditMen` top menubar matching `MENU.AML`.
pub fn default_edit_menubar() -> UiMenu {
    menu_from(
        "__bar_1",
        &[
            ("&File", Some("editFile")),
            ("&Window", Some("editWindow")),
            ("&Block", Some("editBlock")),
            ("&Search", Some("editSearch")),
            ("F&old", Some("editFold")),
            ("&Edit", Some("editEdit")),
            ("&Clip", Some("editClip")),
            ("&Print", Some("editPrint")),
            ("Se&t", Some("editSet")),
            ("M&acro", Some("editMacro")),
            ("&Help", Some("editHelp")),
        ],
    )
}

/// Default `FmgrMen` top menubar matching `browse.png`, `file.png`, `windows.png`, `mark.png`.
pub fn default_fmgr_menubar() -> UiMenu {
    menu_from(
        "__bar_1",
        &[
            ("&File", Some("fmgrFile")),
            ("&Window", Some("fmgrWindow")),
            ("&Mark", Some("fmgrMark")),
            ("&Command", Some("fmgrCommand")),
            ("&Sort", Some("fmgrSort")),
            ("&Print", Some("fmgrPrint")),
            ("Se&t", Some("fmgrSet")),
            ("M&acro", Some("editMacro")),
            ("&Help", Some("editHelp")),
        ],
    )
}

/// All 22 pulldown & popup menus reconstructed directly from Aurora/32 screenshots & `MENU.AML`.
pub fn default_menus() -> HashMap<String, UiMenu> {
    let mut map = HashMap::new();
    let list = vec![
        // --- File Manager pulldown menus (exact match with file.png, windows.png, mark.png) ---
        menu_from(
            "fmgrFile",
            &[
                (" &New                 <ctrl n> ", None),
                (" &Open..               <alt e> ", None),
                (" Open &Binary..                ", None),
                (" Open Last&..          <alt z> ", None),
                (" &Parent          <ctrl baksp> ", None),
                (" R&efresh                      ", None),
                (" &Tree..                       ", None),
                ("─", None),
                (" E&dit List                    ", None),
                (" Open &List..                  ", None),
                (" &Replace List..               ", None),
                (" &Save List As..               ", None),
                ("─", None),
                (" &Close                <alt q> ", None),
                (" Close &All            <alt x> ", None),
                ("─", None),
                (" Abo&ut..                      ", None),
            ],
        ),
        menu_from(
            "fmgrWindow",
            &[
                (" &Restore                      ", None),
                (" &Move/Size        <ctrl f5>   ", None),
                (" P&an              <ctrl f6>   ", None),
                (" M&inimize                     ", None),
                (" Ma&ximize          <ctrl z>   ", None),
                (" &Next              <ctrl a>   ", None),
                (" &Prev                         ", None),
                (" &List..             <alt w>   ", None),
                ("─", None),
                (" Ca&scade         <shift f5>   ", None),
                (" Tile &Horz       <shift f4>   ", None),
                (" Tile &Vert       <shift f3>   ", None),
                ("─", None),
                (" Pr&ompt Style..               ", None),
            ],
        ),
        menu_from(
            "fmgrMark",
            &[
                (" Mark &Toggle     <space> ", None),
                ("─", None),
                (" &Mark All        <alt m> ", None),
                (" &Unmark All      <alt u> ", None),
            ],
        ),
        menu_from(
            "fmgrCommand",
            &[
                (" &Open                  <enter> ", None),
                (" Open &Binary         <shift b> ", None),
                (" Open &File List      <shift f> ", None),
                (" Open &Key Macro      <shift k> ", None),
                ("─", None),
                (" &Move..              <shift m> ", None),
                (" &Copy..              <shift c> ", None),
                (" &Delete     <del> or <shift d> ", None),
                (" Re&name..            <shift n> ", None),
                ("─", None),
                (" &Run                 <shift r> ", None),
                (" &Print               <shift p> ", None),
                (" Remove &Line         <shift l> ", None),
                (" &Statistics..                  ", None),
                ("─", None),
                (" &Touch               <shift t> ", None),
                (" &Attributes..        <shift a> ", None),
                (" Scan F&iles..        <shift i> ", None),
                (" Cr&eate Directory..            ", None),
            ],
        ),
        menu_from(
            "fmgrSort",
            &[
                (" &Name           <alt n> ", None),
                (" &Extension              ", None),
                (" &Size           <alt s> ", None),
                (" &Date-Time      <alt d> ", None),
                (" Default &Order  <alt o> ", None),
            ],
        ),
        menu_from(
            "fmgrPrint",
            &[
                (" Print &Formfeed      ", None),
                (" Print &Settings..    ", None),
            ],
        ),
        menu_from(
            "fmgrSet",
            &[
                (" &File Manager Options..         ", None),
                (" &Line Delimiter Options..       ", None),
                (" &Video Options..                ", None),
                ("─", None),
                (" &Configuration and Setup..      ", None),
                (" Save Co&nfiguration             ", None),
                ("─", None),
                (" &Recompile the Editor  <alt f2> ", None),
            ],
        ),
        // --- Edit Window pulldown menus (exact match with MENU.AML) ---
        menu_from(
            "editFile",
            &[
                (" &New                  <ctrl n> ", None),
                (" &Open..                <alt e> ", None),
                (" Open &Binary..                 ", None),
                (" Open and &Insert..     <alt i> ", None),
                (" &Rename..              <alt n> ", None),
                (" &Save                     <f3> ", None),
                (" Sa&ve As..                     ", None),
                ("─", None),
                (" &File Manager..           <f4> ", None),
                (" &Tree..                        ", None),
                (" Ne&xt               <ctrl del> ", None),
                (" &Prev               <ctrl ins> ", None),
                (" &List..                <alt -> ", None),
                ("─", None),
                (" &Close                 <alt q> ", None),
                (" Close &All             <alt x> ", None),
                (" Sav&e and Close       <ctrl x> ", None),
                (" Save an&d Close All            ", None),
                ("─", None),
                (" Abo&ut..                       ", None),
            ],
        ),
        menu_from(
            "editWindow",
            &[
                (" &Restore                      ", None),
                (" &Move/Size         <ctrl f5>  ", None),
                (" P&an               <ctrl f6>  ", None),
                (" M&inimize                     ", None),
                (" Ma&ximize           <ctrl z>  ", None),
                (" &Next               <ctrl a>  ", None),
                (" &Prev                         ", None),
                (" &List..              <alt w>  ", None),
                ("─", None),
                (" &Copy               <ctrl c>  ", None),
                (" Split Hor&z          <alt h>  ", None),
                (" Split Ver&t          <alt v>  ", None),
                ("─", None),
                (" Ca&scade          <shift f5>  ", None),
                (" Tile &Horz        <shift f4>  ", None),
                (" Tile &Vert        <shift f3>  ", None),
                ("─", None),
                (" Tool &Bar          <ctrl f8>  ", None),
                (" Pr&ompt Style..               ", None),
            ],
        ),
        menu_from(
            "editMark",
            &[
                (" Mark &Line         <alt l> ", None),
                (" Mark &Column       <alt b> ", None),
                (" Mark C&haracter    <alt a> ", None),
                (" Mark &Word         <alt 1> ", None),
                (" Mark to &EOL       <alt 2> ", None),
                (" Mark &Paragraph    <alt 3> ", None),
                ("─", None),
                (" &Unmark            <alt u> ", None),
            ],
        ),
        menu_from(
            "editBlock",
            &[
                (" Mar&k..                     ► ", Some("editMark")),
                (" &Copy                <alt c>  ", None),
                (" &Move                <alt m>  ", None),
                (" Copy &Over           <alt o>  ", None),
                (" Mo&ve Over          <ctrl m>  ", None),
                (" &Delete              <alt d>  ", None),
                (" &Indent           <shift f8>  ", None),
                (" UnInden&t         <shift f7>  ", None),
                ("─", None),
                (" &Fill            <ctrl k><f>  ", None),
                (" S&ave..          <ctrl k><s>  ", None),
                (" &Sort            <ctrl k><o>  ", None),
                (" Lo&wercase       <ctrl k><l>  ", None),
                (" U&ppercase       <ctrl k><u>  ", None),
                ("─", None),
                (" Ce&nter          <ctrl k><c>  ", None),
                (" &Left Justify                 ", None),
                (" Ri&ght Justify                ", None),
                (" &Reformat            <alt r>  ", None),
                (" R&eformat Right      <alt y>  ", None),
            ],
        ),
        menu_from(
            "editSearch",
            &[
                (" &Find..         <f5> or <ctrl f> ", None),
                (" Re&place..              <ctrl g> ", None),
                (" &Repeat Last Find/Repl  <ctrl l> ", None),
                (" &Scan Files..           <ctrl s> ", None),
                (" &Incremental Search     <ctrl i> ", None),
                (" Find &Occurrences..     <ctrl h> ", None),
                ("─", None),
                (" &Quick Bookmark         <ctrl 2> ", None),
                (" Pre&v Bookmark          <ctrl 6> ", None),
                (" Place &Bookmark..                ", None),
                (" &Go to Bookmark..                ", None),
                ("─", None),
                (" Go to &Line..           <ctrl j> ", None),
                (" Go to Bloc&k Start      <ctrl b> ", None),
                (" Go to Block En&d                 ", None),
                (" Go to Ne&xt Fold         <alt 7> ", None),
                ("─", None),
                (" Find &Matching Char     <alt f3> ", None),
                (" Go to Compiler &Error   <alt f7> ", None),
            ],
        ),
        menu_from(
            "editFold",
            &[
                (" &Fold Next Line          <alt 8> ", None),
                (" &Unfold Next Line        <alt 9> ", None),
                ("─", None),
                (" Crea&te Fold                     ", None),
                (" &Open Fold              <alt \\>  ", None),
                (" &Close Fold             <alt \\>  ", None),
                (" &Remove Fold             <alt g> ", None),
                ("─", None),
                (" Fold Bloc&k              <alt f> ", None),
                (" Fold Block Fl&at                 ", None),
                (" O&pen Block Folds                ", None),
                (" C&lose Block Folds               ", None),
                (" Re&move Block Folds              ", None),
                ("─", None),
                (" Ope&n All Folds          <alt [> ", None),
                (" Clo&se All Folds         <alt ]> ", None),
                (" Remo&ve All Folds        <alt 0> ", None),
                ("─", None),
                (" &Export without Folds..          ", None),
                (" E&xport Block without Folds..    ", None),
            ],
        ),
        menu_from(
            "editEdit",
            &[
                (" &Undo                  <ctrl u> ", None),
                (" &Redo                  <ctrl y> ", None),
                ("─", None),
                (" &Insert Line       <ctrl enter> ", None),
                (" &Delete Line       <ctrl baksp> ", None),
                (" &Join Line              <alt j> ", None),
                (" &Split Line             <alt s> ", None),
                ("─", None),
                (" Ce&nter Line            <alt 6> ", None),
                (" &Comment Line          <alt f1> ", None),
                (" Delete Right &Word     <ctrl t> ", None),
                (" Du&plicate Line         <alt 4> ", None),
                (" &Erase to End              <f6> ", None),
                (" Sw&ap Lines             <alt 5> ", None),
                ("─", None),
                (" Ascii C&hart..          <alt => ", None),
                (" Date/&Time Stamp    <ctrl k><t> ", None),
                (" Enter &Literal..       <ctrl [> ", None),
                (" E&xpand Tabs        <ctrl k><x> ", None),
                (" Hi&ghlight Word        <ctrl \\> ", None),
            ],
        ),
        menu_from(
            "editClip",
            &[
                (" Cu&t                          <grey-> ", None),
                (" Cut &Append              <ctrl grey-> ", None),
                ("─", None),
                (" &Copy                         <grey+> ", None),
                (" Cop&y Append             <ctrl grey+> ", None),
                (" Copy to &Windows      <ctrl k><grey+> ", None),
                ("─", None),
                (" &Paste                        <grey*> ", None),
                (" Paste &Over              <ctrl grey*> ", None),
                (" Paste &from Windows   <ctrl k><grey*> ", None),
                ("─", None),
                (" C&lear                   <ctrl grey/> ", None),
                (" Current Clip&board..                  ", None),
            ],
        ),
        menu_from(
            "editPrint",
            &[
                (" Print &Formfeed      ", None),
                ("─", None),
                (" &Header/Footer..     ", None),
                (" Printer &Settings..  ", None),
            ],
        ),
        menu_from(
            "editSet",
            &[
                (" &AutoIndent                     ", None),
                (" &Backup                         ", None),
                (" Line &Draw             <ctrl d> ", None),
                (" Line St&yle..                 ► ", Some("LineStyle")),
                (" &Hex View                       ", None),
                (" &Match Character                ", None),
                (" &Smart Tabs                     ", None),
                (" Synta&x Highlighting            ", None),
                (" &Translate             <alt f4> ", None),
                (" &Undo                           ", None),
                (" &Variable Tabs                  ", None),
                (" &Word Wrap                      ", None),
                (" &Live Word Wrap        <ctrl w> ", None),
                ("─", None),
                (" Mar&gins and Tabs..             ", None),
                (" L&ine Delimiter Options..       ", None),
                (" Video &Options..                ", None),
                ("─", None),
                (" &Configuration and Setup..      ", None),
                (" Save Co&nfiguration             ", None),
                (" &Recompile the Editor  <alt f2> ", None),
            ],
        ),
        menu_from(
            "LineStyle",
            &[
                (" &Single               ┌──┐ ", None),
                (" Double &Horizontal    ╒══╕ ", None),
                (" Double &Vertical      ╓──╖ ", None),
                (" &Double               ╔══╗ ", None),
                (" &Eraser                    ", None),
            ],
        ),
        menu_from(
            "editMacro",
            &[
                (" &Record Toggle        <ctrl r> ", None),
                (" &Play                 <ctrl e> ", None),
                (" &Erase                         ", None),
                (" Era&se All                     ", None),
                (" Ope&n..                        ", None),
                (" Sa&ve..                        ", None),
                (" &Assign to Key..               ", None),
                ("─", None),
                (" &Macro List..       <ctrl f12> ", None),
                (" &Key Assignments..             ", None),
                (" Sho&w Available Keys..         ", None),
                ("─", None),
                (" Macro E&xpression..   <ctrl v> ", None),
                (" R&un Macro..                   ", None),
                (" Compi&le Macro..               ", None),
                ("─", None),
                (" OS &Command..         <alt f9> ", None),
                (" &OS Capture..         <alt f8> ", None),
                (" OS S&hell                 <f9> ", None),
            ],
        ),
        menu_from(
            "editHelp",
            &[
                (" &User's Guide Topics                     ", None),
                (" User's &Guide                            ", None),
                (" User &Tips                               ", None),
                ("─", None),
                (" &Language Reference Topics               ", None),
                (" Language &Reference                      ", None),
                ("─", None),
                (" &Function Reference          <shift f2>  ", None),
                (" Function &Quick Reference    <shift f1>  ", None),
                ("─", None),
                (" &Ordering Information                    ", None),
            ],
        ),
        menu_from("ync", &[(" &Yes ", None), (" &No ", None), (" &Cancel ", None)]),
        menu_from("ok", &[(" O&k ", None), (" &Cancel ", None)]),
        menu_from("rac", &[(" &Replace ", None), (" &Append ", None), (" &Cancel ", None)]),
    ];
    for m in list {
        map.insert(m.name.clone(), m);
    }
    map
}
