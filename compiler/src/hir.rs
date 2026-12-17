//! Typed high-level intermediate representation consumed by code generation.

use crate::ast::{BinOp, UnOp};
use crate::diag::Span;

pub type StructId = usize;
pub type EnumId = usize;
pub type FuncId = usize;
pub type LocalId = usize;
pub type GroupId = usize;
pub type LocalGroupId = usize;

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Int,
    Float,
    Bool,
    String,
    Unit,
    /// Growable heap list of one element type: `List<Int>`.
    List(Box<Type>),
    Struct(StructId),
    Enum(EnumId),
    Never,
    Error,
}

impl Type {
    pub fn name(&self, structs: &[StructInfo], enums: &[EnumInfo]) -> String {
        match self {
            Type::Int => "Int".to_string(),
            Type::Float => "Float".to_string(),
            Type::Bool => "Bool".to_string(),
            Type::String => "String".to_string(),
            Type::Unit => "Unit".to_string(),
            Type::List(inner) => format!("List<{}>", inner.name(structs, enums)),
            Type::Struct(id) => structs
                .get(*id)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "<struct>".to_string()),
            Type::Enum(id) => enums
                .get(*id)
                .map(|e| e.name.clone())
                .unwrap_or_else(|| "<enum>".to_string()),
            Type::Never => "Never".to_string(),
            Type::Error => "<error>".to_string(),
        }
    }

    pub fn is_never_or_error(&self) -> bool {
        matches!(self, Type::Never | Type::Error)
    }
}

#[derive(Debug, Clone)]
pub struct StructInfo {
    pub name: String,
    pub fields: Vec<FieldInfo>,
}

#[derive(Debug, Clone)]
pub struct FieldInfo {
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone)]
pub struct EnumInfo {
    pub name: String,
    pub variants: Vec<VariantInfo>,
}

#[derive(Debug, Clone)]
pub struct VariantInfo {
    pub name: String,
    pub fields: Vec<Type>,
}

#[derive(Debug, Clone)]
pub struct LocalInfo {
    pub name: String,
    pub ty: Type,
    pub mutable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupAccess {
    Global(GroupId),
    Local(LocalGroupId),
}

#[derive(Debug, Clone)]
pub struct GroupInfo {
    pub name: String,
    pub fields: Vec<GroupFieldInfo>,
}

#[derive(Debug, Clone)]
pub struct GroupFieldInfo {
    pub name: String,
    pub ty: Type,
    pub mutable: bool,
}

#[derive(Debug, Clone)]
pub struct TypedProgram {
    pub structs: Vec<StructInfo>,
    pub enums: Vec<EnumInfo>,
    /// Global groups, initialized in declaration order before `main`.
    pub groups: Vec<GroupInfo>,
    pub functions: Vec<TypedFunction>,
    /// Synthetic function that initializes global groups.
    pub init: TypedFunction,
    pub main: FuncId,
}

#[derive(Debug, Clone)]
pub struct TypedFunction {
    pub name: String,
    pub params: Vec<LocalId>,
    pub ret: Type,
    pub locals: Vec<LocalInfo>,
    pub local_groups: Vec<GroupInfo>,
    pub body: TypedExpr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TypedExpr {
    pub kind: ExprKind,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Print { newline: bool },
    Len,
    ToString,
    Panic,
    Assert,
    ReadFile,
    WriteFile,
    ArgCount,
    Arg,
    ByteAt,
    Slice,
    ByteToString,
    ListNew,
    ListPush,
    ListGet,
    ListSet,
    ListPop,
    ListLen,
    ListJoin,
    ToFloat,
    F64Bits,
    F64FromBits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallTarget {
    Function(FuncId),
    Builtin(Builtin),
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Unit,
    Local(LocalId),
    Unary {
        op: UnOp,
        expr: Box<TypedExpr>,
    },
    Binary {
        op: BinOp,
        lhs: Box<TypedExpr>,
        rhs: Box<TypedExpr>,
    },
    Call {
        target: CallTarget,
        args: Vec<TypedExpr>,
    },
    If {
        cond: Box<TypedExpr>,
        then_branch: Box<TypedExpr>,
        else_branch: Option<Box<TypedExpr>>,
    },
    While {
        cond: Box<TypedExpr>,
        body: Box<TypedExpr>,
    },
    Return(Option<Box<TypedExpr>>),
    Break,
    Continue,
    Block {
        stmts: Vec<TypedStmt>,
        tail: Option<Box<TypedExpr>>,
    },
    StructInit {
        struct_id: StructId,
        fields: Vec<(usize, TypedExpr)>,
    },
    EnumInit {
        enum_id: EnumId,
        variant: usize,
        args: Vec<TypedExpr>,
    },
    Field {
        base: Box<TypedExpr>,
        field: usize,
    },
    GroupField {
        group: GroupAccess,
        field: usize,
    },
    Match {
        scrutinee: Box<TypedExpr>,
        arms: Vec<TypedArm>,
    },
    Error,
}

#[derive(Debug, Clone)]
pub enum TypedStmt {
    Let {
        local: LocalId,
        init: TypedExpr,
    },
    Assign {
        local: LocalId,
        value: TypedExpr,
    },
    GroupInit {
        group: GroupAccess,
        inits: Vec<TypedExpr>,
    },
    GroupAssign {
        group: GroupAccess,
        field: usize,
        value: TypedExpr,
    },
    FieldAssign {
        base: TypedExpr,
        field: usize,
        value: TypedExpr,
    },
    Expr(TypedExpr),
}

#[derive(Debug, Clone)]
pub struct TypedArm {
    pub pattern: TypedPattern,
    pub guard: Option<TypedExpr>,
    pub body: TypedExpr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TypedPattern {
    pub kind: PatternKind,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum PatternKind {
    Wildcard,
    Binding(LocalId),
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    Unit,
    Enum {
        enum_id: EnumId,
        variant: usize,
        fields: Vec<TypedPattern>,
    },
    Struct {
        struct_id: StructId,
        /// Patterns in declaration order, one per field.
        fields: Vec<TypedPattern>,
    },
    Error,
}
