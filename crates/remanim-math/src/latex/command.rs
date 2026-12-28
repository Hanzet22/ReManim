//! Penanganan per-command (command_node + accent_arg).

use super::error::LatexError;
use super::lexer::Tok;
use super::parser::Parser;
use super::helpers::{attach, classify_delim, map_blackboard, mark_bold, mark_italic, mark_operator, mark_text, thin_space};
use super::symbols::symbol_map;
use crate::node::{classify, MathNode, SymbolClass};

impl Parser {
    pub(super) fn command_node(&mut self, cmd: &str) -> Result<MathNode, LatexError> {
        match cmd {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let num = self.parse_arg()?;
                let den = self.parse_arg()?;
                Ok(MathNode::Frac {
                    num: Box::new(num),
                    den: Box::new(den),
                })
            }
            "binom" | "dbinom" | "tbinom" => {
                let top = self.parse_arg()?;
                let bottom = self.parse_arg()?;
                Ok(MathNode::Binom {
                    top: Box::new(top),
                    bottom: Box::new(bottom),
                })
            }
            "choose" => {
                let top = self.parse_arg()?;
                let bottom = self.parse_arg()?;
                Ok(MathNode::Binom {
                    top: Box::new(top),
                    bottom: Box::new(bottom),
                })
            }
            "sqrt" => {
                // \sqrt[n]{body} — index opsional dalam [...]
                let index = if matches!(self.peek(), Some(Tok::Char('['))) {
                    self.next();
                    let mut idx_chars = Vec::new();
                    while let Some(Tok::Char(c)) = self.peek().cloned() {
                        if c == ']' {
                            break;
                        }
                        idx_chars.push(MathNode::Symbol {
                            ch: c,
                            class: classify(c),
                        });
                        self.next();
                    }
                    if self.peek().is_none() {
                        return Err(self.err("']' tidak ditemukan untuk \\sqrt["));
                    }
                    self.next(); // consume ']'
                    Some(MathNode::Row(idx_chars))
                } else {
                    None
                };
                let body = self.parse_arg()?;
                match index {
                    Some(idx) => Ok(MathNode::Root {
                        body: Box::new(body),
                        index: Box::new(idx),
                    }),
                    None => Ok(MathNode::Sqrt {
                        body: Box::new(body),
                    }),
                }
            }
            "hat" => self.accent_arg('^'),
            "bar" => self.accent_arg('\u{0304}'),
            "dot" => self.accent_arg('\u{0307}'),
            "ddot" => self.accent_arg('\u{0308}'),
            "tilde" | "widetilde" => self.accent_arg('~'),
            "vec" => self.accent_arg('\u{20D7}'),
            "widehat" => self.accent_arg('^'),
            // dekorasi garis: rule poliline di atas/bawah base
            // (beda dengan \bar yang memakai glyph accent combining)
            "overline" => self.accent_arg(crate::node::MARK_OVERLINE_RULE),
            "underline" => self.accent_arg(crate::node::MARK_UNDERLINE_RULE),
            // brace horizontal + label opsional ^{...} / _{...}
            "overbrace" | "underbrace" => {
                let base = self.parse_arg()?;
                let mark = if cmd == "overbrace" {
                    crate::node::MARK_OVERBRACE
                } else {
                    crate::node::MARK_UNDERBRACE
                };
                // `^{...}`/`_{...}` langsung setelahnya = label di luar brace
                let label = if matches!(self.peek(), Some(Tok::Sup) | Some(Tok::Sub)) {
                    self.next();
                    Some(Box::new(self.parse_arg()?))
                } else {
                    None
                };
                Ok(MathNode::Over {
                    base: Box::new(base),
                    mark,
                    label,
                })
            }
            // kotak border mengelilingi base
            "boxed" => self.accent_arg(crate::node::MARK_BOXED),
            // phantom: cadangkan ruang konten tanpa menggambar glyph
            "phantom" | "hphantom" | "vphantom" => {
                let mark = match cmd {
                    "phantom" => crate::node::MARK_PHANTOM,
                    "hphantom" => crate::node::MARK_HPHANTOM,
                    _ => crate::node::MARK_VPHANTOM,
                };
                self.accent_arg(mark)
            }
            // gaya teks: upright / italic / bold / operator
            "text" | "mathrm" => {
                let arg = self.parse_arg()?;
                Ok(mark_text(arg))
            }
            "mathit" | "mathcal" => {
                let arg = self.parse_arg()?;
                Ok(mark_italic(arg))
            }
            "mathbf" => {
                let arg = self.parse_arg()?;
                Ok(mark_bold(arg))
            }
            "operatorname" => {
                let arg = self.parse_arg()?;
                Ok(mark_operator(arg))
            }
            "mathbb" => {
                let arg = self.parse_arg()?;
                Ok(map_blackboard(arg))
            }
            "begin" => {
                let name = self.parse_env_name()?;
                self.parse_matrix(&name)
            }
            "end" => Err(self.err_cmd("\\end tanpa \\begin", "end")),
            "left" | "right" => {
                // delimiter: ambil token berikutnya sebagai simbol, atau
                // \right. (delimiter kosong) -> spasi nol
                match self.peek().cloned() {
                    Some(Tok::Char(c)) => {
                        self.next();
                        Ok(MathNode::Symbol {
                            ch: c,
                            class: classify_delim(c),
                        })
                    }
                    Some(Tok::Command(d)) if d == "." => {
                        self.next();
                        Ok(MathNode::Space(0.0))
                    }
                    _ => Ok(MathNode::Space(0.0)),
                }
            }
            "quad" => Ok(MathNode::Space(1.0)),
            "qquad" => Ok(MathNode::Space(2.0)),
            "," | ";" | ":" | "!" | " " => Ok(MathNode::Space(thin_space(cmd))),
            "{" => Ok(MathNode::Symbol {
                ch: '{',
                class: SymbolClass::Open,
            }),
            "}" => Ok(MathNode::Symbol {
                ch: '}',
                class: SymbolClass::Close,
            }),
            other => match symbol_map(other) {
                Some(ch) => Ok(MathNode::Symbol {
                    ch,
                    class: classify(ch),
                }),
                None => Err(self.err_cmd(format!("perintah \\{other} belum didukung"), other)),
            },
        }
    }

    /// Accent/dekorasi: `mark` pada argumen (tanpa label).
    pub(super) fn accent_arg(&mut self, mark: char) -> Result<MathNode, LatexError> {
        let base = self.parse_arg()?;
        Ok(MathNode::Over {
            base: Box::new(base),
            mark,
            label: None,
        })
    }
}
