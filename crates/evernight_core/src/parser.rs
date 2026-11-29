use crate::ast::*;
use crate::errors::EvernightError;
use crate::token::{Token, TokenType};

const MAX_RECURSION_DEPTH: usize = 64;

type BracketParts = (bool, Option<Expr>, Option<Expr>, Option<Expr>);

pub struct Parser {
    tokens: Vec<Token>,
    current: usize,
    depth: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            current: 0,
            depth: 0,
        }
    }

    fn enter_depth(&mut self) -> Result<(), EvernightError> {
        if self.depth >= MAX_RECURSION_DEPTH {
            let line = self.peek().line;
            let col = self.peek().column;
            return Err(EvernightError::bahaya(
                "STACK",
                line,
                col,
                "Batas kedalaman rekursi sintaks tercapai (Stack Overflow)!",
            ));
        }
        self.depth += 1;
        Ok(())
    }

    fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    pub fn parse(&mut self) -> Result<Vec<Statement>, EvernightError> {
        let mut statements = Vec::new();
        while !self.is_at_end() {
            statements.push(self.statement()?);
        }
        Ok(statements)
    }

    // --- STATEMENTS ---

    fn statement(&mut self) -> Result<Statement, EvernightError> {
        self.enter_depth()?;
        let res = self.statement_inner();
        self.leave_depth();
        res
    }

    fn statement_inner(&mut self) -> Result<Statement, EvernightError> {
        if self.match_token(&TokenType::Variabel) {
            self.var_declaration(false)
        } else if self.match_token(&TokenType::Tetap) {
            self.var_declaration(true)
        } else if self.match_token(&TokenType::Fungsi) {
            self.func_declaration()
        } else if self.match_token(&TokenType::Jika) {
            self.if_statement()
        } else if self.match_token(&TokenType::Cocok) {
            self.match_statement()
        } else if self.match_token(&TokenType::Selama) {
            self.while_statement()
        } else if self.match_token(&TokenType::Untuk) {
            self.for_statement()
        } else if self.match_token(&TokenType::Kembali) {
            self.return_statement()
        } else if self.match_token(&TokenType::Berhenti) {
            let line = self.previous().line;
            Ok(Statement::BreakStatement { line })
        } else if self.match_token(&TokenType::Lanjut) {
            let line = self.previous().line;
            Ok(Statement::ContinueStatement { line })
        } else if self.match_token(&TokenType::Hapus) {
            self.hapus_statement()
        } else if self.match_token(&TokenType::Coba) {
            self.try_catch_statement()
        } else if self.match_token(&TokenType::Lempar) {
            self.throw_statement()
        } else if self.match_token(&TokenType::Pastikan) {
            self.assert_statement()
        } else if self.match_token(&TokenType::Impor) {
            self.import_statement()
        } else if self.match_token(&TokenType::Dari) {
            self.parse_from_import_statement()
        } else if self.check(&TokenType::KurawalBuka) {
            let block = self.block()?;
            Ok(Statement::Block(block))
        } else {
            self.expr_statement()
        }
    }

    fn var_declaration(&mut self, is_const: bool) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let col = self.previous().column;

        if self.check(&TokenType::SikuBuka) || self.check(&TokenType::KurawalBuka) {
            let pattern = self.parse_pattern()?;
            self.consume(
                &TokenType::Sama,
                "Deklarasi destructuring wajib memiliki '=' dan ekspresi nilai awal!",
            )?;
            let init = self.expression()?;
            return Ok(Statement::DestructureDecl {
                pattern,
                init,
                is_const,
                line,
            });
        }

        let name = match self.advance().token_type {
            TokenType::Identifier(name) => name,
            _ => return Err(EvernightError::bahaya(
                "SYNTAX",
                line,
                col,
                "Diharapkan nama pengenal atau pola destructuring setelah kata kunci deklarasi!",
            )),
        };

        let init = if self.match_token(&TokenType::Sama) {
            Some(self.expression()?)
        } else {
            if is_const {
                return Err(EvernightError::bahaya(
                    "SYNTAX",
                    line,
                    col,
                    format!("Konstanta 'tetap {}' wajib memiliki nilai awal!", name),
                ));
            }
            None
        };

        Ok(Statement::VarDecl {
            name,
            init,
            is_const,
            line,
        })
    }

    fn parse_pattern(&mut self) -> Result<Pattern, EvernightError> {
        self.enter_depth()?;
        let res = self.parse_pattern_inner();
        self.leave_depth();
        res
    }

    fn parse_pattern_inner(&mut self) -> Result<Pattern, EvernightError> {
        let line = self.peek().line;
        let col = self.peek().column;

        if self.match_token(&TokenType::SikuBuka) {
            let mut items = Vec::new();
            let mut rest = None;

            if !self.check(&TokenType::SikuTutup) {
                loop {
                    if self.check(&TokenType::SikuTutup) {
                        break;
                    }
                    if self.match_token(&TokenType::TitikTiga) {
                        let rest_tok = self.advance();
                        let rest_name = match rest_tok.token_type {
                            TokenType::Identifier(name) => name,
                            TokenType::Wildcard => "_".to_string(),
                            _ => return Err(EvernightError::bahaya(
                                "SYNTAX",
                                rest_tok.line,
                                rest_tok.column,
                                "Diharapkan nama pengenal setelah '...' pada destructuring daftar!",
                            )),
                        };
                        rest = Some(rest_name);
                        self.match_token(&TokenType::Koma);
                        if !self.check(&TokenType::SikuTutup) {
                            return Err(EvernightError::bahaya(
                                "SYNTAX",
                                self.peek().line,
                                self.peek().column,
                                "Pola sisa '...nama' harus menjadi elemen terakhir dalam destructuring daftar!",
                            ));
                        }
                        break;
                    }

                    let pattern = self.parse_pattern()?;
                    let default = if self.match_token(&TokenType::Sama) {
                        Some(self.expression()?)
                    } else {
                        None
                    };
                    items.push(ListPatternItem { pattern, default });

                    if !self.match_token(&TokenType::Koma) {
                        break;
                    }
                }
            }

            self.consume(
                &TokenType::SikuTutup,
                "Diharapkan ']' penutup pola destructuring daftar!",
            )?;
            Ok(Pattern::Daftar { items, rest, line })
        } else if self.match_token(&TokenType::KurawalBuka) {
            let mut entries = Vec::new();
            let mut rest = None;

            if !self.check(&TokenType::KurawalTutup) {
                loop {
                    if self.check(&TokenType::KurawalTutup) {
                        break;
                    }
                    if self.match_token(&TokenType::TitikTiga) {
                        let rest_tok = self.advance();
                        let rest_name = match rest_tok.token_type {
                            TokenType::Identifier(name) => name,
                            TokenType::Wildcard => "_".to_string(),
                            _ => return Err(EvernightError::bahaya(
                                "SYNTAX",
                                rest_tok.line,
                                rest_tok.column,
                                "Diharapkan nama pengenal setelah '...' pada destructuring kamus!",
                            )),
                        };
                        rest = Some(rest_name);
                        self.match_token(&TokenType::Koma);
                        if !self.check(&TokenType::KurawalTutup) {
                            return Err(EvernightError::bahaya(
                                "SYNTAX",
                                self.peek().line,
                                self.peek().column,
                                "Pola sisa '...nama' harus menjadi entri terakhir dalam destructuring kamus!",
                            ));
                        }
                        break;
                    }

                    let (key, key_is_string) = match &self.peek().token_type {
                        TokenType::Teks(_) => {
                            let TokenType::Teks(s) = self.advance().token_type else {
                                unreachable!();
                            };
                            (s, true)
                        }
                        _ => (
                            self.parse_property_name(
                                "Diharapkan nama kunci kamus pada destructuring!",
                            )?,
                            false,
                        ),
                    };

                    let binding = if self.match_token(&TokenType::TitikDua) {
                        self.parse_pattern()?
                    } else if key_is_string {
                        return Err(EvernightError::bahaya(
                            "SYNTAX",
                            line,
                            col,
                            format!(
                                "Kunci teks \"{}\" pada destructuring kamus wajib diikuti ': nama_variabel'!",
                                key
                            ),
                        ));
                    } else {
                        Pattern::Ident(key.clone())
                    };

                    let default = if self.match_token(&TokenType::Sama) {
                        Some(self.expression()?)
                    } else {
                        None
                    };

                    entries.push(DictPatternEntry {
                        key,
                        binding,
                        default,
                    });

                    if !self.match_token(&TokenType::Koma) {
                        break;
                    }
                }
            }

            self.consume(
                &TokenType::KurawalTutup,
                "Diharapkan '}' penutup pola destructuring kamus!",
            )?;
            Ok(Pattern::Kamus {
                entries,
                rest,
                line,
            })
        } else if self.match_token(&TokenType::Wildcard) {
            Ok(Pattern::Wildcard)
        } else if let TokenType::Identifier(_) = &self.peek().token_type {
            let TokenType::Identifier(name) = self.advance().token_type else {
                unreachable!();
            };
            Ok(Pattern::Ident(name))
        } else {
            Err(EvernightError::bahaya(
                "SYNTAX",
                line,
                col,
                "Diharapkan nama variabel atau pola destructuring!",
            ))
        }
    }

    fn func_declaration(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let col = self.previous().column;

        let name = match self.advance().token_type {
            TokenType::Identifier(name) => name,
            _ => {
                return Err(EvernightError::bahaya(
                    "SYNTAX",
                    line,
                    col,
                    "Diharapkan nama fungsi setelah kata kunci 'fungsi'!",
                ))
            }
        };

        self.consume(
            &TokenType::KurungBuka,
            "Diharapkan '(' setelah nama fungsi!",
        )?;
        let params = self.parameter_list()?;
        self.consume(
            &TokenType::KurungTutup,
            "Diharapkan ')' setelah daftar parameter!",
        )?;

        let body = self.block()?;

        Ok(Statement::FuncDecl {
            name,
            params,
            body,
            line,
        })
    }

    fn hapus_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        if self.check(&TokenType::KurungBuka) {
            let callee = Expr::Identifier {
                name: "hapus".to_string(),
                line,
            };
            self.advance();
            let args = self.parse_call_args()?;
            self.consume(
                &TokenType::KurungTutup,
                "Diharapkan ')' setelah argumen hapus!",
            )?;
            return Ok(Statement::ExprStatement {
                expr: Expr::Call {
                    callee: Box::new(callee),
                    args,
                    line,
                },
                line,
            });
        }
        let target_expr = self.postfix()?;
        match target_expr {
            Expr::Index { .. } | Expr::Property { .. } => Ok(Statement::HapusStatement {
                target: target_expr,
                line,
            }),
            _ => Err(EvernightError::bahaya(
                "SYNTAX",
                line,
                self.previous().column,
                "Target 'hapus' harus berupa indeks daftar (a[i]) atau kunci kamus (k[\"x\"] / k.nama)",
            )),
        }
    }

    fn parameter_list(&mut self) -> Result<Vec<Param>, EvernightError> {
        let mut params = Vec::new();
        let mut seen_default = false;
        let mut seen_variadic = false;
        let mut seen_names = std::collections::HashSet::new();

        if !self.check(&TokenType::KurungTutup) {
            loop {
                if seen_variadic {
                    return Err(EvernightError::bahaya(
                        "SYNTAX",
                        self.peek().line,
                        self.peek().column,
                        "Parameter variadic '...nama' harus berada di posisi paling akhir!",
                    ));
                }

                let is_variadic = self.match_token(&TokenType::TitikTiga);
                let tok = self.advance();
                let line = tok.line;
                let col = tok.column;
                let name = match tok.token_type {
                    TokenType::Identifier(name) => name,
                    _ => {
                        return Err(EvernightError::bahaya(
                            "SYNTAX",
                            line,
                            col,
                            "Diharapkan nama parameter!",
                        ))
                    }
                };

                if !seen_names.insert(name.clone()) {
                    return Err(EvernightError::bahaya(
                        "SYNTAX",
                        line,
                        col,
                        format!("Parameter duplikat '{}' pada deklarasi fungsi!", name),
                    ));
                }

                if is_variadic {
                    if self.check(&TokenType::Sama) {
                        return Err(EvernightError::bahaya(
                            "SYNTAX",
                            self.peek().line,
                            self.peek().column,
                            format!(
                                "Parameter variadic '...{}' tidak boleh memiliki nilai default!",
                                name
                            ),
                        ));
                    }
                    seen_variadic = true;
                    params.push(Param {
                        name,
                        default: None,
                        is_variadic: true,
                    });
                } else {
                    let default = if self.match_token(&TokenType::Sama) {
                        seen_default = true;
                        Some(self.expression()?)
                    } else {
                        if seen_default {
                            return Err(EvernightError::bahaya(
                                "SYNTAX",
                                line,
                                col,
                                format!(
                                    "Parameter wajib '{}' tidak boleh muncul setelah parameter dengan nilai default!",
                                    name
                                ),
                            ));
                        }
                        None
                    };

                    params.push(Param {
                        name,
                        default,
                        is_variadic: false,
                    });
                }

                if !self.match_token(&TokenType::Koma) {
                    break;
                }
            }
        }

        Ok(params)
    }

    fn if_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let condition = self.expression()?;
        if matches!(&self.peek().token_type, TokenType::Identifier(s) if s == "maka") {
            let expr = self.parse_if_expr_maka(Box::new(condition), line)?;
            return Ok(Statement::ExprStatement { expr, line });
        }
        let then_branch = self.block()?;

        let mut elif_branches = Vec::new();
        while self.match_token(&TokenType::LainnyaJika) {
            let elif_cond = self.expression()?;
            let elif_body = self.block()?;
            elif_branches.push((elif_cond, elif_body));
        }

        let else_branch = if self.match_token(&TokenType::Lainnya) {
            Some(self.block()?)
        } else {
            None
        };

        Ok(Statement::IfStatement {
            condition,
            then_branch,
            elif_branches,
            else_branch,
            line,
        })
    }

    fn match_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let expr = self.expression()?;

        self.consume(&TokenType::KurawalBuka, "Diharapkan '{' pada blok 'cocok'!")?;

        let mut cases = Vec::new();
        let mut wildcard = None;
        let mut default = None;

        while !self.check(&TokenType::KurawalTutup) && !self.is_at_end() {
            if self.match_token(&TokenType::Kasus) {
                if self.match_token(&TokenType::Wildcard) {
                    wildcard = Some(self.block()?);
                } else {
                    let case_val = self.expression()?;
                    let case_body = self.block()?;
                    cases.push((case_val, case_body));
                }
            } else if self.match_token(&TokenType::Bawaan) {
                default = Some(self.block()?);
            } else {
                return Err(EvernightError::bahaya(
                    "SYNTAX",
                    self.peek().line,
                    self.peek().column,
                    "Diharapkan 'kasus', 'kasus _', atau 'bawaan' dalam blok 'cocok'!",
                ));
            }
        }

        self.consume(
            &TokenType::KurawalTutup,
            "Diharapkan '}' penutup blok 'cocok'!",
        )?;

        Ok(Statement::MatchStatement {
            expr,
            cases,
            wildcard,
            default,
            line,
        })
    }

    fn while_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let condition = self.expression()?;
        let body = self.block()?;
        Ok(Statement::WhileStatement {
            condition,
            body,
            line,
        })
    }

    fn parse_for_iter(
        &mut self,
        binding: &Pattern,
        line: usize,
        col: usize,
    ) -> Result<ForIter, EvernightError> {
        if self.match_token(&TokenType::Dari) {
            if !matches!(binding, Pattern::Ident(_) | Pattern::Wildcard) {
                return Err(EvernightError::bahaya(
                    "SYNTAX",
                    line,
                    col,
                    "Perulangan rentang 'dari ... sampai ...' hanya mendukung satu nama variabel atau '_'!",
                ));
            }
            let start = self.expression()?;
            self.consume(
                &TokenType::Sampai,
                "Diharapkan 'sampai' setelah batas awal loop!",
            )?;
            let end = self.expression()?;
            Ok(ForIter::Range { start, end })
        } else if self.match_token(&TokenType::Dalam) {
            let col_expr = self.expression()?;
            Ok(ForIter::Collection(col_expr))
        } else {
            Err(EvernightError::bahaya(
                "SYNTAX",
                self.peek().line,
                self.peek().column,
                "Diharapkan 'dari ... sampai ...' atau 'dalam ...' pada loop 'untuk'!",
            ))
        }
    }

    fn for_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let col = self.previous().column;

        let binding = self.parse_pattern()?;
        let iter = self.parse_for_iter(&binding, line, col)?;
        let body = self.block()?;

        Ok(Statement::ForStatement {
            binding,
            iter,
            body,
            line,
        })
    }

    fn return_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let value = if !self.check(&TokenType::KurawalTutup)
            && !self.check(&TokenType::TitikKoma)
            && !self.is_at_end()
        {
            Some(self.expression()?)
        } else {
            None
        };

        self.match_token(&TokenType::TitikKoma);
        Ok(Statement::ReturnStatement { value, line })
    }

    fn try_catch_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let try_block = self.block()?;

        self.consume(
            &TokenType::Tangkap,
            "Diharapkan blok 'tangkap' setelah blok 'coba'!",
        )?;
        self.consume(
            &TokenType::KurungBuka,
            "Diharapkan '(' setelah kata kunci 'tangkap'!",
        )?;

        let catch_var = match self.advance().token_type {
            TokenType::Identifier(name) => name,
            _ => {
                return Err(EvernightError::bahaya(
                    "SYNTAX",
                    self.previous().line,
                    self.previous().column,
                    "Diharapkan nama variabel penampung error dalam 'tangkap(...)!'",
                ))
            }
        };

        self.consume(
            &TokenType::KurungTutup,
            "Diharapkan ')' setelah nama variabel error!",
        )?;
        let catch_block = self.block()?;

        let finally_block = if self.match_token(&TokenType::Akhirnya) {
            Some(self.block()?)
        } else {
            None
        };

        Ok(Statement::TryCatchStatement {
            try_block,
            catch_var,
            catch_block,
            finally_block,
            line,
        })
    }

    fn throw_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let expr = self.expression()?;
        Ok(Statement::ThrowStatement { expr, line })
    }

    fn assert_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        self.consume(&TokenType::KurungBuka, "Diharapkan '(' setelah 'pastikan'!")?;
        let condition = self.expression()?;

        let message = if self.match_token(&TokenType::Koma) {
            Some(self.expression()?)
        } else {
            None
        };

        self.consume(
            &TokenType::KurungTutup,
            "Diharapkan ')' penutup 'pastikan(...)'!",
        )?;

        Ok(Statement::AssertStatement {
            condition,
            message,
            line,
        })
    }

    fn parse_module_path(&mut self, line: usize, col: usize) -> Result<String, EvernightError> {
        match self.advance().token_type {
            TokenType::Teks(name) => Ok(name),
            TokenType::Identifier(mut name) => {
                while self.match_token(&TokenType::Titik) {
                    match self.advance().token_type {
                        TokenType::Identifier(part) => {
                            name.push('.');
                            name.push_str(&part);
                        }
                        _ => {
                            return Err(EvernightError::bahaya(
                                "SYNTAX",
                                line,
                                col,
                                "Diharapkan nama submodul setelah '.' pada path modul!",
                            ));
                        }
                    }
                }
                Ok(name)
            }
            _ => Err(EvernightError::bahaya(
                "SYNTAX",
                line,
                col,
                "Diharapkan nama modul!",
            )),
        }
    }

    fn parse_import_items(
        &mut self,
        line: usize,
        col: usize,
    ) -> Result<Vec<ImportItem>, EvernightError> {
        let mut items = Vec::new();
        loop {
            let name = match self.advance().token_type {
                TokenType::Identifier(n) => n,
                _ => {
                    return Err(EvernightError::bahaya(
                        "SYNTAX",
                        line,
                        col,
                        "Diharapkan nama simbol yang diimpor!",
                    ));
                }
            };
            let alias = if self.match_token(&TokenType::Sebagai) {
                match self.advance().token_type {
                    TokenType::Identifier(a) => Some(a),
                    _ => {
                        return Err(EvernightError::bahaya(
                            "SYNTAX",
                            line,
                            col,
                            "Diharapkan nama alias setelah 'sebagai'!",
                        ));
                    }
                }
            } else {
                None
            };
            items.push(ImportItem { name, alias });
            if !self.match_token(&TokenType::Koma) {
                break;
            }
        }
        Ok(items)
    }

    fn is_selective_import_ahead(&self) -> bool {
        if !matches!(self.peek().token_type, TokenType::Identifier(_)) {
            return false;
        }
        match self.tokens.get(self.current + 1).map(|t| &t.token_type) {
            Some(TokenType::Koma | TokenType::Dari) => true,
            Some(TokenType::Sebagai) => {
                matches!(
                    self.tokens.get(self.current + 2).map(|t| &t.token_type),
                    Some(TokenType::Identifier(_))
                ) && matches!(
                    self.tokens.get(self.current + 3).map(|t| &t.token_type),
                    Some(TokenType::Koma | TokenType::Dari)
                )
            }
            _ => false,
        }
    }

    fn parse_from_import_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let col = self.previous().column;

        let module = self.parse_module_path(line, col)?;
        self.consume(
            &TokenType::Impor,
            "Diharapkan kata kunci 'impor' setelah nama modul pada pernyataan 'dari'!",
        )?;
        let items = self.parse_import_items(line, col)?;

        Ok(Statement::ImportStatement {
            module,
            alias: None,
            items: Some(items),
            line,
        })
    }

    fn import_statement(&mut self) -> Result<Statement, EvernightError> {
        let line = self.previous().line;
        let col = self.previous().column;

        if self.is_selective_import_ahead() {
            let items = self.parse_import_items(line, col)?;
            self.consume(
                &TokenType::Dari,
                "Diharapkan kata kunci 'dari' setelah daftar simbol impor!",
            )?;
            let module = self.parse_module_path(line, col)?;
            return Ok(Statement::ImportStatement {
                module,
                alias: None,
                items: Some(items),
                line,
            });
        }

        let module = self.parse_module_path(line, col)?;

        let alias = if self.match_token(&TokenType::Sebagai) {
            match self.advance().token_type {
                TokenType::Identifier(name) => Some(name),
                _ => {
                    return Err(EvernightError::bahaya(
                        "SYNTAX",
                        line,
                        col,
                        "Diharapkan nama alias setelah 'sebagai'!",
                    ))
                }
            }
        } else {
            None
        };

        Ok(Statement::ImportStatement {
            module,
            alias,
            items: None,
            line,
        })
    }

    fn expr_statement(&mut self) -> Result<Statement, EvernightError> {
        let expr = self.expression()?;
        self.match_token(&TokenType::TitikKoma);
        let line = self.peek().line;
        Ok(Statement::ExprStatement { expr, line })
    }

    fn block(&mut self) -> Result<Block, EvernightError> {
        let line = self.peek().line;
        self.consume(&TokenType::KurawalBuka, "Diharapkan pembuka blok '{'!")?;

        let mut statements = Vec::new();
        while !self.check(&TokenType::KurawalTutup) && !self.is_at_end() {
            statements.push(self.statement()?);
        }

        self.consume(&TokenType::KurawalTutup, "Diharapkan penutup blok '}'!")?;
        Ok(Block { statements, line })
    }

    // --- EXPRESSIONS (Pratt / Precedence Climbing) ---

    pub fn expression(&mut self) -> Result<Expr, EvernightError> {
        self.assignment()
    }

    fn assignment(&mut self) -> Result<Expr, EvernightError> {
        self.enter_depth()?;
        let res = self.assignment_inner();
        self.leave_depth();
        res
    }

    fn assignment_inner(&mut self) -> Result<Expr, EvernightError> {
        let expr = self.null_coalesce()?;

        if self.match_token(&TokenType::Sama) {
            let line = self.previous().line;
            let value = self.assignment()?;
            return Ok(Expr::Assign {
                target: Box::new(expr),
                op: AssignOp::Assign,
                value: Box::new(value),
                line,
            });
        } else if self.match_token(&TokenType::TambahSama) {
            let line = self.previous().line;
            let value = self.assignment()?;
            return Ok(Expr::Assign {
                target: Box::new(expr),
                op: AssignOp::TambahAssign,
                value: Box::new(value),
                line,
            });
        } else if self.match_token(&TokenType::KurangSama) {
            let line = self.previous().line;
            let value = self.assignment()?;
            return Ok(Expr::Assign {
                target: Box::new(expr),
                op: AssignOp::KurangAssign,
                value: Box::new(value),
                line,
            });
        } else if self.match_token(&TokenType::BintangSama) {
            let line = self.previous().line;
            let value = self.assignment()?;
            return Ok(Expr::Assign {
                target: Box::new(expr),
                op: AssignOp::KaliAssign,
                value: Box::new(value),
                line,
            });
        } else if self.match_token(&TokenType::GarisMiringSama) {
            let line = self.previous().line;
            let value = self.assignment()?;
            return Ok(Expr::Assign {
                target: Box::new(expr),
                op: AssignOp::BagiAssign,
                value: Box::new(value),
                line,
            });
        }

        Ok(expr)
    }

    fn null_coalesce(&mut self) -> Result<Expr, EvernightError> {
        let mut expr = self.logical_or()?;

        while self.match_token(&TokenType::TanyaTanya) {
            let line = self.previous().line;
            let right = self.logical_or()?;
            expr = Expr::NullCoalesce {
                left: Box::new(expr),
                right: Box::new(right),
                line,
            };
        }

        Ok(expr)
    }

    fn logical_or(&mut self) -> Result<Expr, EvernightError> {
        let mut expr = self.logical_and()?;

        while self.match_token(&TokenType::Atau) || self.match_token(&TokenType::AtauSimbol) {
            let line = self.previous().line;
            let right = self.logical_and()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::Atau,
                right: Box::new(right),
                line,
            };
        }

        Ok(expr)
    }

    fn logical_and(&mut self) -> Result<Expr, EvernightError> {
        let mut expr = self.equality()?;

        while self.match_token(&TokenType::Dan) || self.match_token(&TokenType::DanSimbol) {
            let line = self.previous().line;
            let right = self.equality()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::Dan,
                right: Box::new(right),
                line,
            };
        }

        Ok(expr)
    }

    fn equality(&mut self) -> Result<Expr, EvernightError> {
        let mut expr = self.relational()?;

        loop {
            if self.match_token(&TokenType::SamaSama) || self.match_token(&TokenType::SamaDengan) {
                let line = self.previous().line;
                let right = self.relational()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::SamaDengan,
                    right: Box::new(right),
                    line,
                };
            } else if self.match_token(&TokenType::SeruSama) {
                let line = self.previous().line;
                let right = self.relational()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::TidakSama,
                    right: Box::new(right),
                    line,
                };
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn relational(&mut self) -> Result<Expr, EvernightError> {
        let mut expr = self.addition()?;

        loop {
            if self.match_token(&TokenType::KurangDariSimbol)
                || self.match_token(&TokenType::KurangDari)
            {
                let line = self.previous().line;
                let right = self.addition()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::KurangDari,
                    right: Box::new(right),
                    line,
                };
            } else if self.match_token(&TokenType::KurangSamaSimbol) {
                let line = self.previous().line;
                let right = self.addition()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::KurangSama,
                    right: Box::new(right),
                    line,
                };
            } else if self.match_token(&TokenType::LebihDariSimbol)
                || self.match_token(&TokenType::LebihDari)
            {
                let line = self.previous().line;
                let right = self.addition()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::LebihDari,
                    right: Box::new(right),
                    line,
                };
            } else if self.match_token(&TokenType::LebihSamaSimbol) {
                let line = self.previous().line;
                let right = self.addition()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::LebihSama,
                    right: Box::new(right),
                    line,
                };
            } else if self.match_token(&TokenType::Dalam) {
                let line = self.previous().line;
                let right = self.addition()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Dalam,
                    right: Box::new(right),
                    line,
                };
            } else if self.check(&TokenType::Bukan)
                && self
                    .tokens
                    .get(self.current + 1)
                    .is_some_and(|t| t.token_type == TokenType::Dalam)
            {
                let line = self.peek().line;
                self.advance(); // bukan
                self.advance(); // dalam
                let right = self.addition()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::BukanDalam,
                    right: Box::new(right),
                    line,
                };
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn addition(&mut self) -> Result<Expr, EvernightError> {
        let mut expr = self.multiplication()?;

        loop {
            if self.match_token(&TokenType::Tambah) {
                let line = self.previous().line;
                let right = self.multiplication()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Tambah,
                    right: Box::new(right),
                    line,
                };
            } else if self.match_token(&TokenType::Kurang) {
                let line = self.previous().line;
                let right = self.multiplication()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Kurang,
                    right: Box::new(right),
                    line,
                };
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn multiplication(&mut self) -> Result<Expr, EvernightError> {
        let mut expr = self.power()?;

        loop {
            if self.match_token(&TokenType::Bintang) {
                let line = self.previous().line;
                let right = self.power()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Kali,
                    right: Box::new(right),
                    line,
                };
            } else if self.match_token(&TokenType::GarisMiring) {
                let line = self.previous().line;
                let right = self.power()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Bagi,
                    right: Box::new(right),
                    line,
                };
            } else if self.match_token(&TokenType::Persen) {
                let line = self.previous().line;
                let right = self.power()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Modulo,
                    right: Box::new(right),
                    line,
                };
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn power(&mut self) -> Result<Expr, EvernightError> {
        self.enter_depth()?;
        let res = self.power_inner();
        self.leave_depth();
        res
    }

    fn power_inner(&mut self) -> Result<Expr, EvernightError> {
        let expr = self.unary()?;

        if self.match_token(&TokenType::BintangBintang) {
            let line = self.previous().line;
            let right = self.power()?; // Right-associative
            return Ok(Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::Pangkat,
                right: Box::new(right),
                line,
            });
        }

        Ok(expr)
    }

    fn unary(&mut self) -> Result<Expr, EvernightError> {
        self.enter_depth()?;
        let res = self.unary_inner();
        self.leave_depth();
        res
    }

    fn unary_inner(&mut self) -> Result<Expr, EvernightError> {
        if self.match_token(&TokenType::Kurang) {
            let line = self.previous().line;
            let right = self.unary()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Minus,
                expr: Box::new(right),
                line,
            });
        } else if self.match_token(&TokenType::Bukan) || self.match_token(&TokenType::Seru) {
            let line = self.previous().line;
            let right = self.unary()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Bukan,
                expr: Box::new(right),
                line,
            });
        }

        self.postfix()
    }

    fn parse_call_args(&mut self) -> Result<Vec<CallArg>, EvernightError> {
        let mut args = Vec::new();
        if !self.check(&TokenType::KurungTutup) {
            loop {
                if self.check(&TokenType::KurungTutup) {
                    break;
                }
                if self.match_token(&TokenType::TitikTiga) {
                    args.push(CallArg::Spread(self.expression()?));
                } else {
                    args.push(CallArg::Positional(self.expression()?));
                }
                if !self.match_token(&TokenType::Koma) {
                    break;
                }
            }
        }
        Ok(args)
    }

    fn parse_property_name(&mut self, msg: &str) -> Result<String, EvernightError> {
        let tok = self.advance();
        match tok.token_type {
            TokenType::Identifier(name) => Ok(name),
            TokenType::Hapus
            | TokenType::Dalam
            | TokenType::Dari
            | TokenType::Sampai
            | TokenType::Untuk
            | TokenType::Baca
            | TokenType::Cetak
            | TokenType::Benar
            | TokenType::Salah
            | TokenType::Kosong
            | TokenType::Lanjut
            | TokenType::Berhenti
            | TokenType::Bawaan
            | TokenType::Kasus
            | TokenType::Dan
            | TokenType::Atau
            | TokenType::Bukan
            | TokenType::SamaDengan
            | TokenType::LebihDari
            | TokenType::KurangDari
            | TokenType::Impor
            | TokenType::Sebagai
            | TokenType::Coba
            | TokenType::Tangkap
            | TokenType::Akhirnya
            | TokenType::Lempar
            | TokenType::Pastikan
            | TokenType::Jika
            | TokenType::Lainnya
            | TokenType::LainnyaJika
            | TokenType::Selama
            | TokenType::Cocok
            | TokenType::Fungsi
            | TokenType::Kembali
            | TokenType::Variabel
            | TokenType::Tetap => Ok(tok.lexeme),
            _ => Err(EvernightError::bahaya("SYNTAX", tok.line, tok.column, msg)),
        }
    }

    fn parse_index_or_slice_parts(&mut self) -> Result<BracketParts, EvernightError> {
        if self.match_token(&TokenType::TitikDua) {
            let mut end = None;
            let mut step = None;
            if !self.check(&TokenType::SikuTutup) && !self.check(&TokenType::TitikDua) {
                end = Some(self.expression()?);
            }
            if self.match_token(&TokenType::TitikDua) && !self.check(&TokenType::SikuTutup) {
                step = Some(self.expression()?);
            }
            self.consume(
                &TokenType::SikuTutup,
                "Diharapkan ']' penutup pengindeksan!",
            )?;
            Ok((true, None, end, step))
        } else {
            let first = self.expression()?;
            if self.match_token(&TokenType::TitikDua) {
                let mut end = None;
                let mut step = None;
                if !self.check(&TokenType::SikuTutup) && !self.check(&TokenType::TitikDua) {
                    end = Some(self.expression()?);
                }
                if self.match_token(&TokenType::TitikDua) && !self.check(&TokenType::SikuTutup) {
                    step = Some(self.expression()?);
                }
                self.consume(
                    &TokenType::SikuTutup,
                    "Diharapkan ']' penutup pengindeksan!",
                )?;
                Ok((true, Some(first), end, step))
            } else {
                self.consume(
                    &TokenType::SikuTutup,
                    "Diharapkan ']' penutup pengindeksan!",
                )?;
                Ok((false, Some(first), None, None))
            }
        }
    }

    fn append_optional_step(expr: Expr, step: OptionalStep) -> Expr {
        match expr {
            Expr::OptionalChain {
                base,
                mut steps,
                line,
            } => {
                steps.push(step);
                Expr::OptionalChain { base, steps, line }
            }
            other => {
                let line = step.line;
                Expr::OptionalChain {
                    base: Box::new(other),
                    steps: vec![step],
                    line,
                }
            }
        }
    }

    fn postfix(&mut self) -> Result<Expr, EvernightError> {
        let mut expr = self.primary()?;

        loop {
            if self.match_token(&TokenType::TanyaTitik) {
                let line = self.previous().line;
                let kind = if self.match_token(&TokenType::SikuBuka) {
                    let (is_slice, start, end, step) = self.parse_index_or_slice_parts()?;
                    if is_slice {
                        OptionalKind::Slice {
                            start: start.map(Box::new),
                            end: end.map(Box::new),
                            step: step.map(Box::new),
                        }
                    } else {
                        OptionalKind::Index(start.unwrap())
                    }
                } else if self.match_token(&TokenType::KurungBuka) {
                    let args = self.parse_call_args()?;
                    self.consume(&TokenType::KurungTutup, "Diharapkan ')' setelah argumen!")?;
                    OptionalKind::Call(args)
                } else {
                    let name =
                        self.parse_property_name("Diharapkan nama properti setelah '?.'!")?;
                    OptionalKind::Property(name)
                };
                expr = Self::append_optional_step(
                    expr,
                    OptionalStep {
                        is_optional: true,
                        kind,
                        line,
                    },
                );
            } else if self.match_token(&TokenType::KurungBuka) {
                let line = self.previous().line;
                let args = self.parse_call_args()?;
                self.consume(&TokenType::KurungTutup, "Diharapkan ')' setelah argumen!")?;
                if matches!(expr, Expr::OptionalChain { .. }) {
                    expr = Self::append_optional_step(
                        expr,
                        OptionalStep {
                            is_optional: false,
                            kind: OptionalKind::Call(args),
                            line,
                        },
                    );
                } else {
                    expr = Expr::Call {
                        callee: Box::new(expr),
                        args,
                        line,
                    };
                }
            } else if self.match_token(&TokenType::SikuBuka) {
                let line = self.previous().line;
                let (is_slice, start, end, step) = self.parse_index_or_slice_parts()?;
                if matches!(expr, Expr::OptionalChain { .. }) {
                    let kind = if is_slice {
                        OptionalKind::Slice {
                            start: start.map(Box::new),
                            end: end.map(Box::new),
                            step: step.map(Box::new),
                        }
                    } else {
                        OptionalKind::Index(start.unwrap())
                    };
                    expr = Self::append_optional_step(
                        expr,
                        OptionalStep {
                            is_optional: false,
                            kind,
                            line,
                        },
                    );
                } else if is_slice {
                    expr = Expr::Slice {
                        target: Box::new(expr),
                        start: start.map(Box::new),
                        end: end.map(Box::new),
                        step: step.map(Box::new),
                        line,
                    };
                } else {
                    expr = Expr::Index {
                        target: Box::new(expr),
                        index: Box::new(start.unwrap()),
                        line,
                    };
                }
            } else if self.match_token(&TokenType::Titik) {
                let line = self.previous().line;
                let name = self.parse_property_name("Diharapkan nama properti setelah '.'!")?;
                if matches!(expr, Expr::OptionalChain { .. }) {
                    expr = Self::append_optional_step(
                        expr,
                        OptionalStep {
                            is_optional: false,
                            kind: OptionalKind::Property(name),
                            line,
                        },
                    );
                } else {
                    expr = Expr::Property {
                        target: Box::new(expr),
                        name,
                        line,
                    };
                }
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn parse_if_expr(&mut self, line: usize) -> Result<Expr, EvernightError> {
        let condition = Box::new(self.expression()?);

        if self.check(&TokenType::KurawalBuka) {
            let then_branch = IfBranch::Block(self.block()?);
            let mut elif_branches = Vec::new();
            while self.match_token(&TokenType::LainnyaJika) {
                let elif_cond = self.expression()?;
                let elif_body = IfBranch::Block(self.block()?);
                elif_branches.push((elif_cond, elif_body));
            }
            self.consume(
                &TokenType::Lainnya,
                "Ekspresi 'jika' wajib memiliki cabang 'lainnya'!",
            )?;
            let else_branch = IfBranch::Block(self.block()?);
            Ok(Expr::IfExpr {
                condition,
                then_branch,
                elif_branches,
                else_branch,
                line,
            })
        } else if matches!(
            &self.peek().token_type,
            TokenType::Identifier(s) if s == "maka"
        ) {
            self.parse_if_expr_maka(condition, line)
        } else {
            Err(EvernightError::bahaya(
                "SYNTAX",
                self.peek().line,
                self.peek().column,
                "Diharapkan '{' atau 'maka' pada ekspresi 'jika'!",
            ))
        }
    }

    fn parse_if_expr_maka(
        &mut self,
        condition: Box<Expr>,
        line: usize,
    ) -> Result<Expr, EvernightError> {
        self.advance(); // 'maka'
        let then_branch = IfBranch::Expr(Box::new(self.expression()?));
        let mut elif_branches = Vec::new();
        while self.match_token(&TokenType::LainnyaJika) {
            let elif_cond = self.expression()?;
            if !matches!(
                &self.peek().token_type,
                TokenType::Identifier(s) if s == "maka"
            ) {
                return Err(EvernightError::bahaya(
                    "SYNTAX",
                    self.peek().line,
                    self.peek().column,
                    "Diharapkan kata kunci 'maka' setelah kondisi 'lainnya_jika'!",
                ));
            }
            self.advance();
            let elif_expr = IfBranch::Expr(Box::new(self.expression()?));
            elif_branches.push((elif_cond, elif_expr));
        }
        self.consume(
            &TokenType::Lainnya,
            "Ekspresi 'jika' wajib memiliki cabang 'lainnya'!",
        )?;
        let else_branch = IfBranch::Expr(Box::new(self.expression()?));
        Ok(Expr::IfExpr {
            condition,
            then_branch,
            elif_branches,
            else_branch,
            line,
        })
    }

    fn primary(&mut self) -> Result<Expr, EvernightError> {
        let token = self.advance();
        let line = token.line;

        match token.token_type {
            TokenType::Angka(n) => Ok(Expr::Literal {
                value: LiteralValue::Angka(n),
                line,
            }),
            TokenType::Teks(s) | TokenType::TeksFormatUtuh(s) => Ok(Expr::Literal {
                value: LiteralValue::Teks(s),
                line,
            }),
            TokenType::TeksFormatMulai(awal) => {
                let mut parts = Vec::new();
                if !awal.is_empty() {
                    parts.push(InterpPart::Teks(awal));
                }
                loop {
                    let expr = self.expression()?;
                    parts.push(InterpPart::Ekspresi(expr));
                    let next = self.advance();
                    match next.token_type {
                        TokenType::TeksFormatTengah(teks) => {
                            if !teks.is_empty() {
                                parts.push(InterpPart::Teks(teks));
                            }
                        }
                        TokenType::TeksFormatAkhir(teks) => {
                            if !teks.is_empty() {
                                parts.push(InterpPart::Teks(teks));
                            }
                            break;
                        }
                        _ => {
                            return Err(EvernightError::bahaya(
                                "SYNTAX",
                                next.line,
                                next.column,
                                "Diharapkan penutup '}' pada interpolasi f-string!",
                            ));
                        }
                    }
                }
                Ok(Expr::StringInterp { parts, line })
            }
            TokenType::Benar => Ok(Expr::Literal {
                value: LiteralValue::Bolean(true),
                line,
            }),
            TokenType::Salah => Ok(Expr::Literal {
                value: LiteralValue::Bolean(false),
                line,
            }),
            TokenType::Kosong => Ok(Expr::Literal {
                value: LiteralValue::Kosong,
                line,
            }),
            TokenType::Identifier(name) => Ok(Expr::Identifier { name, line }),
            TokenType::Cetak => Ok(Expr::Identifier {
                name: "cetak".to_string(),
                line,
            }),
            TokenType::Baca => Ok(Expr::Identifier {
                name: "baca".to_string(),
                line,
            }),
            TokenType::Hapus => Ok(Expr::Identifier {
                name: "hapus".to_string(),
                line,
            }),
            TokenType::Jika => self.parse_if_expr(line),
            TokenType::KurungBuka => {
                let expr = self.expression()?;
                self.consume(&TokenType::KurungTutup, "Diharapkan ')' penutup ekspresi!")?;
                Ok(expr)
            }
            TokenType::SikuBuka => {
                if self.match_token(&TokenType::SikuTutup) {
                    return Ok(Expr::ArrayLiteral {
                        elements: Vec::new(),
                        line,
                    });
                }

                let mut elements = Vec::new();
                if self.match_token(&TokenType::TitikTiga) {
                    elements.push(ArrayElem::Spread(self.expression()?));
                } else {
                    let first = self.expression()?;
                    if self.match_token(&TokenType::Untuk) {
                        let col = self.previous().column;
                        let binding = self.parse_pattern()?;
                        let iter = self.parse_for_iter(&binding, line, col)?;
                        let filter = if self.match_token(&TokenType::Jika) {
                            Some(Box::new(self.expression()?))
                        } else {
                            None
                        };
                        self.consume(
                            &TokenType::SikuTutup,
                            "Diharapkan ']' penutup list comprehension!",
                        )?;
                        return Ok(Expr::ListComp {
                            element: Box::new(first),
                            binding,
                            iter: Box::new(iter),
                            filter,
                            line,
                        });
                    }
                    elements.push(ArrayElem::Item(first));
                }

                while self.match_token(&TokenType::Koma) {
                    if self.check(&TokenType::SikuTutup) {
                        break;
                    }
                    if self.match_token(&TokenType::TitikTiga) {
                        elements.push(ArrayElem::Spread(self.expression()?));
                    } else {
                        elements.push(ArrayElem::Item(self.expression()?));
                    }
                }

                self.consume(&TokenType::SikuTutup, "Diharapkan ']' penutup daftar!")?;
                Ok(Expr::ArrayLiteral { elements, line })
            }
            TokenType::KurawalBuka => {
                if self.match_token(&TokenType::KurawalTutup) {
                    return Ok(Expr::DictLiteral {
                        entries: Vec::new(),
                        line,
                    });
                }

                let mut entries = Vec::new();
                if self.match_token(&TokenType::TitikTiga) {
                    entries.push(DictEntry::Spread(self.expression()?));
                } else {
                    let first_key = self.expression()?;
                    self.consume(&TokenType::TitikDua, "Diharapkan ':' setelah kunci kamus!")?;
                    let first_val = self.expression()?;

                    if self.match_token(&TokenType::Untuk) {
                        let col = self.previous().column;
                        let binding = self.parse_pattern()?;
                        let iter = self.parse_for_iter(&binding, line, col)?;
                        let filter = if self.match_token(&TokenType::Jika) {
                            Some(Box::new(self.expression()?))
                        } else {
                            None
                        };
                        self.consume(
                            &TokenType::KurawalTutup,
                            "Diharapkan '}' penutup dict comprehension!",
                        )?;
                        return Ok(Expr::DictComp {
                            key: Box::new(first_key),
                            value: Box::new(first_val),
                            binding,
                            iter: Box::new(iter),
                            filter,
                            line,
                        });
                    }
                    entries.push(DictEntry::Pair(first_key, first_val));
                }

                while self.match_token(&TokenType::Koma) {
                    if self.check(&TokenType::KurawalTutup) {
                        break;
                    }
                    if self.match_token(&TokenType::TitikTiga) {
                        entries.push(DictEntry::Spread(self.expression()?));
                    } else {
                        let key = self.expression()?;
                        self.consume(&TokenType::TitikDua, "Diharapkan ':' setelah kunci kamus!")?;
                        let val = self.expression()?;
                        entries.push(DictEntry::Pair(key, val));
                    }
                }

                self.consume(&TokenType::KurawalTutup, "Diharapkan '}' penutup kamus!")?;
                Ok(Expr::DictLiteral { entries, line })
            }
            TokenType::Fungsi => {
                self.consume(
                    &TokenType::KurungBuka,
                    "Diharapkan '(' untuk fungsi anonim!",
                )?;
                let params = self.parameter_list()?;
                self.consume(
                    &TokenType::KurungTutup,
                    "Diharapkan ')' setelah daftar parameter!",
                )?;
                let body = self.block()?;
                Ok(Expr::FuncExpr { params, body, line })
            }
            _ => Err(EvernightError::bahaya(
                "SYNTAX",
                line,
                token.column,
                format!("Token tak terduga: '{}'", token.lexeme),
            )),
        }
    }

    // --- HELPERS ---

    fn match_token(&mut self, token_type: &TokenType) -> bool {
        if self.check(token_type) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn check(&self, token_type: &TokenType) -> bool {
        if self.is_at_end() {
            false
        } else {
            &self.peek().token_type == token_type
        }
    }

    fn advance(&mut self) -> Token {
        if !self.is_at_end() {
            self.current += 1;
        }
        self.previous()
    }

    fn is_at_end(&self) -> bool {
        self.peek().token_type == TokenType::Eof
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.current]
    }

    fn previous(&self) -> Token {
        self.tokens[self.current - 1].clone()
    }

    fn consume(&mut self, token_type: &TokenType, msg: &str) -> Result<Token, EvernightError> {
        if self.check(token_type) {
            Ok(self.advance())
        } else {
            Err(EvernightError::bahaya(
                "SYNTAX",
                self.peek().line,
                self.peek().column,
                msg,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;

    fn parse(source: &str) -> Result<Vec<Statement>, EvernightError> {
        let mut lexer = Lexer::new(source);
        let tokens = lexer.scan_tokens()?;
        let mut parser = Parser::new(tokens);
        parser.parse()
    }

    #[test]
    fn test_var_declaration_dan_ekspresi() {
        let stmts = parse("variabel x = 10 + 5 * 2").unwrap();
        assert_eq!(stmts.len(), 1);

        match &stmts[0] {
            Statement::VarDecl {
                name,
                init,
                is_const,
                line,
            } => {
                assert_eq!(name, "x");
                assert!(!is_const);
                assert_eq!(*line, 1);

                // 10 + (5 * 2) — perkalian harus menang
                let Expr::Binary {
                    op, left, right, ..
                } = init.as_ref().unwrap()
                else {
                    panic!("init bukan binary");
                };
                assert_eq!(*op, BinaryOp::Tambah);
                assert!(
                    matches!(left.as_ref(), Expr::Literal { value: LiteralValue::Angka(a), .. } if *a == 10.0)
                );
                let Expr::Binary { op, .. } = right.as_ref() else {
                    panic!("right bukan binary");
                };
                assert_eq!(*op, BinaryOp::Kali);
            }
            _ => panic!("bukan VarDecl"),
        }
    }

    #[test]
    fn test_deklarasi_fungsi_faktorial() {
        let source = r#"fungsi faktorial(n) {
            jika n <= 1 {
                kembali 1
            } lainnya {
                kembali n * faktorial(n - 1)
            }
        }"#;
        let stmts = parse(source).unwrap();
        assert_eq!(stmts.len(), 1);

        match &stmts[0] {
            Statement::FuncDecl {
                name, params, body, ..
            } => {
                assert_eq!(name, "faktorial");
                assert_eq!(params.len(), 1);
                assert_eq!(params[0].name, "n");
                let Statement::IfStatement {
                    condition,
                    then_branch,
                    else_branch,
                    ..
                } = &body.statements[0]
                else {
                    panic!("body bukan if");
                };
                assert!(matches!(
                    condition,
                    Expr::Binary {
                        op: BinaryOp::KurangSama,
                        ..
                    }
                ));
                assert!(matches!(
                    &then_branch.statements[0],
                    Statement::ReturnStatement { value: Some(Expr::Literal { value: LiteralValue::Angka(a), .. }), .. } if *a == 1.0
                ));
                assert!(else_branch.is_some());
            }
            _ => panic!("bukan FuncDecl"),
        }
    }

    #[test]
    fn test_pemanggilan_fungsi_dan_properti() {
        let stmts = parse("cetak(pesan.panjang)").unwrap();
        let Statement::ExprStatement { expr, .. } = &stmts[0] else {
            panic!("bukan expr statement");
        };
        match expr {
            Expr::Call { callee, args, .. } => {
                assert!(
                    matches!(callee.as_ref(), Expr::Identifier { name, .. } if name == "cetak")
                );
                assert_eq!(args.len(), 1);
                assert!(matches!(
                    &args[0],
                    CallArg::Positional(Expr::Property { name, .. }) if name == "panjang"
                ));
            }
            _ => panic!("bukan Call"),
        }
    }

    #[test]
    fn test_cocok_dengan_wildcard() {
        let source = r#"cocok nilai {
            kasus 1 { cetak("satu") }
            kasus _ { cetak("lainnya") }
        }"#;
        let stmts = parse(source).unwrap();
        let Statement::MatchStatement {
            cases,
            wildcard,
            default,
            ..
        } = &stmts[0]
        else {
            panic!("bukan Match");
        };
        assert_eq!(cases.len(), 1);
        assert!(wildcard.is_some());
        assert!(default.is_none());
    }

    #[test]
    fn test_syntax_error_baris_dan_kode() {
        let err = parse("fungsi f( {").unwrap_err();
        assert!(err.to_string().contains("BAHAYA"));
    }

    #[test]
    fn test_slicing_variasi() {
        let cek_slice = |src: &str, has_start: bool, has_end: bool, has_step: bool| {
            let stmts = parse(src).unwrap_or_else(|e| panic!("Gagal parse {}: {}", src, e));
            let Statement::ExprStatement { expr, .. } = &stmts[0] else {
                panic!("bukan expr: {}", src);
            };
            match expr {
                Expr::Slice {
                    start, end, step, ..
                } => {
                    assert_eq!(start.is_some(), has_start, "start mismatch for {}", src);
                    assert_eq!(end.is_some(), has_end, "end mismatch for {}", src);
                    assert_eq!(step.is_some(), has_step, "step mismatch for {}", src);
                }
                other => panic!("bukan Slice untuk {}: {:?}", src, other),
            }
        };

        cek_slice("a[1:4]", true, true, false);
        cek_slice("a[:4]", false, true, false);
        cek_slice("a[1:]", true, false, false);
        cek_slice("a[:]", false, false, false);
        cek_slice("a[::2]", false, false, true);
        cek_slice("a[::-1]", false, false, true);
        cek_slice("a[1:5:2]", true, true, true);
        cek_slice("a[::]", false, false, false);
    }

    #[test]
    fn test_selective_import_dua_gaya() {
        let s1 = parse("dari \"helper\" impor tambah, kali sebagai k").unwrap();
        let Statement::ImportStatement {
            module,
            alias,
            items,
            ..
        } = &s1[0]
        else {
            panic!("bukan ImportStatement");
        };
        assert_eq!(module, "helper");
        assert!(alias.is_none());
        let items = items.as_ref().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "tambah");
        assert_eq!(items[0].alias, None);
        assert_eq!(items[1].name, "kali");
        assert_eq!(items[1].alias.as_deref(), Some("k"));

        let s2 = parse("impor tambah, kali sebagai k dari matra.model").unwrap();
        let Statement::ImportStatement {
            module: m2,
            items: i2,
            ..
        } = &s2[0]
        else {
            panic!("bukan ImportStatement");
        };
        assert_eq!(m2, "matra.model");
        let i2 = i2.as_ref().unwrap();
        assert_eq!(i2.len(), 2);
        assert_eq!(i2[1].alias.as_deref(), Some("k"));

        let s3 = parse("impor matematika sebagai mtk").unwrap();
        assert!(matches!(
            &s3[0],
            Statement::ImportStatement { module, alias: Some(a), items: None, .. }
                if module == "matematika" && a == "mtk"
        ));
    }

    #[test]
    fn test_parameter_default_urutan_dan_duplikat() {
        let ok = parse("fungsi f(a, b = 10, c = a + 1) { kembali a + b + c }").unwrap();
        let Statement::FuncDecl { params, .. } = &ok[0] else {
            panic!("bukan FuncDecl");
        };
        assert_eq!(params.len(), 3);
        assert!(params[0].default.is_none());
        assert!(params[1].default.is_some());
        assert!(params[2].default.is_some());

        let err_order = parse("fungsi g(a = 1, b) { kembali b }").unwrap_err();
        assert!(err_order.to_string().contains("BAHAYA [SYNTAX]"));

        let err_dup = parse("fungsi h(a, a) { kembali a }").unwrap_err();
        assert!(err_dup.to_string().contains("BAHAYA [SYNTAX]"));
    }

    #[test]
    fn test_sintaks_paket_b_parser() {
        // B1 f-string
        assert!(parse(r#"variabel s = f"Halo {nama}, nilai={1 + 2}""#).is_ok());

        // B2 destructuring & loop destructuring
        assert!(parse("variabel [a, b = 2, ...sisa] = [1]").is_ok());
        assert!(parse("tetap {nama, umur: u = 18, ...lain} = obj").is_ok());
        assert!(parse("untuk [k, v] dalam pasangan(m) { cetak(k, v) }").is_ok());

        // B3 if-expr, ??, ?.
        assert!(parse(r#"variabel s = jika x > 0 { "ok" } lainnya { "no" }"#).is_ok());
        assert!(parse(r#"variabel s = jika x > 0 maka "ok" lainnya "no""#).is_ok());
        assert!(parse("variabel k = a?.b?.[0]?.(1, ...c).hasil ?? 99").is_ok());

        // B4 variadic & spread
        assert!(parse("fungsi f(a, b = 1, ...sisa) { kembali sisa }").is_ok());
        assert!(parse("fungsi buruk(...a, b) {}").is_err());
        assert!(parse("fungsi buruk2(...a = []) {}").is_err());
        assert!(parse("variabel d = [0, ...a, 1,]").is_ok());
        assert!(parse("variabel m = {...a, \"k\": 1,}").is_ok());

        // B5 comprehension
        assert!(parse("variabel lc = [x * 2 untuk x dalam data jika x > 0]").is_ok());
        assert!(parse("variabel dc = {k: v + 1 untuk [k, v] dalam pasangan(m)}").is_ok());

        // B6 bukan dalam & keyword method name
        assert!(parse("variabel b = 3 bukan dalam [1, 2]").is_ok());
        assert!(parse("a.hapus(10)").is_ok());
    }
}
