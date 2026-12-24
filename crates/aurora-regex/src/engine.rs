// Copyright (c) 2026 Matteo Baccan
// https://github.com/matteobaccan/Aurora
// SPDX-License-Identifier: MIT

//! Motore di esecuzione bytecode (NFA a backtracking controllato) per Aurora RegExp.

use crate::parser::{CharClass, Expr, QuantKind};

/// Istruzione della piccola VM RegExp.
#[derive(Debug, Clone)]
pub(crate) enum Inst {
    Match,
    AnchorStart,
    AnchorEnd,
    AnyChar,
    Literal(char),
    Class(CharClass),
    SaveStart(usize),
    SaveEnd(usize),
    Jump(usize),
    /// Prova prima `first`, e in caso di fallimento fa backtrack su `second`.
    Split { first: usize, second: usize },
}

pub(crate) fn compile_expr(expr: &Expr) -> Vec<Inst> {
    let mut code = Vec::new();
    emit(expr, &mut code);
    code.push(Inst::Match);
    code
}

fn emit(expr: &Expr, code: &mut Vec<Inst>) {
    match expr {
        Expr::Empty => {}
        Expr::AnchorStart => code.push(Inst::AnchorStart),
        Expr::AnchorEnd => code.push(Inst::AnchorEnd),
        Expr::AnyChar => code.push(Inst::AnyChar),
        Expr::Literal(c) => code.push(Inst::Literal(*c)),
        Expr::Class(cc) => code.push(Inst::Class(cc.clone())),
        Expr::Group { index, inner } => {
            if *index <= 9 {
                code.push(Inst::SaveStart(*index));
                emit(inner, code);
                code.push(Inst::SaveEnd(*index));
            } else {
                emit(inner, code);
            }
        }
        Expr::Concat(items) => {
            for item in items {
                emit(item, code);
            }
        }
        Expr::Alt(branches) => {
            if branches.is_empty() {
                return;
            }
            if branches.len() == 1 {
                emit(&branches[0], code);
                return;
            }
            let mut end_jumps = Vec::new();
            for (i, branch) in branches.iter().enumerate() {
                let is_last = i + 1 == branches.len();
                if !is_last {
                    let split_pc = code.len();
                    code.push(Inst::Split { first: split_pc + 1, second: 0 });
                    emit(branch, code);
                    let jmp_pc = code.len();
                    code.push(Inst::Jump(0));
                    end_jumps.push(jmp_pc);
                    let next_pc = code.len();
                    if let Inst::Split { second, .. } = &mut code[split_pc] {
                        *second = next_pc;
                    }
                } else {
                    emit(branch, code);
                }
            }
            let end_pc = code.len();
            for jmp_pc in end_jumps {
                if let Inst::Jump(target) = &mut code[jmp_pc] {
                    *target = end_pc;
                }
            }
        }
        Expr::Repeat { inner, kind } => match kind {
            QuantKind::Optional => {
                // Prova prima 1 occorrenza, poi 0 (greedy).
                let split_pc = code.len();
                code.push(Inst::Split { first: split_pc + 1, second: 0 });
                emit(inner, code);
                let after = code.len();
                if let Inst::Split { second, .. } = &mut code[split_pc] {
                    *second = after;
                }
            }
            QuantKind::ZeroOrMoreLazy => {
                // `*` in Aurora: chiusura minima (prova prima uscita, poi corpo).
                let split_pc = code.len();
                code.push(Inst::Split { first: 0, second: split_pc + 1 });
                emit(inner, code);
                code.push(Inst::Jump(split_pc));
                let after = code.len();
                if let Inst::Split { first, .. } = &mut code[split_pc] {
                    *first = after;
                }
            }
            QuantKind::OneOrMoreLazy => {
                // `+` in Aurora: almeno 1, chiusura minima (dopo il corpo prova prima uscita, poi ripeti).
                let body_pc = code.len();
                emit(inner, code);
                let split_pc = code.len();
                code.push(Inst::Split { first: split_pc + 1, second: body_pc });
            }
            QuantKind::ZeroOrMoreGreedy => {
                // `@` in Aurora: chiusura massima (prova prima corpo, poi uscita).
                let split_pc = code.len();
                code.push(Inst::Split { first: split_pc + 1, second: 0 });
                emit(inner, code);
                code.push(Inst::Jump(split_pc));
                let after = code.len();
                if let Inst::Split { second, .. } = &mut code[split_pc] {
                    *second = after;
                }
            }
            QuantKind::OneOrMoreGreedy => {
                // `#` in Aurora: almeno 1, chiusura massima (dopo il corpo prova prima ripeti, poi uscita).
                let body_pc = code.len();
                emit(inner, code);
                let split_pc = code.len();
                code.push(Inst::Split { first: body_pc, second: split_pc + 1 });
            }
        },
    }
}

/// Risultato interno del match (indici in carattere all'interno del vettore `chars`).
pub(crate) struct RawMatch {
    pub start: usize,
    pub end: usize,
    /// Gruppi 1..=9 come `(start_char_idx, end_char_idx)`.
    pub groups: [Option<(usize, usize)>; 10],
}

/// Esegue il match ancorato esattamente a `start_pos` all'interno dei limiti `[bound_start, bound_end]`.
pub(crate) fn match_at(
    code: &[Inst],
    chars: &[char],
    start_pos: usize,
    bound_start: usize,
    bound_end: usize,
    ignore_case: bool,
) -> Option<RawMatch> {
    const MAX_STEPS: usize = 200_000;

    #[derive(Clone)]
    struct Frame {
        pc: usize,
        pos: usize,
        starts: [Option<usize>; 10],
        ends: [Option<usize>; 10],
    }

    let mut stack = vec![Frame {
        pc: 0,
        pos: start_pos,
        starts: [None; 10],
        ends: [None; 10],
    }];

    // Evita loop infiniti su ripetizioni di sub-espressioni che consumano 0 caratteri.
    let mut visited_zero = std::collections::HashSet::<(usize, usize)>::new();
    let mut steps = 0usize;

    while let Some(mut f) = stack.pop() {
        loop {
            steps += 1;
            if steps > MAX_STEPS {
                return None;
            }
            match &code[f.pc] {
                Inst::Match => {
                    let mut groups = [None; 10];
                    groups[0] = Some((start_pos, f.pos));
                    for (i, slot) in groups.iter_mut().enumerate().skip(1) {
                        if let (Some(s), Some(e)) = (f.starts[i], f.ends[i]) {
                            *slot = Some((s, e));
                        }
                    }
                    return Some(RawMatch {
                        start: start_pos,
                        end: f.pos,
                        groups,
                    });
                }
                Inst::AnchorStart => {
                    if f.pos != bound_start {
                        break;
                    }
                    f.pc += 1;
                }
                Inst::AnchorEnd => {
                    if f.pos != bound_end {
                        break;
                    }
                    f.pc += 1;
                }
                Inst::AnyChar => {
                    if f.pos >= bound_end {
                        break;
                    }
                    f.pos += 1;
                    f.pc += 1;
                }
                Inst::Literal(expected) => {
                    if f.pos >= bound_end {
                        break;
                    }
                    let actual = chars[f.pos];
                    let ok = if ignore_case {
                        char_eq_ignore_case(actual, *expected)
                    } else {
                        actual == *expected
                    };
                    if !ok {
                        break;
                    }
                    f.pos += 1;
                    f.pc += 1;
                }
                Inst::Class(cc) => {
                    if f.pos >= bound_end || !cc.matches(chars[f.pos]) {
                        break;
                    }
                    f.pos += 1;
                    f.pc += 1;
                }
                Inst::SaveStart(idx) => {
                    f.starts[*idx] = Some(f.pos);
                    f.pc += 1;
                }
                Inst::SaveEnd(idx) => {
                    f.ends[*idx] = Some(f.pos);
                    f.pc += 1;
                }
                Inst::Jump(target) => {
                    // Se stiamo saltando indietro senza avanzare `pos`, rompi il ciclo.
                    if *target <= f.pc && !visited_zero.insert((*target, f.pos)) {
                        break;
                    }
                    f.pc = *target;
                }
                Inst::Split { first, second } => {
                    // Push `second` sullo stack (verrà provato se `first` fallisce).
                    let mut alt = f.clone();
                    alt.pc = *second;
                    stack.push(alt);
                    // Protezione zero-progress sui loop backward.
                    if *first <= f.pc && !visited_zero.insert((*first, f.pos)) {
                        break;
                    }
                    f.pc = *first;
                }
            }
        }
    }
    None
}

#[inline]
pub(crate) fn char_eq_ignore_case(a: char, b: char) -> bool {
    if a == b {
        return true;
    }
    if a.is_ascii() && b.is_ascii() {
        return a.eq_ignore_ascii_case(&b);
    }
    a.to_lowercase().eq(b.to_lowercase())
}
