#[derive(Debug, Clone, PartialEq)]
pub enum LiteralValue {
    Angka(f64),
    Teks(String),
    Bolean(bool),
    Kosong,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub default: Option<Expr>,
    pub is_variadic: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BinaryOp {
    Tambah,     // +
    Kurang,     // -
    Kali,       // *
    Bagi,       // /
    Modulo,     // %
    Pangkat,    // **
    SamaDengan, // ==, sama_dengan
    TidakSama,  // !=
    KurangDari, // <, kurang_dari
    KurangSama, // <=
    LebihDari,  // >, lebih_dari
    LebihSama,  // >=
    Dan,        // dan, &&
    Atau,       // atau, ||
    Dalam,      // dalam (in)
    BukanDalam, // bukan dalam (not in)
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOp {
    Minus, // -
    Bukan, // bukan, !
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssignOp {
    Assign,       // =
    TambahAssign, // +=
    KurangAssign, // -=
    KaliAssign,   // *=
    BagiAssign,   // /=
}

#[derive(Debug, Clone, PartialEq)]
pub enum ForIter {
    Range { start: Expr, end: Expr },
    Collection(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InterpPart {
    Teks(String),
    Ekspresi(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArrayElem {
    Item(Expr),
    Spread(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum DictEntry {
    Pair(Expr, Expr),
    Spread(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum CallArg {
    Positional(Expr),
    Spread(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum OptionalKind {
    Property(String),
    Index(Expr),
    Slice {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        step: Option<Box<Expr>>,
    },
    Call(Vec<CallArg>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OptionalStep {
    pub is_optional: bool,
    pub kind: OptionalKind,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IfBranch {
    Expr(Box<Expr>),
    Block(Block),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListPatternItem {
    pub pattern: Pattern,
    pub default: Option<Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DictPatternEntry {
    pub key: String,
    pub binding: Pattern,
    pub default: Option<Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Ident(String),
    Wildcard,
    Daftar {
        items: Vec<ListPatternItem>,
        rest: Option<String>,
        line: usize,
    },
    Kamus {
        entries: Vec<DictPatternEntry>,
        rest: Option<String>,
        line: usize,
    },
}

impl Pattern {
    /// Nama representatif untuk diagnostic/debug.
    pub fn display_name(&self) -> &str {
        match self {
            Pattern::Ident(n) => n.as_str(),
            Pattern::Wildcard => "_",
            Pattern::Daftar { .. } => "[...]",
            Pattern::Kamus { .. } => "{...}",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Literal {
        value: LiteralValue,
        line: usize,
    },
    StringInterp {
        parts: Vec<InterpPart>,
        line: usize,
    },
    Identifier {
        name: String,
        line: usize,
    },
    Binary {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
        line: usize,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
        line: usize,
    },
    Assign {
        target: Box<Expr>,
        op: AssignOp,
        value: Box<Expr>,
        line: usize,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<CallArg>,
        line: usize,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
        line: usize,
    },
    Slice {
        target: Box<Expr>,
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        step: Option<Box<Expr>>,
        line: usize,
    },
    Property {
        target: Box<Expr>,
        name: String,
        line: usize,
    },
    ArrayLiteral {
        elements: Vec<ArrayElem>,
        line: usize,
    },
    DictLiteral {
        entries: Vec<DictEntry>,
        line: usize,
    },
    FuncExpr {
        params: Vec<Param>,
        body: Block,
        line: usize,
    },
    IfExpr {
        condition: Box<Expr>,
        then_branch: IfBranch,
        elif_branches: Vec<(Expr, IfBranch)>,
        else_branch: IfBranch,
        line: usize,
    },
    NullCoalesce {
        left: Box<Expr>,
        right: Box<Expr>,
        line: usize,
    },
    OptionalChain {
        base: Box<Expr>,
        steps: Vec<OptionalStep>,
        line: usize,
    },
    ListComp {
        element: Box<Expr>,
        binding: Pattern,
        iter: Box<ForIter>,
        filter: Option<Box<Expr>>,
        line: usize,
    },
    DictComp {
        key: Box<Expr>,
        value: Box<Expr>,
        binding: Pattern,
        iter: Box<ForIter>,
        filter: Option<Box<Expr>>,
        line: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportItem {
    pub name: String,
    pub alias: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    VarDecl {
        name: String,
        init: Option<Expr>,
        is_const: bool,
        line: usize,
    },
    DestructureDecl {
        pattern: Pattern,
        init: Expr,
        is_const: bool,
        line: usize,
    },
    FuncDecl {
        name: String,
        params: Vec<Param>,
        body: Block,
        line: usize,
    },
    IfStatement {
        condition: Expr,
        then_branch: Block,
        elif_branches: Vec<(Expr, Block)>,
        else_branch: Option<Block>,
        line: usize,
    },
    MatchStatement {
        expr: Expr,
        cases: Vec<(Expr, Block)>,
        wildcard: Option<Block>,
        default: Option<Block>,
        line: usize,
    },
    WhileStatement {
        condition: Expr,
        body: Block,
        line: usize,
    },
    ForStatement {
        binding: Pattern,
        iter: ForIter,
        body: Block,
        line: usize,
    },
    ReturnStatement {
        value: Option<Expr>,
        line: usize,
    },
    BreakStatement {
        line: usize,
    },
    ContinueStatement {
        line: usize,
    },
    HapusStatement {
        target: Expr,
        line: usize,
    },
    TryCatchStatement {
        try_block: Block,
        catch_var: String,
        catch_block: Block,
        finally_block: Option<Block>,
        line: usize,
    },
    ThrowStatement {
        expr: Expr,
        line: usize,
    },
    AssertStatement {
        condition: Expr,
        message: Option<Expr>,
        line: usize,
    },
    ImportStatement {
        module: String,
        alias: Option<String>,
        items: Option<Vec<ImportItem>>,
        line: usize,
    },
    ExprStatement {
        expr: Expr,
        line: usize,
    },
    Block(Block),
}
