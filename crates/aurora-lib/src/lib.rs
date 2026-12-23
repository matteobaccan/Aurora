// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Ricostruzione open-source di `LIB.X` (gerarchia oggetti `a`/`mon`/`win`/`edit`/`fmgr`/`prompt`/`popup`
//! e tutte le ~114 funzioni di libreria documentate in `docs/specs/04-LIBX-RECONSTRUCTION.md`).
//!
//! Milestone M7: libreria `lib.aml` incorporata e sovrascrivibile su disco.

/// Sorgente AML incorporato per la libreria standard (sostituisce `LIB.X`).
pub const EMBEDDED_LIB_AML: &str = include_str!("../aml/lib.aml");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_lib_aml_is_present() {
        assert!(EMBEDDED_LIB_AML.contains("object a"));
    }
}
