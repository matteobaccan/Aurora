# 30 — Final `LIB.X` Micro-Tail & Intentional 1998 Exclusions (M32 / v1.7.0)

**Version**: `1.7.0` (folded into current `v1.7.0` release)  
**Milestone**: **M32** — 100% Portable Parity Closure

## Scope

1. **Prompt History Navigation & Modal Picker from AML (`lib.aml`, `host.rs`)**
   - `addhistory` resets per-history cursor index `_histidx_<name>`.
   - `nexthist` / `prevhist` cycle through `_histlist_<name>` (1-based `splitstr "\n"`).
   - `pophistory` removes and returns the top item, promoting the next item to `_hist_<name>`.
   - `askhistory` opens an interactive modal `PopupList` via `__ui_list_popup` when `__ui_has_modal` is truthy.

2. **Multi-Window Desktop Persistence from AML (`lib.aml`, `host.rs`, `app/mod.rs`)**
   - `savedesk` / `opendesk` / `restoredesk` delegate to `AuroraApp::save_desktop` / `load_desktop` via `__desk_save` / `__desk_open` (`default.prj` default).

3. **Remaining Window & Menu Wrappers from AML (`lib.aml`, `host.rs`, `app/mod.rs`)**
   - `sizekey` → `EnterSizeKeyMode` (`kbd_move_size_mode = true`).
   - `pankey` → `EnterPanMode` (`pan_mode = true`).
   - `setdraw [flag]` → `SetLineDraw` (`0=Off, 1=Single, 2=Double, 3=DoubleHorz, 4=DoubleVert`, omitted toggles).
   - `submenu name` → `__ui_submenu` (case-insensitive lookup in `WindowManager::menus`).

## Intentionally Excluded Aurora/32 v3.3 (1998) Features

| Feature / Function | Reason Not Ported |
|---|---|
| Binary `.X` bytecode execution (precompiled 1998 VM format) | Aurora-RS compiles and executes `.AML` sources directly (147/147 original compilable files in `D:\a` pass). Proprietary 1998 bytecode is obsolete and not needed. |
| Raw x86 / memory access (`machine`, `peek`, `poke`, `addr`) | Unsafe 32-bit DOS/Win9x real-memory manipulation; blocked by modern OS memory protection and unused across all 148 `.AML` files. |
| `swapfiles` (DOS EMS/XMS/disk swap manager) | Modern OSes provide virtual memory and 64-bit address spaces. |
| `speaker` (hardware PC speaker beep frequency/duration) | Legacy PC hardware port I/O; modern terminals lack direct piezo-speaker access. |
| Hardware VGA `videomode` / `videoborder` / `setvideo` | Modern terminal emulators control font/window/overscan dimensions externally; Aurora-RS adapts dynamically to terminal resize events. |
| Raw DOS/Win9x `LPT1` port printing | Replaced by cross-platform paginated file/device output via `PrintConfig`. |
| Win32-only `library` DLL bindings (`SetConsoleTitleA`, `ShellExecuteA`) | Already guarded by `#if getos == "Win32Console"` in `EXT.AML`; replaced by native cross-platform terminal title and process launch shims. |

## Verification

- End-to-end test `m32_final_libx_tail_history_desktop_sizekey_pankey_setdraw_and_submenu` in `crates/aurora-cli/src/main.rs`.
- Full workspace checks across all 8 crates including all 8 original 1998 `D:\a` Aurora/32 integration tests.
