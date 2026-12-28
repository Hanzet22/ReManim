//! Environment matriks & alignment (parse_matrix).

use super::error::LatexError;
use super::lexer::Tok;
use super::parser::Parser;
use super::helpers::{attach, collect_chars};
use crate::node::classify;
use crate::node::{MathNode, MatrixDelim};

impl Parser {
    pub(super) fn parse_matrix(&mut self, name: &str) -> Result<MathNode, LatexError> {
        let delim = match name {
            "matrix" | "array" | "smallmatrix" => MatrixDelim::None,
            "pmatrix" => MatrixDelim::Paren,
            "bmatrix" => MatrixDelim::Bracket,
            "Bmatrix" => MatrixDelim::Brace,
            "cases" => MatrixDelim::Cases,
            "vmatrix" | "Vmatrix" | "matrix*" => MatrixDelim::Bar,
            // alignment: reuse Matrix tanpa delimiter (gather = center
            // tiap baris; align = center per kolom — approximasi)
            "align" | "align*" | "aligned" | "gather" | "gather*" | "gathered" => {
                MatrixDelim::None
            }
            other => {
                return Err(self.err_cmd(
                    format!("environment \\begin{{other}} belum didukung"),
                    "begin",
                ));
            }
        };
        let mut rows: Vec<Vec<MathNode>> = vec![Vec::new()];
        let mut current_cell: Vec<MathNode> = Vec::new();
        // Tutup cell berjalan. `force` = true saat pemisah `&`: cell kosong
        // tetap didorong sebagai Space(0.0) supaya struktur kolom terjaga
        // (penting untuk `\begin{align} & x \\ & y`). Pemisah `\\` dan
        // `\end` hanya menutup cell yang berisi.
        macro_rules! close_cell {
            ($rows:expr, $cell:expr, $force:expr) => {
                if !$cell.is_empty() {
                    $rows
                        .last_mut()
                        .unwrap()
                        .push(MathNode::Row(std::mem::take(&mut $cell)));
                } else if $force {
                    $rows.last_mut().unwrap().push(MathNode::Space(0.0));
                }
            };
        }
        loop {
            // parse satu "atom" cell berjalan
            match self.peek().cloned() {
                None => return Err(self.err("environment tidak ditutup \\end")),
                Some(Tok::Close) => return Err(self.err("environment tidak ditutup \\end")),
                Some(Tok::Command(c)) if c == "end" => {
                    close_cell!(rows, current_cell, false);
                    self.next();
                    let close_name = self.parse_env_name()?;
                    if close_name != name {
                        return Err(self.err_cmd(
                            format!("\\end{{close_name}} tidak cocok dengan \\begin{{name}}"),
                            "end",
                        ));
                    }
                    break;
                }
                Some(Tok::Command(c)) if c == "\\" => {
                    self.next();
                    close_cell!(rows, current_cell, false);
                    rows.push(Vec::new());
                }
                Some(Tok::Command(c)) if c == "&" => {
                    self.next();
                    close_cell!(rows, current_cell, true);
                }
                Some(Tok::Char('&')) => {
                    self.next();
                    close_cell!(rows, current_cell, true);
                }
                Some(Tok::Command(c)) => {
                    self.next();
                    current_cell.push(self.command_node(&c)?);
                }
                Some(Tok::Char(ch)) => {
                    self.next();
                    current_cell.push(MathNode::Symbol {
                        ch,
                        class: classify(ch),
                    });
                }
                Some(Tok::Open) => {
                    self.next();
                    let inner = self.parse_group()?;
                    current_cell.push(MathNode::Row(inner));
                }
                Some(Tok::Sup | Tok::Sub) => {
                    let is_sup = matches!(self.peek(), Some(Tok::Sup));
                    self.next();
                    let arg = self.parse_arg()?;
                    let base = match current_cell.pop() {
                        Some(b) => b,
                        None => return Err(self.err("'^' atau '_' tanpa node dasar")),
                    };
                    current_cell.push(attach(&base, arg, is_sup, &mut self.warnings));
                }
            }
        }
        // buang cell trailing kosong
        rows.retain(|r| !r.is_empty());
        if rows.is_empty() {
            return Err(self.err_cmd("environment matriks kosong", "begin"));
        }
        Ok(MathNode::Matrix { rows, delim })
    }

}
