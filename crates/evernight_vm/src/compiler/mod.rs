use crate::bytecode::{Chunk, OpCode};
use crate::value::{FunctionProto, UpvalueDesc, Value};
use evernight_core::ast::*;
use evernight_core::errors::EvernightError;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

mod codegen;
pub(crate) mod expressions;
mod statements;

pub struct Compiler {
    pub chunk: Chunk,
    states: Vec<FuncState>,
    pub warnings: Vec<EvernightError>,
}

pub(crate) struct FuncState {
    pub(crate) chunk: Chunk,
    pub(crate) locals: Vec<Local>,
    pub(crate) upvalues: Vec<CompilerUpvalue>,
    pub(crate) loop_stack: Vec<LoopInfo>,
    pub(crate) declared_fns: HashSet<String>,
    pub(crate) builtin_aliases: HashMap<String, String>,
    pub(crate) scope_depth: usize,
}

impl FuncState {
    fn new() -> Self {
        Self {
            chunk: Chunk::new(),
            locals: Vec::new(),
            upvalues: Vec::new(),
            loop_stack: Vec::new(),
            declared_fns: HashSet::new(),
            builtin_aliases: HashMap::new(),
            scope_depth: 0,
        }
    }
}

pub(crate) struct Local {
    pub(crate) name: String,
    pub(crate) used: bool,
    pub(crate) line: usize,
    pub(crate) is_const: bool,
    pub(crate) is_captured: bool,
    pub(crate) scope_depth: usize,
}

pub(crate) struct CompilerUpvalue {
    pub(crate) is_local: bool,
    pub(crate) index: u16,
}

pub(crate) enum VarLocation {
    Local { slot: u16, is_const: bool },
    Upvalue { slot: u16, is_const: bool },
    Global,
}

pub(crate) struct LoopInfo {
    pub(crate) continue_ip: Option<usize>,
    pub(crate) continue_jumps: Vec<usize>,
    pub(crate) depth: usize,
    pub(crate) break_jumps: Vec<usize>,
}

impl Compiler {
    pub fn new() -> Self {
        Self {
            chunk: Chunk::new(),
            states: vec![FuncState::new()],
            warnings: Vec::new(),
        }
    }

    pub(crate) fn state(&self) -> &FuncState {
        self.states.last().unwrap()
    }

    pub(crate) fn state_mut(&mut self) -> &mut FuncState {
        self.states.last_mut().unwrap()
    }

    pub(crate) fn current_chunk(&self) -> &Chunk {
        &self.state().chunk
    }

    pub(crate) fn current_chunk_mut(&mut self) -> &mut Chunk {
        &mut self.state_mut().chunk
    }

    pub fn compile(&mut self, statements: &[Statement]) -> Result<(), String> {
        self.compile_checked(statements).map_err(|e| e.to_string())
    }

    pub fn compile_checked(&mut self, statements: &[Statement]) -> Result<(), EvernightError> {
        self.compile_statement_list(statements, 1)?;
        self.warn_unused_locals();
        self.emit_u8(OpCode::Henti as u8, 1);
        self.chunk = std::mem::take(&mut self.states[0].chunk);
        Ok(())
    }

    pub(crate) fn define_local(&mut self, name: String, line: usize, is_const: bool) -> usize {
        let depth = self.state().scope_depth;
        let st = self.state_mut();
        st.locals.push(Local {
            name,
            used: false,
            line,
            is_const,
            is_captured: false,
            scope_depth: depth,
        });
        st.locals.len() - 1
    }

    fn resolve_local_in(&self, state_idx: usize, name: &str) -> Option<(u16, bool)> {
        let locals = &self.states[state_idx].locals;
        locals
            .iter()
            .rposition(|l| l.name == name)
            .map(|i| (i as u16, locals[i].is_const))
    }

    fn add_upvalue(&mut self, state_idx: usize, is_local: bool, index: u16) -> u16 {
        let uvs = &mut self.states[state_idx].upvalues;
        if let Some(pos) = uvs
            .iter()
            .position(|u| u.is_local == is_local && u.index == index)
        {
            return pos as u16;
        }
        uvs.push(CompilerUpvalue { is_local, index });
        (uvs.len() - 1) as u16
    }

    fn resolve_upvalue_in(&mut self, state_idx: usize, name: &str) -> Option<(u16, bool)> {
        if state_idx == 0 {
            return None;
        }
        let parent_idx = state_idx - 1;
        if let Some((slot, is_const)) = self.resolve_local_in(parent_idx, name) {
            self.states[parent_idx].locals[slot as usize].is_captured = true;
            self.states[parent_idx].locals[slot as usize].used = true;
            let uv = self.add_upvalue(state_idx, true, slot);
            return Some((uv, is_const));
        }
        if let Some((parent_uv, is_const)) = self.resolve_upvalue_in(parent_idx, name) {
            let uv = self.add_upvalue(state_idx, false, parent_uv);
            return Some((uv, is_const));
        }
        None
    }

    pub(crate) fn resolve_var(&mut self, name: &str) -> VarLocation {
        let cur = self.states.len() - 1;
        if let Some((slot, is_const)) = self.resolve_local_in(cur, name) {
            return VarLocation::Local { slot, is_const };
        }
        if let Some((slot, is_const)) = self.resolve_upvalue_in(cur, name) {
            return VarLocation::Upvalue { slot, is_const };
        }
        VarLocation::Global
    }

    pub(crate) fn note_read(&mut self, name: &str) {
        for local in self.state_mut().locals.iter_mut().rev() {
            if local.name == name {
                local.used = true;
                break;
            }
        }
    }

    pub(crate) fn mark_used(&mut self, name: &str) {
        for local in self.state_mut().locals.iter_mut() {
            if local.name == name {
                local.used = true;
            }
        }
    }

    pub(crate) fn pop_locals_until(&mut self, depth: usize, line: usize) {
        while self.state().locals.len() > depth {
            let local = self.state_mut().locals.pop().unwrap();
            if !local.used {
                self.warnings.push(EvernightError::peringatan(
                    "WKVAR",
                    local.line,
                    0,
                    format!(
                        "Variabel '{}' dideklarasikan tetapi tidak pernah digunakan!",
                        local.name
                    ),
                ));
            }
            if local.is_captured {
                self.emit_u8(OpCode::TutupUpvalue as u8, line);
            } else {
                self.emit_u8(OpCode::Pop as u8, line);
            }
        }
    }

    pub(crate) fn emit_pops_down_to(&mut self, depth: usize, line: usize) {
        let len = self.state().locals.len();
        if len <= depth {
            return;
        }
        let captured_flags: Vec<bool> = self.state().locals[depth..]
            .iter()
            .rev()
            .map(|l| l.is_captured)
            .collect();
        for is_captured in captured_flags {
            if is_captured {
                self.emit_u8(OpCode::TutupUpvalue as u8, line);
            } else {
                self.emit_u8(OpCode::Pop as u8, line);
            }
        }
    }

    pub(crate) fn warn_unused_locals(&mut self) {
        let mut msgs = Vec::new();
        for local in &self.state().locals {
            if !local.used {
                msgs.push((local.line, local.name.clone()));
            }
        }
        for (line, name) in msgs {
            self.warnings.push(EvernightError::peringatan(
                "WKVAR",
                line,
                0,
                format!(
                    "Variabel '{}' dideklarasikan tetapi tidak pernah digunakan!",
                    name
                ),
            ));
        }
    }

    pub(crate) fn emit_warning(&mut self, code: &str, line: usize, message: String) {
        self.warnings
            .push(EvernightError::peringatan(code, line, 0, message));
    }

    pub(crate) fn compile_statement_list(
        &mut self,
        stmts: &[Statement],
        default_line: usize,
    ) -> Result<(), EvernightError> {
        let mut unreachable = false;
        for stmt in stmts {
            if unreachable {
                let line = statement_line(stmt).unwrap_or(default_line);
                self.emit_warning(
                    "WKREACH",
                    line,
                    "Kode setelah pernyataan 'kembali' tidak akan pernah dieksekusi!".to_string(),
                );
            }
            self.compile_statement(stmt)?;
            if Self::is_exit_stmt(stmt) {
                unreachable = true;
            }
        }
        Ok(())
    }

    fn is_exit_stmt(stmt: &Statement) -> bool {
        matches!(
            stmt,
            Statement::ReturnStatement { .. }
                | Statement::BreakStatement { .. }
                | Statement::ContinueStatement { .. }
                | Statement::ThrowStatement { .. }
        )
    }

    pub(crate) fn compile_function(
        &mut self,
        name: &str,
        params: &[Param],
        body: &Block,
        line: usize,
    ) -> Result<Rc<FunctionProto>, EvernightError> {
        let mut fs = FuncState::new();
        fs.declared_fns = self.state().declared_fns.clone();
        fs.builtin_aliases = self.state().builtin_aliases.clone();
        self.states.push(fs);

        let is_variadic = params.last().is_some_and(|p| p.is_variadic);
        let fixed_params = if is_variadic {
            &params[..params.len() - 1]
        } else {
            params
        };
        let min_arity = fixed_params
            .iter()
            .take_while(|p| p.default.is_none())
            .count();

        let result = (|| -> Result<Vec<usize>, EvernightError> {
            for param in &fixed_params[..min_arity] {
                self.define_local(param.name.clone(), line, false);
            }

            let extra = fixed_params.len() - min_arity + if is_variadic { 2 } else { 1 };
            let mut default_offsets = Vec::with_capacity(extra);
            for param in &fixed_params[min_arity..] {
                default_offsets.push(self.current_chunk().code_len());
                let default_expr = param.default.as_ref().unwrap();
                self.compile_expression(default_expr)?;
                self.define_local(param.name.clone(), line, false);
            }

            if is_variadic {
                default_offsets.push(self.current_chunk().code_len());
                self.emit_u8(OpCode::BuatDaftar as u8, line);
                self.emit_u16(0, line);
                default_offsets.push(self.current_chunk().code_len());
                let var_param = params.last().unwrap();
                self.define_local(var_param.name.clone(), line, false);
            } else {
                default_offsets.push(self.current_chunk().code_len());
            }

            if body.statements.is_empty() && name != "<komp>" && name != "<jika_blok>" {
                self.emit_warning(
                    "WKFUNG",
                    line,
                    format!("Fungsi '{}' tidak memiliki isi!", name),
                );
            }

            self.compile_statement_list(&body.statements, line)?;
            self.warn_unused_locals();

            self.emit_constant(Value::Kosong, line);
            self.emit_u8(OpCode::Kembali as u8, line);
            self.emit_u8(OpCode::Henti as u8, line);

            Ok(default_offsets)
        })();

        let finished = self.states.pop().unwrap();
        let default_offsets = result?;

        let upvalue_descs = finished
            .upvalues
            .into_iter()
            .map(|u| UpvalueDesc {
                is_local: u.is_local,
                index: u.index,
            })
            .collect();

        Ok(Rc::new(FunctionProto {
            name: name.to_string(),
            arity: params.len(),
            min_arity,
            is_variadic,
            default_offsets,
            chunk: Rc::new(finished.chunk),
            upvalue_descs,
        }))
    }
}

fn statement_line(stmt: &Statement) -> Option<usize> {
    match stmt {
        Statement::VarDecl { line, .. }
        | Statement::DestructureDecl { line, .. }
        | Statement::FuncDecl { line, .. }
        | Statement::IfStatement { line, .. }
        | Statement::MatchStatement { line, .. }
        | Statement::WhileStatement { line, .. }
        | Statement::ForStatement { line, .. }
        | Statement::ReturnStatement { line, .. }
        | Statement::BreakStatement { line, .. }
        | Statement::ContinueStatement { line, .. }
        | Statement::HapusStatement { line, .. }
        | Statement::TryCatchStatement { line, .. }
        | Statement::ThrowStatement { line, .. }
        | Statement::AssertStatement { line, .. }
        | Statement::ImportStatement { line, .. }
        | Statement::ExprStatement { line, .. } => Some(*line),
        Statement::Block(block) => Some(block.line),
    }
}

impl Default for Compiler {
    fn default() -> Self {
        Self::new()
    }
}
