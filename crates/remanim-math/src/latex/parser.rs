//! Parser core: struct Parser + traversal sequence/group/arg.

use super::error::LatexError;
use super::helpers::{attach, collect_chars};
use super::lexer::Tok;
use crate::node::{classify, MathNode, SymbolClass};

pub(super) struct Parser {
    pub(super) tokens: Vec<Tok>,
    pub(super) positions: Vec<usize>,
    pub(super) pos: usize,
    pub(super) warnings: Vec<String>,
}

impl Parser {
    pub(super) fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    pub(super) fn next(&mut self) -> Option<&Tok> {
        let t = self.tokens.get(self.pos);
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    /// Posisi token yang BARUSAN dikonsumsi (untuk error perintah).
    pub(super) fn consumed(&self) -> usize {
        if self.pos == 0 {
            return 0;
        }
        self.positions
            .get(self.pos - 1)
            .or_else(|| self.positions.last())
            .copied()
            .unwrap_or(0)
    }

    /// Posisi token saat ini, mundur ke token terakhir bila sudah di ujung.
    pub(super) fn here_or_last(&self) -> usize {
        self.positions
            .get(self.pos)
            .or_else(|| self.positions.last())
            .copied()
            .unwrap_or(0)
    }

    pub(super) fn err(&self, msg: impl Into<String>) -> LatexError {
        LatexError::new(msg, Some(self.here_or_last()))
    }

    pub(super) fn err_cmd(&self, msg: impl Into<String>, cmd: impl Into<String>) -> LatexError {
        LatexError {
            message: msg.into(),
            position: Some(self.consumed()),
            command: Some(cmd.into()),
        }
    }

    /// Parse di level paling atas (tidak mengonsumsi Close).
    pub(super) fn parse_sequence(&mut self) -> Result<Vec<MathNode>, LatexError> {
        let mut out = Vec::new();
        while let Some(t) = self.peek().cloned() {
            match t {
                Tok::Close => break,
                Tok::Open => {
                    self.next();
                    let inner = self.parse_group()?;
                    out.push(MathNode::Row(inner));
                }
                Tok::Sup | Tok::Sub => {
                    self.next();
                    let arg = self.parse_arg()?;
                    let base = match out.pop() {
                        Some(b) => b,
                        None => return Err(self.err("'^' atau '_' tanpa node dasar")),
                    };
                    out.push(attach(&base, arg, t == Tok::Sup, &mut self.warnings));
                }
                Tok::Command(cmd) => {
                    self.next();
                    out.push(self.command_node(&cmd)?);
                }
                Tok::Char(ch) => {
                    self.next();
                    out.push(MathNode::Symbol {
                        ch,
                        class: classify(ch),
                    });
                }
            }
        }
        Ok(out)
    }

    /// Parse sampai '}' (mengonsumsi '}').
    pub(super) fn parse_group(&mut self) -> Result<Vec<MathNode>, LatexError> {
        let mut out = Vec::new();
        loop {
            let t = match self.peek().cloned() {
                Some(t) => t,
                None => return Err(self.err("group '{' belum ditutup")),
            };
            match t {
                Tok::Close => {
                    self.next();
                    return Ok(out);
                }
                Tok::Open => {
                    self.next();
                    let inner = self.parse_group()?;
                    out.push(MathNode::Row(inner));
                }
                Tok::Sup | Tok::Sub => {
                    self.next();
                    let arg = self.parse_arg()?;
                    let base = match out.pop() {
                        Some(b) => b,
                        None => return Err(self.err("'^' atau '_' tanpa node dasar")),
                    };
                    out.push(attach(&base, arg, t == Tok::Sup, &mut self.warnings));
                }
                Tok::Command(cmd) => {
                    self.next();
                    out.push(self.command_node(&cmd)?);
                }
                Tok::Char(ch) => {
                    self.next();
                    out.push(MathNode::Symbol {
                        ch,
                        class: classify(ch),
                    });
                }
            }
        }
    }

    /// Argumen tunggal: `{...}` | `\cmd` | karakter tunggal.
    pub(super) fn parse_arg(&mut self) -> Result<MathNode, LatexError> {
        let t = match self.peek().cloned() {
            Some(t) => t,
            None => return Err(self.err("argumen hilang di akhir")),
        };
        match t {
            Tok::Open => {
                self.next();
                let inner = self.parse_group()?;
                Ok(MathNode::Row(inner))
            }
            Tok::Command(cmd) => {
                self.next();
                self.command_node(&cmd)
            }
            Tok::Char(ch) => {
                self.next();
                Ok(MathNode::Symbol {
                    ch,
                    class: classify(ch),
                })
            }
            Tok::Close => Err(self.err("'}' tidak terduga sebagai argumen")),
            Tok::Sup | Tok::Sub => Err(self.err("'^'/'_' tidak terduga sebagai argumen")),
        }
    }

    /// Ambil nama environment dari argumen `{matrix}` dst.
    pub(super) fn parse_env_name(&mut self) -> Result<String, LatexError> {
        let arg = self.parse_arg()?;
        let mut name = String::new();
        collect_chars(&arg, &mut name);
        if name.is_empty() {
            return Err(self.err("nama environment kosong"));
        }
        Ok(name)
    }
}
