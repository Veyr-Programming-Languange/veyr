//! Name resolution, type checking, pattern exhaustiveness, and lowering to HIR.

use std::collections::{HashMap, HashSet};

use crate::ast::{self, Block, Expr, Function, Item, MatchArm, Pattern, Program, Stmt, UnOp};
use crate::ast::{ExprKind as AExprKind, PatternKind as APatternKind};
use crate::diag::{Diagnostic, Span};
use crate::hir::*;

const BUILTINS: &[&str] = &[
    "print",
    "println",
    "len",
    "to_string",
    "panic",
    "assert",
    "read_file",
    "write_file",
    "arg_count",
    "arg",
    "byte_at",
    "slice",
    "byte_to_string",
    "list",
    "push",
    "list_get",
    "list_set",
    "list_pop",
    "join",
    "to_float",
    "__veyr_f64_bits",
    "__veyr_f64_from_bits",
];

fn is_builtin(name: &str) -> bool {
    BUILTINS.contains(&name)
}

fn is_builtin_type(name: &str) -> bool {
    matches!(name, "Int" | "Float" | "Bool" | "String" | "Unit" | "List")
}

fn resolve_type(
    te: &ast::TypeExpr,
    struct_ids: &HashMap<String, StructId>,
    enum_ids: &HashMap<String, EnumId>,
    diags: &mut Vec<Diagnostic>,
) -> Type {
    match te.name.as_str() {
        "Int" => Type::Int,
        "Float" => Type::Float,
        "Bool" => Type::Bool,
        "String" => Type::String,
        "Unit" => Type::Unit,
        "List" => {
            if te.args.len() != 1 {
                diags.push(Diagnostic::error(
                    format!(
                        "type `List` expects 1 type argument, found {}",
                        te.args.len()
                    ),
                    te.span,
                ));
                Type::Error
            } else {
                let inner = resolve_type(&te.args[0], struct_ids, enum_ids, diags);
                if inner == Type::Unit {
                    diags.push(Diagnostic::error(
                        "`List<Unit>` is not supported; lists hold values with a runtime representation",
                        te.span,
                    ));
                    Type::Error
                } else {
                    Type::List(Box::new(inner))
                }
            }
        }
        other => {
            if let Some(id) = struct_ids.get(other) {
                Type::Struct(*id)
            } else if let Some(id) = enum_ids.get(other) {
                Type::Enum(*id)
            } else {
                diags.push(Diagnostic::error(
                    format!("unknown type `{other}`"),
                    te.span,
                ));
                Type::Error
            }
        }
    }
}

struct FnSig {
    params: Vec<Type>,
    ret: Type,
    span: Span,
}

pub fn check(program: &Program) -> Result<TypedProgram, Vec<Diagnostic>> {
    let mut diags: Vec<Diagnostic> = Vec::new();

    let mut structs: Vec<StructInfo> = Vec::new();
    let mut enums: Vec<EnumInfo> = Vec::new();
    let mut struct_ids: HashMap<String, StructId> = HashMap::new();
    let mut enum_ids: HashMap<String, EnumId> = HashMap::new();
    let mut struct_origin: Vec<Span> = Vec::new();
    let mut enum_origin: Vec<Span> = Vec::new();

    // Pass 1: register type names so declarations may refer to each other in
    // any order (including recursively).
    for item in &program.items {
        match item {
            Item::Struct(sd) => {
                let name = &sd.name.name;
                if is_builtin_type(name) {
                    diags.push(Diagnostic::error(
                        format!("type name `{name}` is reserved for a builtin type"),
                        sd.name.span,
                    ));
                    continue;
                }
                if let Some(prev) = structs
                    .iter()
                    .find(|s| s.name == *name)
                    .map(|s| s.name.clone())
                {
                    let _ = prev;
                    diags.push(Diagnostic::error(
                        format!("duplicate type definition `{name}`"),
                        sd.name.span,
                    ));
                    continue;
                }
                if enums.iter().any(|e| e.name == *name) {
                    diags.push(Diagnostic::error(
                        format!("duplicate type definition `{name}`"),
                        sd.name.span,
                    ));
                    continue;
                }
                let id = structs.len();
                structs.push(StructInfo {
                    name: name.clone(),
                    fields: Vec::new(),
                });
                struct_origin.push(sd.name.span);
                struct_ids.insert(name.clone(), id);
            }
            Item::Enum(ed) => {
                let name = &ed.name.name;
                if is_builtin_type(name) {
                    diags.push(Diagnostic::error(
                        format!("type name `{name}` is reserved for a builtin type"),
                        ed.name.span,
                    ));
                    continue;
                }
                if enums.iter().any(|e| e.name == *name) || structs.iter().any(|s| s.name == *name) {
                    diags.push(Diagnostic::error(
                        format!("duplicate type definition `{name}`"),
                        ed.name.span,
                    ));
                    continue;
                }
                let id = enums.len();
                enums.push(EnumInfo {
                    name: name.clone(),
                    variants: Vec::new(),
                });
                enum_origin.push(ed.name.span);
                enum_ids.insert(name.clone(), id);
            }
            Item::Function(_) | Item::Group(_) | Item::Import(_) => {}
        }
    }

    // Pass 2: resolve fields and variant payloads.
    for item in &program.items {
        match item {
            Item::Struct(sd) => {
                let Some(&id) = struct_ids.get(&sd.name.name) else {
                    continue;
                };
                if struct_origin[id] != sd.name.span {
                    continue;
                }
                let mut fields: Vec<FieldInfo> = Vec::new();
                let mut seen: HashMap<String, Span> = HashMap::new();
                for fd in &sd.fields {
                    if seen.contains_key(&fd.name.name) {
                        diags.push(Diagnostic::error(
                            format!("duplicate field `{}` in struct `{}`", fd.name.name, sd.name.name),
                            fd.name.span,
                        ));
                        continue;
                    }
                    seen.insert(fd.name.name.clone(), fd.name.span);
                    let ty = resolve_type(&fd.ty, &struct_ids, &enum_ids, &mut diags);
                    fields.push(FieldInfo {
                        name: fd.name.name.clone(),
                        ty,
                    });
                }
                structs[id].fields = fields;
            }
            Item::Enum(ed) => {
                let Some(&id) = enum_ids.get(&ed.name.name) else {
                    continue;
                };
                if enum_origin[id] != ed.name.span {
                    continue;
                }
                let mut variants: Vec<VariantInfo> = Vec::new();
                let mut seen: HashSet<String> = HashSet::new();
                for vd in &ed.variants {
                    if !seen.insert(vd.name.name.clone()) {
                        diags.push(Diagnostic::error(
                            format!(
                                "duplicate variant `{}` in enum `{}`",
                                vd.name.name, ed.name.name
                            ),
                            vd.name.span,
                        ));
                        continue;
                    }
                    let mut fields = Vec::new();
                    for te in &vd.fields {
                        fields.push(resolve_type(te, &struct_ids, &enum_ids, &mut diags));
                    }
                    variants.push(VariantInfo {
                        name: vd.name.name.clone(),
                        fields,
                    });
                }
                enums[id].variants = variants;
            }
            Item::Function(_) | Item::Group(_) | Item::Import(_) => {}
        }
    }

    // Pass 3: collect function signatures.
    let mut sigs: Vec<FnSig> = Vec::new();
    let mut fn_defs: Vec<&Function> = Vec::new();
    let mut func_ids: HashMap<String, FuncId> = HashMap::new();
    for item in &program.items {
        let Item::Function(f) = item else {
            continue;
        };
        let name = &f.name.name;
        if is_builtin(name) {
            diags.push(Diagnostic::error(
                format!("function name `{name}` is reserved for a builtin"),
                f.name.span,
            ));
            continue;
        }
        if is_builtin_type(name)
            || struct_ids.contains_key(name)
            || enum_ids.contains_key(name)
        {
            diags.push(Diagnostic::error(
                format!("function name `{name}` conflicts with a type name"),
                f.name.span,
            ));
            continue;
        }
        if func_ids.contains_key(name) {
            diags.push(
                Diagnostic::error(format!("duplicate function `{name}`"), f.name.span)
                    .with_note("function names must be unique in a program"),
            );
            continue;
        }
        let mut params = Vec::new();
        let mut seen_params: HashMap<String, Span> = HashMap::new();
        for p in &f.params {
            if seen_params.contains_key(&p.name.name) {
                diags.push(Diagnostic::error(
                    format!("duplicate parameter `{}` in function `{name}`", p.name.name),
                    p.name.span,
                ));
            } else {
                seen_params.insert(p.name.name.clone(), p.name.span);
            }
            let ty = resolve_type(&p.ty, &struct_ids, &enum_ids, &mut diags);
            if ty == Type::Unit {
                diags.push(Diagnostic::error(
                    "parameters cannot have type `Unit`",
                    p.ty.span,
                ));
            }
            params.push(ty);
        }
        let ret = match &f.ret {
            Some(te) => resolve_type(te, &struct_ids, &enum_ids, &mut diags),
            None => Type::Unit,
        };
        let id = sigs.len();
        sigs.push(FnSig {
            params,
            ret,
            span: f.span,
        });
        fn_defs.push(f);
        func_ids.insert(name.clone(), id);
    }

    // Pass 4: synthesize global initialization and type-check function bodies.
    //
    // Global groups are checked in source order. Their initializers may call
    // any function (signatures are already known) and may refer to groups
    // declared earlier, but not to themselves or later groups.
    let mut group_names: HashSet<String> = HashSet::new();
    let mut valid_group_defs: Vec<&ast::GroupDef> = Vec::new();
    for item in &program.items {
        let Item::Group(gd) = item else {
            continue;
        };
        let name = &gd.name.name;
        let mut ok = true;
        if is_builtin_type(name) || is_builtin(name) {
            diags.push(Diagnostic::error(
                format!("group name `{name}` is reserved"),
                gd.name.span,
            ));
            ok = false;
        } else if struct_ids.contains_key(name) || enum_ids.contains_key(name) {
            diags.push(Diagnostic::error(
                format!("group name `{name}` conflicts with a type name"),
                gd.name.span,
            ));
            ok = false;
        } else if func_ids.contains_key(name) {
            diags.push(Diagnostic::error(
                format!("group name `{name}` conflicts with a function name"),
                gd.name.span,
            ));
            ok = false;
        } else if group_names.contains(name) {
            diags.push(Diagnostic::error(
                format!("duplicate group `{name}`"),
                gd.name.span,
            ));
            ok = false;
        }
        if ok {
            group_names.insert(name.clone());
            valid_group_defs.push(gd);
        }
    }

    let mut init_checker = FnChecker {
        structs: &structs,
        enums: &enums,
        struct_ids: &struct_ids,
        enum_ids: &enum_ids,
        func_ids: &func_ids,
        sigs: &sigs,
        diags: &mut diags,
        locals: Vec::new(),
        scopes: vec![HashMap::new()],
        global_groups: Vec::new(),
        local_groups: Vec::new(),
        group_scopes: vec![HashMap::new()],
        ret: Type::Unit,
        loop_depth: 0,
    };

    let mut init_stmts = Vec::new();
    for gd in valid_group_defs {
        let gname = gd.name.name.clone();
        let mut seen_fields: HashSet<String> = HashSet::new();
        let mut fields: Vec<GroupFieldInfo> = Vec::new();
        let mut inits: Vec<TypedExpr> = Vec::new();
        for fd in &gd.fields {
            if !seen_fields.insert(fd.name.name.clone()) {
                let _ = init_checker.check_expr(&fd.init, None);
                init_checker.error(
                    format!(
                        "duplicate member `{}` in group `{gname}`",
                        fd.name.name
                    ),
                    fd.name.span,
                );
                continue;
            }
            let annot = match &fd.ty {
                Some(te) => Some(resolve_type(
                    te,
                    &struct_ids,
                    &enum_ids,
                    &mut *init_checker.diags,
                )),
                None => None,
            };
            let init_typed = init_checker.check_expr(&fd.init, annot.as_ref());
            let mut ty = match &annot {
                Some(t) => t.clone(),
                None => init_typed.ty.clone(),
            };
            if annot.is_none() && ty == Type::Never {
                init_checker.error(
                    format!(
                        "cannot infer type of group member `{}` because its initializer diverges; add a type annotation",
                        fd.name.name
                    ),
                    fd.name.span,
                );
                ty = Type::Error;
            }
            if ty == Type::Unit {
                init_checker.error(
                    format!("group member `{}` cannot have type `Unit`", fd.name.name),
                    fd.name.span,
                );
            }
            fields.push(GroupFieldInfo {
                name: fd.name.name.clone(),
                ty,
                mutable: fd.mutable,
            });
            inits.push(init_typed);
        }
        let gid = init_checker.global_groups.len();
        init_checker.global_groups.push(GroupInfo {
            name: gname.clone(),
            fields,
        });
        init_checker.group_scopes[0].insert(gname, GroupBinding::Global(gid));
        init_stmts.push(TypedStmt::GroupInit {
            group: GroupAccess::Global(gid),
            inits,
        });
    }

    let init = TypedFunction {
        name: "__veyr_init".to_string(),
        params: Vec::new(),
        ret: Type::Unit,
        locals: std::mem::take(&mut init_checker.locals),
        local_groups: std::mem::take(&mut init_checker.local_groups),
        body: TypedExpr {
            kind: ExprKind::Block {
                stmts: init_stmts,
                tail: None,
            },
            ty: Type::Unit,
            span: program.span,
        },
        span: program.span,
    };
    let groups = std::mem::take(&mut init_checker.global_groups);
    let global_group_scope: HashMap<String, GroupBinding> = groups
        .iter()
        .enumerate()
        .map(|(id, group)| (group.name.clone(), GroupBinding::Global(id)))
        .collect();

    let mut functions: Vec<TypedFunction> = Vec::new();
    for (fid, f) in fn_defs.iter().enumerate() {
        let sig = &sigs[fid];
        let mut checker = FnChecker {
            structs: &structs,
            enums: &enums,
            struct_ids: &struct_ids,
            enum_ids: &enum_ids,
            func_ids: &func_ids,
            sigs: &sigs,
            diags: &mut diags,
            locals: Vec::new(),
            scopes: vec![HashMap::new()],
            global_groups: groups.clone(),
            local_groups: Vec::new(),
            group_scopes: vec![global_group_scope.clone()],
            ret: sig.ret.clone(),
            loop_depth: 0,
        };
        let mut param_locals = Vec::new();
        for (p, ty) in f.params.iter().zip(sig.params.iter()) {
            let name = p.name.name.clone();
            param_locals.push(checker.declare_binding(&name, ty.clone(), false, p.name.span));
        }
        let body = checker.check_block(&f.body, Some(&sig.ret));
        let locals = std::mem::take(&mut checker.locals);
        let local_groups = std::mem::take(&mut checker.local_groups);
        functions.push(TypedFunction {
            name: f.name.name.clone(),
            params: param_locals,
            ret: sig.ret.clone(),
            locals,
            local_groups,
            body,
            span: f.span,
        });
    }

    // Validate `main`.
    let mut main_id = 0usize;
    match func_ids.get("main") {
        None => {
            diags.push(Diagnostic::error(
                "missing `main` function; a VEYR program needs `fun main() { ... }`",
                program.span,
            ));
        }
        Some(&id) => {
            main_id = id;
            let sig = &sigs[id];
            if !sig.params.is_empty() {
                diags.push(Diagnostic::error(
                    format!(
                        "`main` must not take parameters (found {})",
                        sig.params.len()
                    ),
                    sig.span,
                ));
            }
            if sig.ret != Type::Unit {
                let ret = sig.ret.name(&structs, &enums);
                diags.push(Diagnostic::error(
                    format!("`main` must return `Unit`, found `{ret}`"),
                    sig.span,
                ));
            }
        }
    }

    if diags.is_empty() {
        Ok(TypedProgram {
            structs,
            enums,
            groups,
            functions,
            init,
            main: main_id,
        })
    } else {
        Err(diags)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroupBinding {
    Global(GroupId),
    Local(LocalGroupId),
}

impl GroupBinding {
    fn access(self) -> GroupAccess {
        match self {
            GroupBinding::Global(id) => GroupAccess::Global(id),
            GroupBinding::Local(id) => GroupAccess::Local(id),
        }
    }
}

fn mk_local_expr(id: LocalId, ty: Type, span: Span) -> TypedExpr {
    TypedExpr {
        kind: ExprKind::Local(id),
        ty,
        span,
    }
}

fn mk_int_expr(value: i64, span: Span) -> TypedExpr {
    TypedExpr {
        kind: ExprKind::Int(value),
        ty: Type::Int,
        span,
    }
}

fn mk_bool_expr(value: bool, span: Span) -> TypedExpr {
    TypedExpr {
        kind: ExprKind::Bool(value),
        ty: Type::Bool,
        span,
    }
}

fn mk_assign_stmt(local: LocalId, value: TypedExpr) -> TypedStmt {
    TypedStmt::Assign { local, value }
}

fn mk_add_one_expr(id: LocalId, span: Span) -> TypedExpr {
    TypedExpr {
        kind: ExprKind::Binary {
            op: ast::BinOp::Add,
            lhs: Box::new(mk_local_expr(id, Type::Int, span)),
            rhs: Box::new(mk_int_expr(1, span)),
        },
        ty: Type::Int,
        span,
    }
}

struct FnChecker<'a> {
    structs: &'a [StructInfo],
    enums: &'a [EnumInfo],
    struct_ids: &'a HashMap<String, StructId>,
    enum_ids: &'a HashMap<String, EnumId>,
    func_ids: &'a HashMap<String, FuncId>,
    sigs: &'a [FnSig],
    diags: &'a mut Vec<Diagnostic>,
    locals: Vec<LocalInfo>,
    scopes: Vec<HashMap<String, LocalId>>,
    global_groups: Vec<GroupInfo>,
    local_groups: Vec<GroupInfo>,
    group_scopes: Vec<HashMap<String, GroupBinding>>,
    ret: Type,
    loop_depth: usize,
}

impl<'a> FnChecker<'a> {
    fn tn(&self, ty: &Type) -> String {
        ty.name(self.structs, self.enums)
    }

    fn error(&mut self, message: impl Into<String>, span: Span) {
        self.diags.push(Diagnostic::error(message, span));
    }

    fn err_expr(&self, span: Span) -> TypedExpr {
        TypedExpr {
            kind: ExprKind::Error,
            ty: Type::Error,
            span,
        }
    }

    fn unify(&mut self, actual: &Type, expected: &Type, span: Span) -> Type {
        if *actual == Type::Error || *expected == Type::Error {
            return Type::Error;
        }
        if *actual == Type::Never {
            return expected.clone();
        }
        if *expected == Type::Never {
            return actual.clone();
        }
        if actual == expected {
            return actual.clone();
        }
        let found = self.tn(actual);
        let wanted = self.tn(expected);
        self.error(
            format!("type mismatch: expected `{wanted}`, found `{found}`"),
            span,
        );
        Type::Error
    }

    fn coerce(&mut self, mut expr: TypedExpr, expected: Option<&Type>) -> TypedExpr {
        if let Some(expected) = expected {
            let ty = self.unify(&expr.ty, expected, expr.span);
            expr.ty = ty;
        }
        expr
    }

    fn lookup(&self, name: &str) -> Option<LocalId> {
        for scope in self.scopes.iter().rev() {
            if let Some(id) = scope.get(name) {
                return Some(*id);
            }
        }
        None
    }

    fn lookup_group(&self, name: &str) -> Option<GroupBinding> {
        for scope in self.group_scopes.iter().rev() {
            if let Some(binding) = scope.get(name) {
                return Some(*binding);
            }
        }
        None
    }

    fn lookup_group_field(&self, binding: GroupBinding, field: &ast::Ident) -> Option<(usize, Type, bool)> {
        let group = match binding {
            GroupBinding::Global(id) => self.global_groups.get(id),
            GroupBinding::Local(id) => self.local_groups.get(id),
        }?;
        let idx = group.fields.iter().position(|f| f.name == field.name)?;
        let info = &group.fields[idx];
        Some((idx, info.ty.clone(), info.mutable))
    }

    fn group_name_of(&self, binding: GroupBinding) -> String {
        match binding {
            GroupBinding::Global(id) => self
                .global_groups
                .get(id)
                .map(|g| g.name.clone())
                .unwrap_or_else(|| "<group>".to_string()),
            GroupBinding::Local(id) => self
                .local_groups
                .get(id)
                .map(|g| g.name.clone())
                .unwrap_or_else(|| "<group>".to_string()),
        }
    }

    fn place_root_is_mutable(&self, expr: &Expr) -> bool {
        match &expr.kind {
            AExprKind::Ident(name) => self
                .lookup(name)
                .map_or(false, |local| self.locals[local].mutable),
            AExprKind::Field { base, field } => {
                if let AExprKind::Ident(name) = &base.kind {
                    if self.lookup(name).is_none() {
                        if let Some(binding) = self.lookup_group(name) {
                            return self
                                .lookup_group_field(binding, field)
                                .map_or(false, |(_, _, mutable)| mutable);
                        }
                    }
                }
                self.place_root_is_mutable(base)
            }
            _ => false,
        }
    }

    fn add_local(&mut self, name: &str, ty: Type, mutable: bool, span: Span) -> LocalId {
        if self.lookup_group(name).is_some() {
            self.error(
                format!("`{name}` is already a group name and cannot be used as a variable or parameter"),
                span,
            );
        }
        if is_builtin(name) {
            self.error(
                format!("`{name}` is reserved for a builtin and cannot be used as a variable name"),
                span,
            );
        }
        let id = self.locals.len();
        self.locals.push(LocalInfo {
            name: name.to_string(),
            ty,
            mutable,
        });
        id
    }

    fn add_hidden_local(&mut self, name: &str, ty: Type, mutable: bool) -> LocalId {
        let id = self.locals.len();
        self.locals.push(LocalInfo {
            name: name.to_string(),
            ty,
            mutable,
        });
        id
    }

    fn declare_binding(&mut self, name: &str, ty: Type, mutable: bool, span: Span) -> LocalId {
        let id = self.add_local(name, ty, mutable, span);
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), id);
        }
        id
    }

    fn check_expr(&mut self, expr: &Expr, expected: Option<&Type>) -> TypedExpr {
        let out = self.check_expr_inner(expr, expected);
        self.coerce(out, expected)
    }

    fn check_block(&mut self, block: &Block, expected: Option<&Type>) -> TypedExpr {
        let out = self.check_block_inner(block, expected);
        self.coerce(out, expected)
    }

    fn check_block_inner(&mut self, block: &Block, expected: Option<&Type>) -> TypedExpr {
        self.scopes.push(HashMap::new());
        self.group_scopes.push(HashMap::new());
        let mut stmts = Vec::new();
        let mut diverged = false;
        for stmt in &block.stmts {
            let typed = self.check_stmt(stmt);
            match &typed {
                TypedStmt::Let { init, .. } => {
                    if init.ty == Type::Never {
                        diverged = true;
                    }
                }
                TypedStmt::Assign { value, .. }
                | TypedStmt::GroupAssign { value, .. }
                | TypedStmt::Expr(value) => {
                    if value.ty == Type::Never {
                        diverged = true;
                    }
                }
                TypedStmt::FieldAssign { base, value, .. } => {
                    if base.ty == Type::Never || value.ty == Type::Never {
                        diverged = true;
                    }
                }
                TypedStmt::GroupInit { inits, .. } => {
                    if inits.iter().any(|e| e.ty == Type::Never) {
                        diverged = true;
                    }
                }
            }
            stmts.push(typed);
        }
        let (tail, ty) = if diverged {
            // Statements after a diverging statement are unreachable. Type-check
            // a tail for diagnostics but keep the block's type `Never`.
            let tail = block.tail.as_ref().map(|tail_expr| {
                Box::new(self.check_expr(tail_expr, None))
            });
            (tail, Type::Never)
        } else {
            match &block.tail {
                Some(tail_expr) => {
                    let typed = self.check_expr(tail_expr, expected);
                    let ty = typed.ty.clone();
                    (Some(Box::new(typed)), ty)
                }
                None => (None, Type::Unit),
            }
        };
        self.scopes.pop();
        self.group_scopes.pop();
        TypedExpr {
            kind: ExprKind::Block { stmts, tail },
            ty,
            span: block.span,
        }
    }

    fn check_group_decl(&mut self, gd: &ast::GroupDef) -> TypedStmt {
        let gname = gd.name.name.clone();
        if is_builtin_type(&gname)
            || is_builtin(&gname)
            || self.func_ids.contains_key(&gname)
            || self.struct_ids.contains_key(&gname)
            || self.enum_ids.contains_key(&gname)
        {
            self.error(
                format!("group name `{gname}` conflicts with a type, function, builtin, or primitive name"),
                gd.name.span,
            );
        }
        if self.lookup(&gname).is_some() {
            self.error(
                format!("`{gname}` is already a variable name; choose a different group name"),
                gd.name.span,
            );
        }
        if self
            .group_scopes
            .last()
            .map_or(false, |scope| scope.contains_key(&gname))
        {
            self.error(
                format!("group `{gname}` is already defined in this scope"),
                gd.name.span,
            );
        }
        let mut seen_fields: HashSet<String> = HashSet::new();
        let mut fields: Vec<GroupFieldInfo> = Vec::new();
        let mut inits: Vec<TypedExpr> = Vec::new();
        for fd in &gd.fields {
            if !seen_fields.insert(fd.name.name.clone()) {
                let _ = self.check_expr(&fd.init, None);
                self.error(
                    format!("duplicate member `{}` in group `{gname}`", fd.name.name),
                    fd.name.span,
                );
                continue;
            }
            let annot = fd
                .ty
                .as_ref()
                .map(|te| resolve_type(te, self.struct_ids, self.enum_ids, self.diags));
            let init_typed = self.check_expr(&fd.init, annot.as_ref());
            let mut ty = match &annot {
                Some(t) => t.clone(),
                None => init_typed.ty.clone(),
            };
            if annot.is_none() && ty == Type::Never {
                self.error(
                    format!(
                        "cannot infer type of group member `{}` because its initializer diverges; add a type annotation",
                        fd.name.name
                    ),
                    fd.name.span,
                );
                ty = Type::Error;
            }
            if ty == Type::Unit {
                self.error(
                    format!("group member `{}` cannot have type `Unit`", fd.name.name),
                    fd.name.span,
                );
            }
            fields.push(GroupFieldInfo {
                name: fd.name.name.clone(),
                ty,
                mutable: fd.mutable,
            });
            inits.push(init_typed);
        }
        let id = self.local_groups.len();
        self.local_groups.push(GroupInfo {
            name: gname.clone(),
            fields,
        });
        if let Some(scope) = self.group_scopes.last_mut() {
            scope.insert(gname, GroupBinding::Local(id));
        }
        TypedStmt::GroupInit {
            group: GroupAccess::Local(id),
            inits,
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt) -> TypedStmt {
        match stmt {
            Stmt::Let {
                mutable,
                name,
                ty,
                init,
                span: _,
            } => {
                let annot = ty
                    .as_ref()
                    .map(|te| resolve_type(te, self.struct_ids, self.enum_ids, self.diags));
                let init_typed = self.check_expr(init, annot.as_ref());
                let local_ty = match &annot {
                    Some(t) => t.clone(),
                    None => init_typed.ty.clone(),
                };
                let local = self.declare_binding(&name.name, local_ty, *mutable, name.span);
                TypedStmt::Let {
                    local,
                    init: init_typed,
                }
            }
            Stmt::Assign {
                target,
                value,
                span,
            } => {
                if let AExprKind::Ident(name) = &target.kind {
                    if let Some(local) = self.lookup(name) {
                        let local_ty = self.locals[local].ty.clone();
                        let mutable = self.locals[local].mutable;
                        let value_typed = self.check_expr(value, Some(&local_ty));
                        if !mutable {
                            self.error(
                                format!(
                                    "cannot assign to immutable variable `{name}`; declare it with `var` instead of `let`"
                                ),
                                *span,
                            );
                        }
                        return TypedStmt::Assign {
                            local,
                            value: value_typed,
                        };
                    }
                    let _ = self.check_expr(value, None);
                    self.error(format!("undefined variable `{name}`"), target.span);
                    TypedStmt::Expr(self.err_expr(*span))
                } else if let AExprKind::Field { base, field } = &target.kind {
                    // Direct group member assignment: `group.member = value`.
                    if let AExprKind::Ident(name) = &base.kind {
                        if self.lookup(name).is_none() {
                            if let Some(binding) = self.lookup_group(name) {
                                let grp = self.group_name_of(binding);
                                return match self.lookup_group_field(binding, field) {
                                    Some((idx, field_ty, mutable)) => {
                                        let value_typed = self.check_expr(value, Some(&field_ty));
                                        if !mutable {
                                            self.error(
                                                format!(
                                                    "cannot assign to immutable group member `@{grp}::{}`; declare it with `var` in the group",
                                                    field.name
                                                ),
                                                *span,
                                            );
                                        }
                                        TypedStmt::GroupAssign {
                                            group: binding.access(),
                                            field: idx,
                                            value: value_typed,
                                        }
                                    }
                                    None => {
                                        let _ = self.check_expr(value, None);
                                        self.error(
                                            format!(
                                                "group `{grp}` has no member `{}`; access members with `@{grp}::member`",
                                                field.name
                                            ),
                                            field.span,
                                        );
                                        TypedStmt::Expr(self.err_expr(*span))
                                    }
                                };
                            }
                        }
                    }
                    let base_typed = self.check_expr(base, None);
                    if base_typed.ty == Type::Error {
                        let _ = self.check_expr(value, None);
                        return TypedStmt::Expr(self.err_expr(*span));
                    }
                    if base_typed.ty == Type::Never {
                        let _ = self.check_expr(value, None);
                        self.error(
                            "cannot assign to a field of a diverging expression",
                            *span,
                        );
                        return TypedStmt::Expr(self.err_expr(*span));
                    }
                    let sid = match base_typed.ty.clone() {
                        Type::Struct(sid) => sid,
                        other => {
                            let _ = self.check_expr(value, None);
                            let found = self.tn(&other);
                            self.error(
                                format!(
                                    "cannot assign to field `{}` on value of type `{found}`",
                                    field.name
                                ),
                                field.span,
                            );
                            return TypedStmt::Expr(self.err_expr(*span));
                        }
                    };
                    let field_idx = self.structs[sid]
                        .fields
                        .iter()
                        .position(|f| f.name == field.name);
                    let Some(field_idx) = field_idx else {
                        let sname = self.structs[sid].name.clone();
                        let _ = self.check_expr(value, None);
                        self.error(
                            format!("struct `{sname}` has no field `{}`", field.name),
                            field.span,
                        );
                        return TypedStmt::Expr(self.err_expr(*span));
                    };
                    let field_ty = self.structs[sid].fields[field_idx].ty.clone();
                    let value_typed = self.check_expr(value, Some(&field_ty));
                    if !self.place_root_is_mutable(target) {
                        self.error(
                            "cannot assign to a field of an immutable place; declare the binding with `var`",
                            *span,
                        );
                    }
                    TypedStmt::FieldAssign {
                        base: base_typed,
                        field: field_idx,
                        value: value_typed,
                    }
                } else {
                    let _ = self.check_expr(value, None);
                    self.error(
                        "invalid assignment target; only variables can be assigned",
                        target.span,
                    );
                    TypedStmt::Expr(self.err_expr(*span))
                }
            }
            Stmt::Group(gd) => self.check_group_decl(gd),
            Stmt::Expr(expr) => TypedStmt::Expr(self.check_expr(expr, None)),
        }
    }

    fn check_expr_inner(&mut self, expr: &Expr, expected: Option<&Type>) -> TypedExpr {
        let span = expr.span;
        match &expr.kind {
            AExprKind::Int(n) => TypedExpr {
                kind: ExprKind::Int(*n),
                ty: Type::Int,
                span,
            },
            AExprKind::Float(f) => TypedExpr {
                kind: ExprKind::Float(*f),
                ty: Type::Float,
                span,
            },
            AExprKind::Bool(b) => TypedExpr {
                kind: ExprKind::Bool(*b),
                ty: Type::Bool,
                span,
            },
            AExprKind::String(s) => TypedExpr {
                kind: ExprKind::String(s.clone()),
                ty: Type::String,
                span,
            },
            AExprKind::Interp(parts) => self.check_interp(parts, span),
            AExprKind::Unit => TypedExpr {
                kind: ExprKind::Unit,
                ty: Type::Unit,
                span,
            },
            AExprKind::Ident(name) => {
                if let Some(local) = self.lookup(name) {
                    let ty = self.locals[local].ty.clone();
                    TypedExpr {
                        kind: ExprKind::Local(local),
                        ty,
                        span,
                    }
                } else {
                    let note = if let Some(binding) = self.lookup_group(name) {
                        let grp = self.group_name_of(binding);
                        Some(format!(
                            "`{grp}` is a group; access its members with `@{grp}::member` (or `{grp}.member`)"
                        ))
                    } else if self.func_ids.contains_key(name) {
                        Some(format!("`{name}` is a function; call it with `{name}(...)`"))
                    } else if self.struct_ids.contains_key(name) || self.enum_ids.contains_key(name) {
                        Some(format!("`{name}` is a type, not a value"))
                    } else if is_builtin(name) {
                        Some(format!("`{name}` is a builtin function; call it with `{name}(...)`"))
                    } else {
                        None
                    };
                    let mut diag = Diagnostic::error(format!("undefined variable `{name}`"), span);
                    if let Some(note) = note {
                        diag = diag.with_note(note);
                    }
                    self.diags.push(diag);
                    self.err_expr(span)
                }
            }
            AExprKind::Block(block) => self.check_block_inner(block, expected),
            AExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => self.check_if(cond, then_branch, else_branch.as_deref(), expected, span),
            AExprKind::Match { scrutinee, arms } => self.check_match(scrutinee, arms, expected, span),
            AExprKind::While { cond, body } => {
                let cond_typed = self.check_expr(cond, Some(&Type::Bool));
                self.loop_depth += 1;
                let body_typed = self.check_block(body, Some(&Type::Unit));
                self.loop_depth -= 1;
                TypedExpr {
                    kind: ExprKind::While {
                        cond: Box::new(cond_typed),
                        body: Box::new(body_typed),
                    },
                    ty: Type::Unit,
                    span,
                }
            }
            AExprKind::For { var, iter, body } => self.check_for(var, iter, body, span),
            AExprKind::Return(operand) => {
                let ret = self.ret.clone();
                if ret == Type::Unit {
                    if let Some(operand) = operand {
                        let value = self.check_expr(operand, None);
                        if !value.ty.is_never_or_error() {
                            let found = self.tn(&value.ty);
                            self.error(
                                format!("cannot return a value of type `{found}` from a function that returns `Unit`"),
                                operand.span,
                            );
                        }
                        TypedExpr {
                            kind: ExprKind::Return(Some(Box::new(value))),
                            ty: Type::Never,
                            span,
                        }
                    } else {
                        TypedExpr {
                            kind: ExprKind::Return(None),
                            ty: Type::Never,
                            span,
                        }
                    }
                } else if let Some(operand) = operand {
                    let value = self.check_expr(operand, Some(&ret));
                    TypedExpr {
                        kind: ExprKind::Return(Some(Box::new(value))),
                        ty: Type::Never,
                        span,
                    }
                } else {
                    let wanted = self.tn(&ret);
                    self.error(
                        format!("`return` needs a value of type `{wanted}`"),
                        span,
                    );
                    TypedExpr {
                        kind: ExprKind::Return(None),
                        ty: Type::Error,
                        span,
                    }
                }
            }
            AExprKind::Break => {
                if self.loop_depth == 0 {
                    self.error("`break` is only allowed inside a loop", span);
                }
                TypedExpr {
                    kind: ExprKind::Break,
                    ty: Type::Never,
                    span,
                }
            }
            AExprKind::Continue => {
                if self.loop_depth == 0 {
                    self.error("`continue` is only allowed inside a loop", span);
                }
                TypedExpr {
                    kind: ExprKind::Continue,
                    ty: Type::Never,
                    span,
                }
            }
            AExprKind::Unary { op, expr: operand } => {
                let operand_typed = self.check_expr(operand, None);
                let ty = match op {
                    UnOp::Neg => match &operand_typed.ty {
                        Type::Int | Type::Float | Type::Never => operand_typed.ty.clone(),
                        Type::Error => Type::Error,
                        other => {
                            let name = self.tn(other);
                            self.error(
                                format!("unary operator `-` cannot be applied to `{name}`"),
                                span,
                            );
                            Type::Error
                        }
                    },
                    UnOp::Not => match &operand_typed.ty {
                        Type::Bool => Type::Bool,
                        Type::Never => Type::Never,
                        Type::Error => Type::Error,
                        other => {
                            let name = self.tn(other);
                            self.error(
                                format!("unary operator `!` cannot be applied to `{name}`"),
                                span,
                            );
                            Type::Error
                        }
                    },
                };
                TypedExpr {
                    kind: ExprKind::Unary {
                        op: *op,
                        expr: Box::new(operand_typed),
                    },
                    ty,
                    span,
                }
            }
            AExprKind::Binary { op, lhs, rhs } => self.check_binary(*op, lhs, rhs, span),
            AExprKind::Call { callee, args } => self.check_call(callee, args, span, expected),
            AExprKind::Field { base, field } => {
                // `group.member` and `Enum.Variant` resolve before ordinary
                // struct field access.
                if let AExprKind::Ident(name) = &base.kind {
                    if self.lookup(name).is_none() {
                        if let Some(binding) = self.lookup_group(name) {
                            let grp = self.group_name_of(binding);
                            return match self.lookup_group_field(binding, field) {
                                Some((idx, ty, _)) => TypedExpr {
                                    kind: ExprKind::GroupField {
                                        group: binding.access(),
                                        field: idx,
                                    },
                                    ty,
                                    span,
                                },
                                None => {
                                    self.error(
                                        format!(
                                            "group `{grp}` has no member `{}`; access members with `@{grp}::member`",
                                            field.name
                                        ),
                                        field.span,
                                    );
                                    self.err_expr(span)
                                }
                            };
                        }
                        if self.enum_ids.contains_key(name) {
                            return self.check_enum_variant_value(name, &field.name, span);
                        }
                    }
                }
                let base_typed = self.check_expr(base, None);
                match base_typed.ty.clone() {
                    Type::Struct(sid) => {
                        let field_idx = self.structs[sid]
                            .fields
                            .iter()
                            .position(|f| f.name == field.name);
                        match field_idx {
                            Some(idx) => {
                                let ty = self.structs[sid].fields[idx].ty.clone();
                                TypedExpr {
                                    kind: ExprKind::Field {
                                        base: Box::new(base_typed),
                                        field: idx,
                                    },
                                    ty,
                                    span,
                                }
                            }
                            None => {
                                let sname = self.structs[sid].name.clone();
                                self.error(
                                    format!(
                                        "struct `{sname}` has no field `{}`",
                                        field.name
                                    ),
                                    field.span,
                                );
                                self.err_expr(span)
                            }
                        }
                    }
                    Type::Never => TypedExpr {
                        kind: ExprKind::Field {
                            base: Box::new(base_typed),
                            field: 0,
                        },
                        ty: Type::Never,
                        span,
                    },
                    Type::Error => self.err_expr(span),
                    other => {
                        let name = self.tn(&other);
                        self.error(
                            format!(
                                "type `{name}` has no fields (cannot access `{}`)",
                                field.name
                            ),
                            field.span,
                        );
                        self.err_expr(span)
                    }
                }
            }
            AExprKind::StructInit { name, fields } => self.check_struct_init(name, fields, span),
        }
    }

    fn check_interp(&mut self, parts: &[ast::InterpPart], span: Span) -> TypedExpr {
        let mut pieces: Vec<TypedExpr> = Vec::new();
        let mut failed = false;
        for part in parts {
            match part {
                ast::InterpPart::Literal(text) => {
                    if !text.is_empty() {
                        pieces.push(TypedExpr {
                            kind: ExprKind::String(text.clone()),
                            ty: Type::String,
                            span,
                        });
                    }
                }
                ast::InterpPart::Expr(expr) => {
                    let typed = self.check_expr(expr, None);
                    match typed.ty {
                        Type::Int
                        | Type::Float
                        | Type::Bool
                        | Type::String
                        | Type::Never
                        | Type::Error => {
                            if typed.ty == Type::Error {
                                failed = true;
                            } else {
                                let ty = if typed.ty == Type::Never {
                                    Type::Never
                                } else {
                                    Type::String
                                };
                                let expr_span = expr.span;
                                pieces.push(TypedExpr {
                                    kind: ExprKind::Call {
                                        target: CallTarget::Builtin(Builtin::ToString),
                                        args: vec![typed],
                                    },
                                    ty,
                                    span: expr_span,
                                });
                            }
                        }
                        other => {
                            let found = self.tn(&other);
                            self.error(
                                format!(
                                    "string interpolation cannot format values of type `{found}`; only Int, Float, Bool, and String can be interpolated"
                                ),
                                expr.span,
                            );
                            failed = true;
                        }
                    }
                }
            }
        }
        if failed {
            return self.err_expr(span);
        }
        let mut iter = pieces.into_iter();
        let Some(mut acc) = iter.next() else {
            return TypedExpr {
                kind: ExprKind::String(String::new()),
                ty: Type::String,
                span,
            };
        };
        for piece in iter {
            let lt = acc.ty.clone();
            let rt = piece.ty.clone();
            let ty = self.binary_result(ast::BinOp::Add, &lt, &rt, span);
            acc = TypedExpr {
                kind: ExprKind::Binary {
                    op: ast::BinOp::Add,
                    lhs: Box::new(acc),
                    rhs: Box::new(piece),
                },
                ty,
                span,
            };
        }
        acc.span = span;
        acc
    }

    fn check_for(
        &mut self,
        var: &ast::Ident,
        iter: &ast::ForIter,
        body: &Block,
        span: Span,
    ) -> TypedExpr {
        match iter {
            ast::ForIter::Range {
                start,
                end,
                inclusive,
            } => {
                let start_typed = self.check_expr(start, Some(&Type::Int));
                let end_typed = self.check_expr(end, Some(&Type::Int));
                let diverges = start_typed.ty == Type::Never || end_typed.ty == Type::Never;
                self.scopes.push(HashMap::new());
                self.group_scopes.push(HashMap::new());
                let var_id = self.declare_binding(&var.name, Type::Int, false, var.span);
                self.loop_depth += 1;
                let body_typed = self.check_block(body, Some(&Type::Unit));
                self.loop_depth -= 1;
                self.scopes.pop();
                self.group_scopes.pop();

                let iter_id = self.add_hidden_local("__veyr_for_iter", Type::Int, true);
                let end_id = self.add_hidden_local("__veyr_for_end", Type::Int, false);
                let mut stmts = vec![
                    TypedStmt::Let {
                        local: iter_id,
                        init: start_typed,
                    },
                    TypedStmt::Let {
                        local: end_id,
                        init: end_typed,
                    },
                ];
                if *inclusive {
                    let running_id =
                        self.add_hidden_local("__veyr_for_running", Type::Bool, true);
                    stmts.push(TypedStmt::Let {
                        local: running_id,
                        init: mk_bool_expr(true, span),
                    });
                    let iter_l = || mk_local_expr(iter_id, Type::Int, span);
                    let end_l = || mk_local_expr(end_id, Type::Int, span);
                    let running_l = || mk_local_expr(running_id, Type::Bool, span);
                    let bind = TypedStmt::Let {
                        local: var_id,
                        init: iter_l(),
                    };
                    let stop_block = TypedExpr {
                        kind: ExprKind::Block {
                            stmts: vec![mk_assign_stmt(
                                running_id,
                                mk_bool_expr(false, span),
                            )],
                            tail: None,
                        },
                        ty: Type::Unit,
                        span,
                    };
                    let inc_block = TypedExpr {
                        kind: ExprKind::Block {
                            stmts: vec![mk_assign_stmt(iter_id, mk_add_one_expr(iter_id, span))],
                            tail: None,
                        },
                        ty: Type::Unit,
                        span,
                    };
                    let eq = TypedExpr {
                        kind: ExprKind::Binary {
                            op: ast::BinOp::Eq,
                            lhs: Box::new(iter_l()),
                            rhs: Box::new(end_l()),
                        },
                        ty: Type::Bool,
                        span,
                    };
                    let step_if = TypedExpr {
                        kind: ExprKind::If {
                            cond: Box::new(eq),
                            then_branch: Box::new(stop_block),
                            else_branch: Some(Box::new(inc_block)),
                        },
                        ty: Type::Unit,
                        span,
                    };
                    let loop_body = TypedExpr {
                        kind: ExprKind::Block {
                            stmts: vec![
                                bind,
                                TypedStmt::Expr(step_if),
                                TypedStmt::Expr(body_typed),
                            ],
                            tail: None,
                        },
                        ty: Type::Unit,
                        span: body.span,
                    };
                    let le = TypedExpr {
                        kind: ExprKind::Binary {
                            op: ast::BinOp::Le,
                            lhs: Box::new(iter_l()),
                            rhs: Box::new(end_l()),
                        },
                        ty: Type::Bool,
                        span,
                    };
                    let cond = TypedExpr {
                        kind: ExprKind::Binary {
                            op: ast::BinOp::And,
                            lhs: Box::new(running_l()),
                            rhs: Box::new(le),
                        },
                        ty: Type::Bool,
                        span,
                    };
                    stmts.push(TypedStmt::Expr(TypedExpr {
                        kind: ExprKind::While {
                            cond: Box::new(cond),
                            body: Box::new(loop_body),
                        },
                        ty: Type::Unit,
                        span,
                    }));
                } else {
                    let bind = TypedStmt::Let {
                        local: var_id,
                        init: mk_local_expr(iter_id, Type::Int, span),
                    };
                    let step = mk_assign_stmt(iter_id, mk_add_one_expr(iter_id, span));
                    let loop_body = TypedExpr {
                        kind: ExprKind::Block {
                            stmts: vec![bind, step, TypedStmt::Expr(body_typed)],
                            tail: None,
                        },
                        ty: Type::Unit,
                        span: body.span,
                    };
                    let cond = TypedExpr {
                        kind: ExprKind::Binary {
                            op: ast::BinOp::Lt,
                            lhs: Box::new(mk_local_expr(iter_id, Type::Int, span)),
                            rhs: Box::new(mk_local_expr(end_id, Type::Int, span)),
                        },
                        ty: Type::Bool,
                        span,
                    };
                    stmts.push(TypedStmt::Expr(TypedExpr {
                        kind: ExprKind::While {
                            cond: Box::new(cond),
                            body: Box::new(loop_body),
                        },
                        ty: Type::Unit,
                        span,
                    }));
                }
                let ty = if diverges { Type::Never } else { Type::Unit };
                TypedExpr {
                    kind: ExprKind::Block { stmts, tail: None },
                    ty,
                    span,
                }
            }
            ast::ForIter::List(list_expr) => {
                let list_typed = self.check_expr(list_expr, None);
                let mut collection_error = false;
                let mut diverges = false;
                let elem = match list_typed.ty.clone() {
                    Type::List(elem) => *elem,
                    Type::Never => {
                        diverges = true;
                        Type::Error
                    }
                    Type::Error => {
                        collection_error = true;
                        Type::Error
                    }
                    other => {
                        let found = self.tn(&other);
                        self.error(
                            format!("`for` loop expects a List or an Int range, found `{found}`"),
                            list_expr.span,
                        );
                        collection_error = true;
                        Type::Error
                    }
                };
                self.scopes.push(HashMap::new());
                self.group_scopes.push(HashMap::new());
                let var_id = self.declare_binding(&var.name, elem.clone(), false, var.span);
                self.loop_depth += 1;
                let body_typed = self.check_block(body, Some(&Type::Unit));
                self.loop_depth -= 1;
                self.scopes.pop();
                self.group_scopes.pop();
                if collection_error {
                    return self.err_expr(span);
                }
                if diverges {
                    return TypedExpr {
                        kind: ExprKind::Block {
                            stmts: vec![TypedStmt::Expr(list_typed)],
                            tail: None,
                        },
                        ty: Type::Never,
                        span,
                    };
                }
                let list_ty = Type::List(Box::new(elem.clone()));
                let list_id = self.add_hidden_local("__veyr_for_list", list_ty.clone(), false);
                let idx_id = self.add_hidden_local("__veyr_for_index", Type::Int, true);
                let end_id = self.add_hidden_local("__veyr_for_end", Type::Int, false);
                let len_expr = TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ListLen),
                        args: vec![mk_local_expr(list_id, list_ty.clone(), span)],
                    },
                    ty: Type::Int,
                    span,
                };
                let get_expr = TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ListGet),
                        args: vec![
                            mk_local_expr(list_id, list_ty, span),
                            mk_local_expr(idx_id, Type::Int, span),
                        ],
                    },
                    ty: elem,
                    span,
                };
                let stmts = vec![
                    TypedStmt::Let {
                        local: list_id,
                        init: list_typed,
                    },
                    TypedStmt::Let {
                        local: idx_id,
                        init: mk_int_expr(0, span),
                    },
                    TypedStmt::Let {
                        local: end_id,
                        init: len_expr,
                    },
                    TypedStmt::Expr(TypedExpr {
                        kind: ExprKind::While {
                            cond: Box::new(TypedExpr {
                                kind: ExprKind::Binary {
                                    op: ast::BinOp::Lt,
                                    lhs: Box::new(mk_local_expr(idx_id, Type::Int, span)),
                                    rhs: Box::new(mk_local_expr(end_id, Type::Int, span)),
                                },
                                ty: Type::Bool,
                                span,
                            }),
                            body: Box::new(TypedExpr {
                                kind: ExprKind::Block {
                                    stmts: vec![
                                        TypedStmt::Let {
                                            local: var_id,
                                            init: get_expr,
                                        },
                                        mk_assign_stmt(idx_id, mk_add_one_expr(idx_id, span)),
                                        TypedStmt::Expr(body_typed),
                                    ],
                                    tail: None,
                                },
                                ty: Type::Unit,
                                span: body.span,
                            }),
                        },
                        ty: Type::Unit,
                        span,
                    }),
                ];
                TypedExpr {
                    kind: ExprKind::Block { stmts, tail: None },
                    ty: Type::Unit,
                    span,
                }
            }
        }
    }

    fn check_if(
        &mut self,
        cond: &Expr,
        then_branch: &Block,
        else_branch: Option<&Expr>,
        expected: Option<&Type>,
        span: Span,
    ) -> TypedExpr {
        let cond_typed = self.check_expr(cond, Some(&Type::Bool));
        match else_branch {
            Some(else_expr) => {
                let then_typed = self.check_block(then_branch, expected);
                let else_typed = self.check_expr(else_expr, expected);
                let ty = self.unify(&then_typed.ty, &else_typed.ty, span);
                TypedExpr {
                    kind: ExprKind::If {
                        cond: Box::new(cond_typed),
                        then_branch: Box::new(then_typed),
                        else_branch: Some(Box::new(else_typed)),
                    },
                    ty,
                    span,
                }
            }
            None => {
                let raw = self.check_block_inner(then_branch, None);
                if matches!(raw.ty, Type::Unit | Type::Never) {
                    let then_typed = self.coerce(raw, Some(&Type::Unit));
                    TypedExpr {
                        kind: ExprKind::If {
                            cond: Box::new(cond_typed),
                            then_branch: Box::new(then_typed),
                            else_branch: None,
                        },
                        ty: Type::Unit,
                        span,
                    }
                } else if raw.ty == Type::Error {
                    TypedExpr {
                        kind: ExprKind::If {
                            cond: Box::new(cond_typed),
                            then_branch: Box::new(raw),
                            else_branch: None,
                        },
                        ty: Type::Error,
                        span,
                    }
                } else {
                    let found = self.tn(&raw.ty);
                    self.error(
                        format!(
                            "`if` without `else` must produce `Unit`, but the `then` branch produces `{found}`"
                        ),
                        then_branch.span,
                    );
                    self.err_expr(span)
                }
            }
        }
    }

    fn check_binary(&mut self, op: ast::BinOp, lhs: &Expr, rhs: &Expr, span: Span) -> TypedExpr {
        let lhs_typed = self.check_expr(lhs, None);
        let rhs_typed = self.check_expr(rhs, None);
        let lt = lhs_typed.ty.clone();
        let rt = rhs_typed.ty.clone();
        let ty = self.binary_result(op, &lt, &rt, span);
        TypedExpr {
            kind: ExprKind::Binary {
                op,
                lhs: Box::new(lhs_typed),
                rhs: Box::new(rhs_typed),
            },
            ty,
            span,
        }
    }

    fn binary_result(
        &mut self,
        op: ast::BinOp,
        lt: &Type,
        rt: &Type,
        span: Span,
    ) -> Type {
        use ast::BinOp::*;
        if *lt == Type::Error || *rt == Type::Error {
            return Type::Error;
        }
        if *lt == Type::Never {
            return Type::Never;
        }
        if matches!(op, And | Or) && *rt == Type::Never {
            // `false && <diverge>` and `true || <diverge>` can complete
            // normally, so short-circuit operators always have type Bool
            // when their left operand is Bool.
            return Type::Bool;
        }
        if *rt == Type::Never {
            return Type::Never;
        }
        let bad = |this: &mut Self| {
            let l = this.tn(lt);
            let r = this.tn(rt);
            this.error(
                format!(
                    "operator `{}` cannot be applied to `{l}` and `{r}`",
                    op.symbol()
                ),
                span,
            );
            Type::Error
        };
        match op {
            Add => match (lt, rt) {
                (Type::Int, Type::Int) => Type::Int,
                (Type::Float, Type::Float) => Type::Float,
                (Type::String, Type::String) => Type::String,
                _ => bad(self),
            },
            Sub | Mul | Div => match (lt, rt) {
                (Type::Int, Type::Int) => Type::Int,
                (Type::Float, Type::Float) => Type::Float,
                _ => bad(self),
            },
            Rem => match (lt, rt) {
                (Type::Int, Type::Int) => Type::Int,
                _ => {
                    let l = self.tn(lt);
                    let r = self.tn(rt);
                    self.error(
                        format!(
                            "operator `%` cannot be applied to `{l}` and `{r}` (remainder is only defined for `Int`)"
                        ),
                        span,
                    );
                    Type::Error
                }
            },
            Eq | Ne => {
                let comparable = matches!(
                    lt,
                    Type::Int | Type::Float | Type::Bool | Type::String | Type::Unit
                ) && lt == rt;
                if comparable {
                    Type::Bool
                } else if lt == rt {
                    let name = self.tn(lt);
                    self.error(
                        format!(
                            "values of type `{name}` cannot be compared with `{}`",
                            op.symbol()
                        ),
                        span,
                    );
                    Type::Error
                } else {
                    let l = self.tn(lt);
                    let r = self.tn(rt);
                    self.error(
                        format!(
                            "cannot compare `{l}` and `{r}` with `{}`",
                            op.symbol()
                        ),
                        span,
                    );
                    Type::Error
                }
            }
            Lt | Le | Gt | Ge => match (lt, rt) {
                (Type::Int, Type::Int) | (Type::Float, Type::Float) => Type::Bool,
                _ => bad(self),
            },
            And | Or => match (lt, rt) {
                (Type::Bool, Type::Bool) => Type::Bool,
                _ => bad(self),
            },
        }
    }

    fn check_call(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        span: Span,
        expected: Option<&Type>,
    ) -> TypedExpr {
        match &callee.kind {
            AExprKind::Ident(name) => {
                if self.struct_ids.contains_key(name) {
                    return self.check_struct_init_positional(name, callee.span, args, span);
                }
                if self.enum_ids.contains_key(name) {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.diags.push(
                        Diagnostic::error(
                            format!("`{name}` is an enum and cannot be called"),
                            callee.span,
                        )
                        .with_note(format!(
                            "construct a variant with `{name}.Variant(...)`"
                        )),
                    );
                    return self.err_expr(span);
                }
                self.check_named_call(name, args, span, expected)
            }
            AExprKind::Field { base, field } => {
                if let AExprKind::Ident(enum_name) = &base.kind {
                    if self.enum_ids.contains_key(enum_name) {
                        return self.check_variant_call(
                            enum_name,
                            &field.name,
                            args,
                            span,
                        );
                    }
                }
                self.check_method_call(base, field, args, span, expected)
            }
            _ => {
                for arg in args {
                    let _ = self.check_expr(arg, None);
                }
                self.error(
                    "expression is not callable; only functions, methods, structs, and enum variants can be called",
                    callee.span,
                );
                self.err_expr(span)
            }
        }
    }

    fn check_struct_init_positional(
        &mut self,
        name: &str,
        name_span: Span,
        args: &[Expr],
        span: Span,
    ) -> TypedExpr {
        let Some(&sid) = self.struct_ids.get(name) else {
            for arg in args {
                let _ = self.check_expr(arg, None);
            }
            self.error(format!("unknown struct `{name}`"), name_span);
            return self.err_expr(span);
        };
        let field_infos = self.structs[sid].fields.clone();
        if args.len() != field_infos.len() {
            for arg in args {
                let _ = self.check_expr(arg, None);
            }
            self.error(
                format!(
                    "struct `{}` expects {} field{}, found {} argument{}; construct it as `{}(...)` in field order or `{} {{ ... }}` by name",
                    name,
                    field_infos.len(),
                    if field_infos.len() == 1 { "" } else { "s" },
                    args.len(),
                    if args.len() == 1 { "" } else { "s" },
                    name,
                    name
                ),
                span,
            );
            return self.err_expr(span);
        }
        let mut typed_fields = Vec::new();
        for (idx, (arg, field)) in args.iter().zip(field_infos.iter()).enumerate() {
            let typed = self.check_expr(arg, Some(&field.ty));
            typed_fields.push((idx, typed));
        }
        TypedExpr {
            kind: ExprKind::StructInit {
                struct_id: sid,
                fields: typed_fields,
            },
            ty: Type::Struct(sid),
            span,
        }
    }

    fn check_method_call(
        &mut self,
        receiver: &Expr,
        method: &ast::Ident,
        args: &[Expr],
        span: Span,
        expected: Option<&Type>,
    ) -> TypedExpr {
        let alias = match method.name.as_str() {
            "get" if !self.func_ids.contains_key("get") => Some("list_get"),
            "set" if !self.func_ids.contains_key("set") => Some("list_set"),
            "pop" if !self.func_ids.contains_key("pop") => Some("list_pop"),
            _ => None,
        };
        let resolved = alias.unwrap_or(method.name.as_str());
        if !is_builtin(resolved) && !self.func_ids.contains_key(resolved) {
            let receiver_typed = self.check_expr(receiver, None);
            for arg in args {
                let _ = self.check_expr(arg, None);
            }
            let found = self.tn(&receiver_typed.ty);
            self.error(
                format!(
                    "undefined method `{}` on type `{found}`; there is no function or builtin named `{resolved}`",
                    method.name
                ),
                span,
            );
            return self.err_expr(span);
        }
        let mut all = Vec::with_capacity(args.len() + 1);
        all.push(receiver.clone());
        all.extend_from_slice(args);
        self.check_named_call(resolved, &all, span, expected)
    }

    fn check_named_call(
        &mut self,
        name: &str,
        args: &[Expr],
        span: Span,
        expected: Option<&Type>,
    ) -> TypedExpr {
        match name {
            "print" | "println" => {
                let newline = name == "println";
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`{name}` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], None);
                if !matches!(
                    arg.ty,
                    Type::Int | Type::Float | Type::Bool | Type::String | Type::Never | Type::Error
                ) {
                    let found = self.tn(&arg.ty);
                    self.error(
                        format!("`{name}` cannot print values of type `{found}`"),
                        args[0].span,
                    );
                    return self.err_expr(span);
                }
                let ty = if arg.ty == Type::Never {
                    Type::Never
                } else {
                    Type::Unit
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::Print { newline }),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "len" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`len` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], None);
                let (builtin, ty) = match &arg.ty {
                    Type::String => (Builtin::Len, Type::Int),
                    Type::List(_) => (Builtin::ListLen, Type::Int),
                    Type::Error => return self.err_expr(span),
                    Type::Never => (Builtin::Len, Type::Never),
                    other => {
                        let found = self.tn(other);
                        self.error(
                            format!("`len` expects a String or List, found `{found}`"),
                            args[0].span,
                        );
                        return self.err_expr(span);
                    }
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(builtin),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "to_string" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`to_string` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], None);
                if !matches!(
                    arg.ty,
                    Type::Int | Type::Float | Type::Bool | Type::String | Type::Never | Type::Error
                ) {
                    let found = self.tn(&arg.ty);
                    self.error(
                        format!("`to_string` does not support values of type `{found}`"),
                        args[0].span,
                    );
                    return self.err_expr(span);
                }
                let ty = if arg.ty == Type::Never {
                    Type::Never
                } else {
                    Type::String
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ToString),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "to_float" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`to_float` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], Some(&Type::Int));
                let ty = match arg.ty {
                    Type::Error => return self.err_expr(span),
                    Type::Never => Type::Never,
                    _ => Type::Float,
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ToFloat),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "__veyr_f64_from_bits" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`__veyr_f64_from_bits` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], Some(&Type::Int));
                let ty = match arg.ty {
                    Type::Error => return self.err_expr(span),
                    Type::Never => Type::Never,
                    _ => Type::Float,
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::F64FromBits),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "__veyr_f64_bits" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`__veyr_f64_bits` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], Some(&Type::Float));
                let ty = match arg.ty {
                    Type::Error => return self.err_expr(span),
                    Type::Never => Type::Never,
                    _ => Type::Int,
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::F64Bits),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "panic" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`panic` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], Some(&Type::String));
                let ty = if arg.ty == Type::Error {
                    Type::Error
                } else {
                    Type::Never
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::Panic),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "assert" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`assert` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], Some(&Type::Bool));
                let ty = if arg.ty == Type::Error {
                    Type::Error
                } else {
                    Type::Unit
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::Assert),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "read_file" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`read_file` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], Some(&Type::String));
                let ty = match arg.ty {
                    Type::Error => return self.err_expr(span),
                    Type::Never => Type::Never,
                    _ => Type::String,
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ReadFile),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "write_file" => {
                if args.len() != 2 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`write_file` expects 2 arguments, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let path = self.check_expr(&args[0], Some(&Type::String));
                let contents = self.check_expr(&args[1], Some(&Type::String));
                let ty = if path.ty == Type::Error || contents.ty == Type::Error {
                    return self.err_expr(span);
                } else if path.ty == Type::Never || contents.ty == Type::Never {
                    Type::Never
                } else {
                    Type::Unit
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::WriteFile),
                        args: vec![path, contents],
                    },
                    ty,
                    span,
                }
            }
            "arg_count" => {
                if !args.is_empty() {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`arg_count` expects 0 arguments, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ArgCount),
                        args: Vec::new(),
                    },
                    ty: Type::Int,
                    span,
                }
            }
            "arg" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`arg` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], Some(&Type::Int));
                let ty = match arg.ty {
                    Type::Error => return self.err_expr(span),
                    Type::Never => Type::Never,
                    _ => Type::String,
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::Arg),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "byte_at" => {
                if args.len() != 2 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`byte_at` expects 2 arguments, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let s_arg = self.check_expr(&args[0], Some(&Type::String));
                let index = self.check_expr(&args[1], Some(&Type::Int));
                let ty = if s_arg.ty == Type::Error || index.ty == Type::Error {
                    return self.err_expr(span);
                } else if s_arg.ty == Type::Never || index.ty == Type::Never {
                    Type::Never
                } else {
                    Type::Int
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ByteAt),
                        args: vec![s_arg, index],
                    },
                    ty,
                    span,
                }
            }
            "slice" => {
                if args.len() != 3 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`slice` expects 3 arguments, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let s_arg = self.check_expr(&args[0], Some(&Type::String));
                let start = self.check_expr(&args[1], Some(&Type::Int));
                let end = self.check_expr(&args[2], Some(&Type::Int));
                let ty = if s_arg.ty == Type::Error || start.ty == Type::Error || end.ty == Type::Error {
                    return self.err_expr(span);
                } else if s_arg.ty == Type::Never || start.ty == Type::Never || end.ty == Type::Never {
                    Type::Never
                } else {
                    Type::String
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::Slice),
                        args: vec![s_arg, start, end],
                    },
                    ty,
                    span,
                }
            }
            "byte_to_string" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!(
                            "`byte_to_string` expects 1 argument, found {}",
                            args.len()
                        ),
                        span,
                    );
                    return self.err_expr(span);
                }
                let arg = self.check_expr(&args[0], Some(&Type::Int));
                let ty = match arg.ty {
                    Type::Error => return self.err_expr(span),
                    Type::Never => Type::Never,
                    _ => Type::String,
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ByteToString),
                        args: vec![arg],
                    },
                    ty,
                    span,
                }
            }
            "list" => {
                if !args.is_empty() {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`list` expects 0 arguments, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                match expected {
                    Some(Type::List(elem)) => TypedExpr {
                        kind: ExprKind::Call {
                            target: CallTarget::Builtin(Builtin::ListNew),
                            args: Vec::new(),
                        },
                        ty: Type::List(elem.clone()),
                        span,
                    },
                    _ => {
                        self.error(
                            "cannot infer the element type of `list()`; add a type annotation like `let xs: List<Int> = list();`",
                            span,
                        );
                        self.err_expr(span)
                    }
                }
            }
            "push" => {
                if args.len() != 2 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`push` expects 2 arguments, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let list = self.check_expr(&args[0], None);
                let elem = match &list.ty {
                    Type::List(elem) => (**elem).clone(),
                    Type::Error => {
                        let _ = self.check_expr(&args[1], None);
                        return self.err_expr(span);
                    }
                    other => {
                        let _ = self.check_expr(&args[1], None);
                        let found = self.tn(other);
                        self.error(
                            format!("`push` expects a List as its first argument, found `{found}`"),
                            args[0].span,
                        );
                        return self.err_expr(span);
                    }
                };
                let value = self.check_expr(&args[1], Some(&elem));
                let ty = if list.ty == Type::Never || value.ty == Type::Never {
                    Type::Never
                } else {
                    Type::Unit
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ListPush),
                        args: vec![list, value],
                    },
                    ty,
                    span,
                }
            }
            "list_get" | "list_pop" => {
                let wanted = if name == "list_get" { 2 } else { 1 };
                if args.len() != wanted {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`{name}` expects {wanted} argument(s), found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let list = self.check_expr(&args[0], None);
                let elem = match &list.ty {
                    Type::List(elem) => (**elem).clone(),
                    Type::Error => {
                        for arg in &args[1..] {
                            let _ = self.check_expr(arg, None);
                        }
                        return self.err_expr(span);
                    }
                    other => {
                        for arg in &args[1..] {
                            let _ = self.check_expr(arg, None);
                        }
                        let found = self.tn(other);
                        self.error(
                            format!(
                                "`{name}` expects a List as its first argument, found `{found}`"
                            ),
                            args[0].span,
                        );
                        return self.err_expr(span);
                    }
                };
                let mut call_args = vec![list];
                let mut diverges = call_args[0].ty == Type::Never;
                for arg in &args[1..] {
                    let index = self.check_expr(arg, Some(&Type::Int));
                    diverges = diverges || index.ty == Type::Never;
                    call_args.push(index);
                }
                let builtin = if name == "list_get" {
                    Builtin::ListGet
                } else {
                    Builtin::ListPop
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(builtin),
                        args: call_args,
                    },
                    ty: if diverges { Type::Never } else { elem },
                    span,
                }
            }
            "list_set" => {
                if args.len() != 3 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`list_set` expects 3 arguments, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let list = self.check_expr(&args[0], None);
                let elem = match &list.ty {
                    Type::List(elem) => (**elem).clone(),
                    Type::Error => {
                        let _ = self.check_expr(&args[1], None);
                        let _ = self.check_expr(&args[2], None);
                        return self.err_expr(span);
                    }
                    other => {
                        let _ = self.check_expr(&args[1], None);
                        let _ = self.check_expr(&args[2], None);
                        let found = self.tn(other);
                        self.error(
                            format!("`list_set` expects a List as its first argument, found `{found}`"),
                            args[0].span,
                        );
                        return self.err_expr(span);
                    }
                };
                let index = self.check_expr(&args[1], Some(&Type::Int));
                let value = self.check_expr(&args[2], Some(&elem));
                let ty = if list.ty == Type::Never
                    || index.ty == Type::Never
                    || value.ty == Type::Never
                {
                    Type::Never
                } else {
                    Type::Unit
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ListSet),
                        args: vec![list, index, value],
                    },
                    ty,
                    span,
                }
            }
            "join" => {
                if args.len() != 1 {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!("`join` expects 1 argument, found {}", args.len()),
                        span,
                    );
                    return self.err_expr(span);
                }
                let list = self.check_expr(
                    &args[0],
                    Some(&Type::List(Box::new(Type::String))),
                );
                let ty = match list.ty {
                    Type::Error => return self.err_expr(span),
                    Type::Never => Type::Never,
                    _ => Type::String,
                };
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Builtin(Builtin::ListJoin),
                        args: vec![list],
                    },
                    ty,
                    span,
                }
            }
            _ => {
                let Some(&fid) = self.func_ids.get(name) else {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    let mut diag =
                        Diagnostic::error(format!("undefined function `{name}`"), span);
                    if self.lookup(name).is_some() {
                        diag = diag.with_note(format!(
                            "`{name}` is a local variable; VEYR does not support calling variables yet"
                        ));
                    }
                    self.diags.push(diag);
                    return self.err_expr(span);
                };
                let params = self.sigs[fid].params.clone();
                let ret = self.sigs[fid].ret.clone();
                if args.len() != params.len() {
                    for arg in args {
                        let _ = self.check_expr(arg, None);
                    }
                    self.error(
                        format!(
                            "function `{name}` expects {} argument{}, found {}",
                            params.len(),
                            if params.len() == 1 { "" } else { "s" },
                            args.len()
                        ),
                        span,
                    );
                    return self.err_expr(span);
                }
                let mut typed_args = Vec::new();
                for (arg, param_ty) in args.iter().zip(params.iter()) {
                    typed_args.push(self.check_expr(arg, Some(param_ty)));
                }
                TypedExpr {
                    kind: ExprKind::Call {
                        target: CallTarget::Function(fid),
                        args: typed_args,
                    },
                    ty: ret,
                    span,
                }
            }
        }
    }

    fn check_enum_variant_value(&mut self, enum_name: &str, variant: &str, span: Span) -> TypedExpr {
        let Some(&eid) = self.enum_ids.get(enum_name) else {
            self.error(format!("unknown enum `{enum_name}`"), span);
            return self.err_expr(span);
        };
        let Some(vidx) = self.enums[eid]
            .variants
            .iter()
            .position(|v| v.name == variant)
        else {
            self.error(
                format!("enum `{enum_name}` has no variant `{variant}`"),
                span,
            );
            return self.err_expr(span);
        };
        let arity = self.enums[eid].variants[vidx].fields.len();
        if arity != 0 {
            self.error(
                format!(
                    "enum variant `{enum_name}.{variant}` expects {arity} field{}; construct it with `{enum_name}.{variant}(...)`",
                    if arity == 1 { "" } else { "s" }
                ),
                span,
            );
            return self.err_expr(span);
        }
        TypedExpr {
            kind: ExprKind::EnumInit {
                enum_id: eid,
                variant: vidx,
                args: Vec::new(),
            },
            ty: Type::Enum(eid),
            span,
        }
    }

    fn check_variant_call(
        &mut self,
        enum_name: &str,
        variant: &str,
        args: &[Expr],
        span: Span,
    ) -> TypedExpr {
        let Some(&eid) = self.enum_ids.get(enum_name) else {
            for arg in args {
                let _ = self.check_expr(arg, None);
            }
            self.error(format!("unknown enum `{enum_name}`"), span);
            return self.err_expr(span);
        };
        let Some(vidx) = self.enums[eid]
            .variants
            .iter()
            .position(|v| v.name == variant)
        else {
            for arg in args {
                let _ = self.check_expr(arg, None);
            }
            self.error(
                format!("enum `{enum_name}` has no variant `{variant}`"),
                span,
            );
            return self.err_expr(span);
        };
        let field_tys = self.enums[eid].variants[vidx].fields.clone();
        if args.len() != field_tys.len() {
            for arg in args {
                let _ = self.check_expr(arg, None);
            }
            self.error(
                format!(
                    "enum variant `{enum_name}.{variant}` expects {} argument{}, found {}",
                    field_tys.len(),
                    if field_tys.len() == 1 { "" } else { "s" },
                    args.len()
                ),
                span,
            );
            return self.err_expr(span);
        }
        let mut typed_args = Vec::new();
        for (arg, field_ty) in args.iter().zip(field_tys.iter()) {
            typed_args.push(self.check_expr(arg, Some(field_ty)));
        }
        TypedExpr {
            kind: ExprKind::EnumInit {
                enum_id: eid,
                variant: vidx,
                args: typed_args,
            },
            ty: Type::Enum(eid),
            span,
        }
    }

    fn check_struct_init(
        &mut self,
        name: &ast::Ident,
        fields: &[ast::FieldInit],
        span: Span,
    ) -> TypedExpr {
        let Some(&sid) = self.struct_ids.get(&name.name) else {
            let mut diag = Diagnostic::error(format!("unknown struct `{}`", name.name), name.span);
            if self.enum_ids.contains_key(&name.name) {
                diag = diag.with_note(format!(
                    "`{}` is an enum; construct a variant with `{}.Variant(...)`",
                    name.name, name.name
                ));
            }
            self.diags.push(diag);
            for field in fields {
                let _ = self.check_expr(&field.value, None);
            }
            return self.err_expr(span);
        };
        let field_infos = self.structs[sid].fields.clone();
        let mut provided: Vec<Option<&Expr>> = vec![None; field_infos.len()];
        for field in fields {
            match field_infos.iter().position(|f| f.name == field.name.name) {
                Some(idx) => {
                    if provided[idx].is_some() {
                        let _ = self.check_expr(&field.value, None);
                        self.error(
                            format!(
                                "field `{}` specified more than once in initializer for struct `{}`",
                                field.name.name, name.name
                            ),
                            field.name.span,
                        );
                    } else {
                        provided[idx] = Some(&field.value);
                    }
                }
                None => {
                    let _ = self.check_expr(&field.value, None);
                    self.error(
                        format!(
                            "struct `{}` has no field `{}`",
                            name.name, field.name.name
                        ),
                        field.name.span,
                    );
                }
            }
        }
        let mut typed_fields = Vec::new();
        for (idx, field) in field_infos.iter().enumerate() {
            match provided[idx] {
                Some(expr) => {
                    let typed = self.check_expr(expr, Some(&field.ty));
                    typed_fields.push((idx, typed));
                }
                None => {
                    self.error(
                        format!(
                            "missing field `{}` in initializer for struct `{}`",
                            field.name, name.name
                        ),
                        span,
                    );
                }
            }
        }
        TypedExpr {
            kind: ExprKind::StructInit {
                struct_id: sid,
                fields: typed_fields,
            },
            ty: Type::Struct(sid),
            span,
        }
    }

    fn check_match(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        expected: Option<&Type>,
        span: Span,
    ) -> TypedExpr {
        let diags_before = self.diags.len();
        let scrutinee_typed = self.check_expr(scrutinee, None);
        let scrut_ty = scrutinee_typed.ty.clone();
        let mut typed_arms: Vec<TypedArm> = Vec::new();
        let mut result_ty: Option<Type> = None;

        for arm in arms {
            self.scopes.push(HashMap::new());
            self.group_scopes.push(HashMap::new());
            let pattern = self.check_pattern(&arm.pattern, &scrut_ty);
            let guard = arm.guard.as_ref().map(|g| self.check_expr(g, Some(&Type::Bool)));
            let body = self.check_expr(&arm.body, expected);
            let body_ty = body.ty.clone();
            self.scopes.pop();
            self.group_scopes.pop();

            result_ty = Some(match result_ty {
                None => body_ty,
                Some(prev) => self.unify(&prev, &body_ty, arm.body.span),
            });
            typed_arms.push(TypedArm {
                pattern,
                guard,
                body,
                span: arm.span,
            });
        }

        let ty = match result_ty {
            Some(t) => t,
            None => expected.cloned().unwrap_or(Type::Never),
        };

        // Exhaustiveness is only meaningful once the match is well typed.
        if self.diags.len() == diags_before && scrut_ty != Type::Error && scrut_ty != Type::Never {
            let unguarded: Vec<&TypedPattern> = typed_arms
                .iter()
                .filter(|a| a.guard.is_none())
                .map(|a| &a.pattern)
                .collect();
            if !is_exhaustive(&scrut_ty, &unguarded, self.structs, self.enums) {
                let mut diag = Diagnostic::error(
                    "non-exhaustive pattern match: not all possible values are covered",
                    span,
                );
                let mut note = "add a wildcard `_` arm or cover every possible value".to_string();
                if let Type::Enum(eid) = &scrut_ty {
                    let missing = missing_variants(*eid, &unguarded, self.enums);
                    if !missing.is_empty() {
                        note = format!(
                            "missing variant{}: {}; add the missing arm(s) or a wildcard `_` arm",
                            if missing.len() == 1 { "" } else { "s" },
                            missing.join(", ")
                        );
                    }
                } else if scrut_ty == Type::Bool {
                    let covered: HashSet<bool> = unguarded
                        .iter()
                        .filter_map(|p| match p.kind {
                            PatternKind::Bool(b) => Some(b),
                            _ => None,
                        })
                        .collect();
                    let mut missing = Vec::new();
                    if !covered.contains(&true) {
                        missing.push("`true`");
                    }
                    if !covered.contains(&false) {
                        missing.push("`false`");
                    }
                    if !missing.is_empty() && !unguarded.iter().any(|p| is_irrefutable(p, self.enums)) {
                        note = format!(
                            "missing {}; add the missing arm(s) or a wildcard `_` arm",
                            missing.join(" and ")
                        );
                    }
                }
                diag = diag.with_note(note);
                self.diags.push(diag);
            }
        }

        TypedExpr {
            kind: ExprKind::Match {
                scrutinee: Box::new(scrutinee_typed),
                arms: typed_arms,
            },
            ty,
            span,
        }
    }

    fn mismatch_pattern(&mut self, expected: &Type, found: &Type, span: Span) {
        if expected.is_never_or_error() || *found == Type::Error || expected == found {
            return;
        }
        let wanted = self.tn(expected);
        let actual = self.tn(found);
        self.error(
            format!("mismatched pattern: expected `{wanted}`, found `{actual}`"),
            span,
        );
    }

    fn check_pattern(&mut self, pattern: &Pattern, expected: &Type) -> TypedPattern {
        let span = pattern.span;
        match &pattern.kind {
            APatternKind::Wildcard => TypedPattern {
                kind: PatternKind::Wildcard,
                ty: expected.clone(),
                span,
            },
            APatternKind::Binding(name) => {
                if self.scopes.last().is_some_and(|s| s.contains_key(name)) {
                    self.error(
                        format!("identifier `{name}` is bound more than once in this pattern"),
                        span,
                    );
                }
                let local = self.declare_binding(name, expected.clone(), false, span);
                TypedPattern {
                    kind: PatternKind::Binding(local),
                    ty: expected.clone(),
                    span,
                }
            }
            APatternKind::Int(n) => {
                self.mismatch_pattern(expected, &Type::Int, span);
                TypedPattern {
                    kind: PatternKind::Int(*n),
                    ty: Type::Int,
                    span,
                }
            }
            APatternKind::Float(f) => {
                self.mismatch_pattern(expected, &Type::Float, span);
                TypedPattern {
                    kind: PatternKind::Float(*f),
                    ty: Type::Float,
                    span,
                }
            }
            APatternKind::Bool(b) => {
                self.mismatch_pattern(expected, &Type::Bool, span);
                TypedPattern {
                    kind: PatternKind::Bool(*b),
                    ty: Type::Bool,
                    span,
                }
            }
            APatternKind::String(s) => {
                self.mismatch_pattern(expected, &Type::String, span);
                TypedPattern {
                    kind: PatternKind::String(s.clone()),
                    ty: Type::String,
                    span,
                }
            }
            APatternKind::Unit => {
                self.mismatch_pattern(expected, &Type::Unit, span);
                TypedPattern {
                    kind: PatternKind::Unit,
                    ty: Type::Unit,
                    span,
                }
            }
            APatternKind::Enum {
                enum_name,
                variant,
                fields,
            } => {
                let Some(&eid) = self.enum_ids.get(enum_name) else {
                    self.error(format!("unknown enum `{enum_name}` in pattern"), span);
                    for field in fields {
                        let _ = self.check_pattern(field, &Type::Error);
                    }
                    return TypedPattern {
                        kind: PatternKind::Error,
                        ty: Type::Error,
                        span,
                    };
                };
                self.mismatch_pattern(expected, &Type::Enum(eid), span);
                let Some(vidx) = self.enums[eid]
                    .variants
                    .iter()
                    .position(|v| v.name == *variant)
                else {
                    self.error(
                        format!("enum `{enum_name}` has no variant `{variant}`"),
                        span,
                    );
                    for field in fields {
                        let _ = self.check_pattern(field, &Type::Error);
                    }
                    return TypedPattern {
                        kind: PatternKind::Error,
                        ty: Type::Error,
                        span,
                    };
                };
                let field_tys = self.enums[eid].variants[vidx].fields.clone();
                if fields.len() != field_tys.len() {
                    self.error(
                        format!(
                            "enum variant `{enum_name}.{variant}` has {} field{}, but the pattern has {}",
                            field_tys.len(),
                            if field_tys.len() == 1 { "" } else { "s" },
                            fields.len()
                        ),
                        span,
                    );
                }
                let mut typed_fields = Vec::new();
                for (i, field) in fields.iter().enumerate() {
                    let fty = field_tys.get(i).cloned().unwrap_or(Type::Error);
                    typed_fields.push(self.check_pattern(field, &fty));
                }
                TypedPattern {
                    kind: PatternKind::Enum {
                        enum_id: eid,
                        variant: vidx,
                        fields: typed_fields,
                    },
                    ty: Type::Enum(eid),
                    span,
                }
            }
            APatternKind::Struct { name, fields } => {
                let Some(&sid) = self.struct_ids.get(name) else {
                    self.error(format!("unknown struct `{name}` in pattern"), span);
                    for field in fields {
                        let _ = self.check_pattern(&field.pattern, &Type::Error);
                    }
                    return TypedPattern {
                        kind: PatternKind::Error,
                        ty: Type::Error,
                        span,
                    };
                };
                self.mismatch_pattern(expected, &Type::Struct(sid), span);
                let field_infos = self.structs[sid].fields.clone();
                let mut provided: Vec<Option<&Pattern>> = vec![None; field_infos.len()];
                for field in fields {
                    match field_infos.iter().position(|f| f.name == field.name.name) {
                        Some(idx) => {
                            if provided[idx].is_some() {
                                self.error(
                                    format!(
                                        "field `{}` bound more than once in pattern for struct `{name}`",
                                        field.name.name
                                    ),
                                    field.name.span,
                                );
                            } else {
                                provided[idx] = Some(&field.pattern);
                            }
                        }
                        None => {
                            self.error(
                                format!("struct `{name}` has no field `{}`", field.name.name),
                                field.name.span,
                            );
                            let _ = self.check_pattern(&field.pattern, &Type::Error);
                        }
                    }
                }
                let mut typed_fields = Vec::new();
                for (idx, field) in field_infos.iter().enumerate() {
                    match provided[idx] {
                        Some(pat) => typed_fields.push(self.check_pattern(pat, &field.ty)),
                        None => {
                            self.error(
                                format!(
                                    "pattern for struct `{name}` is missing field `{}`",
                                    field.name
                                ),
                                span,
                            );
                            typed_fields.push(TypedPattern {
                                kind: PatternKind::Error,
                                ty: Type::Error,
                                span,
                            });
                        }
                    }
                }
                TypedPattern {
                    kind: PatternKind::Struct {
                        struct_id: sid,
                        fields: typed_fields,
                    },
                    ty: Type::Struct(sid),
                    span,
                }
            }
        }
    }
}

fn is_irrefutable(pattern: &TypedPattern, enums: &[EnumInfo]) -> bool {
    match &pattern.kind {
        PatternKind::Wildcard | PatternKind::Binding(_) => true,
        PatternKind::Unit => true,
        PatternKind::Struct { fields, .. } => {
            fields.iter().all(|p| is_irrefutable(p, enums))
        }
        PatternKind::Enum {
            enum_id, fields, ..
        } => {
            enums
                .get(*enum_id)
                .is_some_and(|e| e.variants.len() == 1)
                && fields.iter().all(|p| is_irrefutable(p, enums))
        }
        _ => false,
    }
}

fn missing_variants(eid: EnumId, patterns: &[&TypedPattern], enums: &[EnumInfo]) -> Vec<String> {
    let Some(info) = enums.get(eid) else {
        return Vec::new();
    };
    if patterns.iter().any(|p| is_irrefutable(p, enums)) {
        return Vec::new();
    }
    let mut covered = HashSet::new();
    for pat in patterns {
        if let PatternKind::Enum {
            enum_id,
            variant,
            fields,
        } = &pat.kind
        {
            if *enum_id == eid && fields.iter().all(|p| is_irrefutable(p, enums)) {
                covered.insert(*variant);
            }
        }
    }
    info.variants
        .iter()
        .enumerate()
        .filter(|(i, _)| !covered.contains(i))
        .map(|(_, v)| format!("`{}.{}`", info.name, v.name))
        .collect()
}

// ---------------------------------------------------------------------------
// Exhaustiveness checking (pattern-matrix usefulness algorithm)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum CovPat {
    Wild,
    Bool(bool),
    Unit,
    Int(i64),
    Float(u64),
    String(String),
    Struct(StructId, Vec<CovPat>),
    Variant(EnumId, usize, Vec<CovPat>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Ctor {
    Bool(bool),
    Unit,
    Struct(StructId),
    Variant(EnumId, usize),
}

fn to_cov(pattern: &TypedPattern) -> CovPat {
    match &pattern.kind {
        PatternKind::Wildcard | PatternKind::Binding(_) | PatternKind::Error => CovPat::Wild,
        PatternKind::Int(n) => CovPat::Int(*n),
        PatternKind::Float(f) => CovPat::Float(f.to_bits()),
        PatternKind::String(s) => CovPat::String(s.clone()),
        PatternKind::Bool(b) => CovPat::Bool(*b),
        PatternKind::Unit => CovPat::Unit,
        PatternKind::Struct { struct_id, fields } => {
            CovPat::Struct(*struct_id, fields.iter().map(to_cov).collect())
        }
        PatternKind::Enum {
            enum_id,
            variant,
            fields,
        } => CovPat::Variant(*enum_id, *variant, fields.iter().map(to_cov).collect()),
    }
}

fn finite_ctors(
    ty: &Type,
    structs: &[StructInfo],
    enums: &[EnumInfo],
) -> Option<Vec<(Ctor, Vec<Type>)>> {
    match ty {
        Type::Bool => Some(vec![
            (Ctor::Bool(true), Vec::new()),
            (Ctor::Bool(false), Vec::new()),
        ]),
        Type::Unit => Some(vec![(Ctor::Unit, Vec::new())]),
        Type::Struct(id) => structs.get(*id).map(|s| {
            vec![(
                Ctor::Struct(*id),
                s.fields.iter().map(|f| f.ty.clone()).collect(),
            )]
        }),
        Type::Enum(id) => enums.get(*id).map(|e| {
            e.variants
                .iter()
                .enumerate()
                .map(|(vi, v)| (Ctor::Variant(*id, vi), v.fields.clone()))
                .collect()
        }),
        _ => None,
    }
}

fn ctor_arg_types(
    ctor: &Ctor,
    structs: &[StructInfo],
    enums: &[EnumInfo],
) -> Vec<Type> {
    match ctor {
        Ctor::Bool(_) | Ctor::Unit => Vec::new(),
        Ctor::Struct(id) => structs
            .get(*id)
            .map(|s| s.fields.iter().map(|f| f.ty.clone()).collect())
            .unwrap_or_default(),
        Ctor::Variant(eid, vidx) => enums
            .get(*eid)
            .and_then(|e| e.variants.get(*vidx))
            .map(|v| v.fields.clone())
            .unwrap_or_default(),
    }
}

fn pad_args(mut args: Vec<CovPat>, arity: usize) -> Vec<CovPat> {
    args.resize(arity, CovPat::Wild);
    args
}

fn specialize_ctor(matrix: &[Vec<CovPat>], ctor: &Ctor, arity: usize) -> Vec<Vec<CovPat>> {
    let mut out = Vec::new();
    for row in matrix {
        let Some(head) = row.first() else {
            continue;
        };
        match head {
            CovPat::Wild => {
                let mut new_row = vec![CovPat::Wild; arity];
                new_row.extend_from_slice(&row[1..]);
                out.push(new_row);
            }
            CovPat::Bool(b) => {
                if let Ctor::Bool(cb) = ctor {
                    if b == cb {
                        out.push(row[1..].to_vec());
                    }
                }
            }
            CovPat::Unit => {
                if matches!(ctor, Ctor::Unit) {
                    out.push(row[1..].to_vec());
                }
            }
            CovPat::Struct(id, args) => {
                if let Ctor::Struct(cid) = ctor {
                    if id == cid {
                        let mut new_row = pad_args(args.clone(), arity);
                        new_row.extend_from_slice(&row[1..]);
                        out.push(new_row);
                    }
                }
            }
            CovPat::Variant(eid, vidx, args) => {
                if let Ctor::Variant(ceid, cvidx) = ctor {
                    if eid == ceid && vidx == cvidx {
                        let mut new_row = pad_args(args.clone(), arity);
                        new_row.extend_from_slice(&row[1..]);
                        out.push(new_row);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn specialize_literal(matrix: &[Vec<CovPat>], lit: &CovPat) -> Vec<Vec<CovPat>> {
    let mut out = Vec::new();
    for row in matrix {
        let Some(head) = row.first() else {
            continue;
        };
        let matches = match (head, lit) {
            (CovPat::Wild, _) => true,
            (CovPat::Int(a), CovPat::Int(b)) => a == b,
            (CovPat::Float(a), CovPat::Float(b)) => a == b,
            (CovPat::String(a), CovPat::String(b)) => a == b,
            _ => false,
        };
        if matches {
            out.push(row[1..].to_vec());
        }
    }
    out
}

fn is_inhabited(ty: &Type, structs: &[StructInfo], enums: &[EnumInfo]) -> bool {
    fn go(
        ty: &Type,
        structs: &[StructInfo],
        enums: &[EnumInfo],
        visiting: &mut Vec<(u8, usize)>,
    ) -> bool {
        match ty {
            Type::Int | Type::Float | Type::Bool | Type::String | Type::Unit => true,
            Type::List(_) => true,
            Type::Error | Type::Never => false,
            Type::Struct(id) => {
                let key = (0u8, *id);
                if visiting.contains(&key) {
                    return false;
                }
                let Some(info) = structs.get(*id) else {
                    return false;
                };
                visiting.push(key);
                let ok = info
                    .fields
                    .iter()
                    .all(|f| go(&f.ty, structs, enums, visiting));
                visiting.pop();
                ok
            }
            Type::Enum(id) => {
                let key = (1u8, *id);
                if visiting.contains(&key) {
                    return false;
                }
                let Some(info) = enums.get(*id) else {
                    return false;
                };
                visiting.push(key);
                let ok = info.variants.iter().any(|v| {
                    v.fields
                        .iter()
                        .all(|f| go(f, structs, enums, visiting))
                });
                visiting.pop();
                ok
            }
        }
    }
    go(ty, structs, enums, &mut Vec::new())
}

fn useful(
    matrix: &[Vec<CovPat>],
    row: &[CovPat],
    types: &[Type],
    structs: &[StructInfo],
    enums: &[EnumInfo],
) -> bool {
    if row.is_empty() {
        return matrix.is_empty();
    }
    if !is_inhabited(&types[0], structs, enums) {
        return false;
    }
    if matrix.is_empty() {
        // With no rows, any satisfiable query is useful as long as every
        // remaining column type has at least one value.
        return types.iter().all(|t| is_inhabited(t, structs, enums));
    }
    // If every row leaves the first column unconstrained, coverage does not
    // depend on that column. Dropping it also ensures termination for
    // recursive algebraic data types.
    if matrix
        .iter()
        .all(|r| matches!(r.first(), Some(CovPat::Wild)))
    {
        let new_matrix: Vec<Vec<CovPat>> = matrix.iter().map(|r| r[1..].to_vec()).collect();
        return useful(&new_matrix, &row[1..], &types[1..], structs, enums);
    }
    let ty = &types[0];
    let rest_types = &types[1..];
    match &row[0] {
        CovPat::Wild => {
            if let Some(ctors) = finite_ctors(ty, structs, enums) {
                for (ctor, arg_tys) in ctors {
                    let arity = arg_tys.len();
                    let spec_matrix = specialize_ctor(matrix, &ctor, arity);
                    let mut spec_row = vec![CovPat::Wild; arity];
                    spec_row.extend_from_slice(&row[1..]);
                    let mut spec_types = arg_tys;
                    spec_types.extend_from_slice(rest_types);
                    if useful(&spec_matrix, &spec_row, &spec_types, structs, enums) {
                        return true;
                    }
                }
                false
            } else {
                let default_matrix: Vec<Vec<CovPat>> = matrix
                    .iter()
                    .filter(|r| matches!(r.first(), Some(CovPat::Wild)))
                    .map(|r| r[1..].to_vec())
                    .collect();
                useful(&default_matrix, &row[1..], rest_types, structs, enums)
            }
        }
        CovPat::Bool(b) => {
            let ctor = Ctor::Bool(*b);
            let spec_matrix = specialize_ctor(matrix, &ctor, 0);
            useful(&spec_matrix, &row[1..], rest_types, structs, enums)
        }
        CovPat::Unit => {
            let spec_matrix = specialize_ctor(matrix, &Ctor::Unit, 0);
            useful(&spec_matrix, &row[1..], rest_types, structs, enums)
        }
        CovPat::Struct(id, args) => {
            let ctor = Ctor::Struct(*id);
            let arg_tys = ctor_arg_types(&ctor, structs, enums);
            let arity = args.len().max(arg_tys.len());
            let spec_matrix = specialize_ctor(matrix, &ctor, arity);
            let mut spec_row = pad_args(args.clone(), arity);
            spec_row.extend_from_slice(&row[1..]);
            let mut spec_types = arg_tys;
            spec_types.resize(arity, Type::Error);
            spec_types.extend_from_slice(rest_types);
            useful(&spec_matrix, &spec_row, &spec_types, structs, enums)
        }
        CovPat::Variant(eid, vidx, args) => {
            let ctor = Ctor::Variant(*eid, *vidx);
            let arg_tys = ctor_arg_types(&ctor, structs, enums);
            let arity = args.len().max(arg_tys.len());
            let spec_matrix = specialize_ctor(matrix, &ctor, arity);
            let mut spec_row = pad_args(args.clone(), arity);
            spec_row.extend_from_slice(&row[1..]);
            let mut spec_types = arg_tys;
            spec_types.resize(arity, Type::Error);
            spec_types.extend_from_slice(rest_types);
            useful(&spec_matrix, &spec_row, &spec_types, structs, enums)
        }
        lit @ (CovPat::Int(_) | CovPat::Float(_) | CovPat::String(_)) => {
            let spec_matrix = specialize_literal(matrix, lit);
            useful(&spec_matrix, &row[1..], rest_types, structs, enums)
        }
    }
}

fn is_exhaustive(
    scrutinee_ty: &Type,
    unguarded: &[&TypedPattern],
    structs: &[StructInfo],
    enums: &[EnumInfo],
) -> bool {
    let matrix: Vec<Vec<CovPat>> = unguarded
        .iter()
        .map(|p| vec![to_cov(p)])
        .collect();
    let query = [CovPat::Wild];
    let types = [scrutinee_ty.clone()];
    !useful(&matrix, &query, &types, structs, enums)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;
    use crate::parser::parse;

    fn check_src(src: &str) -> Result<TypedProgram, Vec<Diagnostic>> {
        let (tokens, lex_errors) = lex(src);
        assert!(lex_errors.is_empty(), "{lex_errors:?}");
        let (program, parse_errors) = parse(tokens, src.len());
        assert!(parse_errors.is_empty(), "{parse_errors:?}");
        check(&program)
    }

    #[test]
    fn accepts_basic_program() {
        let src = r#"
enum Shape { Circle(Float), Rect(Float, Float), Empty }
fun area(s: Shape) -> Float {
    match s {
        Shape.Circle(r) => 3.14 * r * r,
        Shape.Rect(w, h) => w * h,
        Shape.Empty => 0.0,
    }
}
fun main() {
    let s = Shape.Circle(2.0);
    println(area(s));
}
"#;
        let result = check_src(src);
        assert!(result.is_ok(), "{:?}", result.err());
    }

    #[test]
    fn rejects_non_exhaustive_enum_match() {
        let src = r#"
enum Color { Red, Green, Blue }
fun main() {
    let c = Color.Red;
    let n = match c {
        Color.Red => 1,
        Color.Green => 2,
    };
    println(n);
}
"#;
        let errors = check_src(src).unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains("non-exhaustive")), "{errors:?}");
        assert!(errors.iter().any(|e| e.notes.iter().any(|n| n.contains("Color.Blue"))));
    }

    #[test]
    fn rejects_non_exhaustive_bool_without_wildcard() {
        let src = r#"
fun main() {
    let b = true;
    let n = match b { true => 1 };
    println(n);
}
"#;
        let errors = check_src(src).unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains("non-exhaustive")), "{errors:?}");
    }

    #[test]
    fn guards_do_not_count_for_exhaustiveness() {
        let src = r#"
fun main() {
    let n = match 3 {
        x if x > 2 => 1,
    };
    println(n);
}
"#;
        let errors = check_src(src).unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains("non-exhaustive")), "{errors:?}");
    }

    #[test]
    fn rejects_immutable_assignment_and_type_mismatch() {
        let src = r#"
fun main() {
    let x = 1;
    x = 2;
    let y: Bool = 3;
    println(y);
}
"#;
        let errors = check_src(src).unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains("immutable")), "{errors:?}");
        assert!(errors.iter().any(|e| e.message.contains("type mismatch")), "{errors:?}");
    }

    #[test]
    fn nested_bool_patterns_are_exhaustive() {
        let src = r#"
enum MaybeBool { Some(Bool), None }
fun main() {
    let x = MaybeBool.Some(true);
    let n = match x {
        MaybeBool.Some(true) => 1,
        MaybeBool.Some(false) => 2,
        MaybeBool.None => 3,
    };
    println(n);
}
"#;
        assert!(check_src(src).is_ok());
    }

    #[test]
    fn nested_bool_missing_case_is_rejected() {
        let src = r#"
enum MaybeBool { Some(Bool), None }
fun main() {
    let x = MaybeBool.Some(true);
    let n = match x {
        MaybeBool.Some(true) => 1,
        MaybeBool.None => 2,
    };
    println(n);
}
"#;
        let errors = check_src(src).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("non-exhaustive")),
            "{errors:?}"
        );
    }

    #[test]
    fn recursive_enum_exhaustiveness_terminates() {
        let src = r#"
enum Nat { Succ(Nat), Zero }
fun to_int(n: Nat) -> Int {
    match n {
        Nat.Succ(inner) => 1 + to_int(inner),
        Nat.Zero => 0,
    }
}
fun main() {
    println(to_int(Nat.Zero));
}
"#;
        assert!(check_src(src).is_ok());

        let missing = r#"
enum Nat { Succ(Nat), Zero }
fun to_int(n: Nat) -> Int {
    match n {
        Nat.Zero => 0,
    }
}
fun main() {
    println(to_int(Nat.Zero));
}
"#;
        let errors = check_src(missing).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("non-exhaustive")),
            "{errors:?}"
        );
    }

    #[test]
    fn empty_enum_match_is_exhaustive() {
        let src = r#"
enum Void {}
fun absurd(v: Void) -> Int {
    match v {}
}
fun main() {
    let x = 1;
    println(x);
}
"#;
        assert!(check_src(src).is_ok());
    }

    #[test]
    fn diverging_return_statements_typecheck() {
        let src = r#"
fun pick(a: Int, b: Int) -> Int {
    if a > b {
        return a;
    } else {
        return b;
    }
}
fun find(n: Int) -> Int {
    var i = 0;
    while i < n {
        i = i + 1;
        if i * i > 10 {
            return i;
        }
    }
    return -1;
}
fun main() {
    println(pick(1, 2));
    println(find(10));
}
"#;
        assert!(check_src(src).is_ok());
    }

    #[test]
    fn short_circuit_with_diverging_rhs_is_bool() {
        let src = r#"
fun main() {
    let a = false && panic("unused");
    let b = true || panic("unused");
    println(a);
    println(b);
}
"#;
        let program = check_src(src).expect("should typecheck");
        let main = program.functions.iter().find(|f| f.name == "main").unwrap();
        let a = main.locals.iter().find(|l| l.name == "a").unwrap();
        let b = main.locals.iter().find(|l| l.name == "b").unwrap();
        assert_eq!(a.ty, Type::Bool);
        assert_eq!(b.ty, Type::Bool);
    }

    #[test]
    fn int_match_requires_wildcard() {
        let src = r#"
fun main() {
    let n = match 5 {
        0 => 1,
        1 => 2,
    };
    println(n);
}
"#;
        let errors = check_src(src).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("non-exhaustive")),
            "{errors:?}"
        );
    }

    #[test]
    fn unit_parameters_and_duplicate_definitions_are_rejected() {
        let src = r#"
struct Point { x: Int, x: Int }
enum E { A, A }
fun f(u: Unit) -> Int { 1 }
fun g(a: Int, a: Int) { println(a); }
fun main() { println(f(())); println(g(1, 2)); }
"#;
        let errors = check_src(src).unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains("duplicate field")), "{errors:?}");
        assert!(errors.iter().any(|e| e.message.contains("duplicate variant")), "{errors:?}");
        assert!(errors.iter().any(|e| e.message.contains("Unit")), "{errors:?}");
        assert!(errors.iter().any(|e| e.message.contains("duplicate parameter")), "{errors:?}");
    }

    #[test]
    fn group_member_and_scope_errors_are_reported() {
        let src = r#"
group config {
    let limit = 10;
    var count = 0;
    let bad = ();
}
fun main() {
    println(config.limit);
    config.limit = 2;
    println(config.missing);
    {
        group inner { var v = 1; }
    }
    println(inner.v);
    println(nope.v);
}
"#;
        let errors = check_src(src).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("cannot have type `Unit`")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.message.contains("immutable group member `@config::limit`")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.message.contains("group `config` has no member `missing`; access members with `@config::member`")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.message.contains("undefined variable `inner`")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.message.contains("undefined variable `nope`")),
            "{errors:?}"
        );
    }

    #[test]
    fn groups_require_prior_declaration_in_global_initializers() {
        let src = r#"
group a { let x = b.y; }
group b { let y = 1; }
fun main() { println(a.x); }
"#;
        let errors = check_src(src).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("undefined variable `b`")),
            "{errors:?}"
        );
    }

    #[test]
    fn duplicate_group_members_and_names_are_rejected() {
        let src = r#"
fun help() {}
group help {}
group config {
    let x = 1;
    let x = 2;
}
fun main() { println(config.x); }
"#;
        let errors = check_src(src).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("conflicts with a function name")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.message.contains("duplicate member `x`")),
            "{errors:?}"
        );
    }

    #[test]
    fn groups_typecheck_with_inference_and_nested_blocks() {
        let src = r#"
struct Point { x: Int, y: Int }
enum Mood { Happy, Sad }
group base { let step = 2; }
group state {
    let name = "s";
    var score: Int = base.step * 5;
    var origin = Point { x: 1, y: 2 };
    var mood = Mood.Happy;
}
fun bump() {
    state.score = state.score + 1;
    state.origin = Point { x: 3, y: 4 };
    state.mood = Mood.Sad;
}
fun main() {
    bump();
    println(state.name);
    println(state.score);
    println(state.origin.x);
    println(match state.mood { Mood.Happy => 1, Mood.Sad => 0 });
    group local { var total = state.score; }
    local.total = local.total + 1;
    println(local.total);
}
"#;
        assert!(check_src(src).is_ok());
    }
    #[test]
    fn group_at_access_typechecks() {
        let src = r#"
struct Point { x: Int, y: Int }
enum Mood { Happy, Sad }
group base { let step = 2; }
group state {
    let name = "s";
    var score: Int = @base::step * 5;
    var origin = Point { x: 1, y: 2 };
    var mood = Mood.Happy;
}
fun main() {
    println(@state::name);
    @state::score = @state::score + 1;
    @state::origin.x = 3;
    println(@state::origin.x + @state::score);
    println(match @state::mood { Mood.Happy => 1, Mood.Sad => 0 });
}
"#;
        assert!(check_src(src).is_ok());
    }

    #[test]
    fn field_assignment_requires_mutable_root_and_typechecks() {
        let good = r#"
struct Point { x: Int, y: Int }
group g { var p = Point { x: 1, y: 2 }; }
fun main() {
    var p = Point { x: 1, y: 2 };
    p.x = 5;
    g.p.x = 7;
    group local { var q = Point { x: 3, y: 4 }; }
    local.q.y = 9;
}
"#;
        assert!(check_src(good).is_ok());

        let bad_type = r#"
struct Point { x: Int, y: Int }
fun main() {
    var p = Point { x: 1, y: 2 };
    p.x = "bad";
}
"#;
        let errors = check_src(bad_type).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("type mismatch")),
            "{errors:?}"
        );

        let immutable_local = r#"
struct Point { x: Int, y: Int }
fun main() {
    let p = Point { x: 1, y: 2 };
    p.x = 5;
}
"#;
        let errors = check_src(immutable_local).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("field of an immutable place")),
            "{errors:?}"
        );

        let immutable_group = r#"
struct Point { x: Int, y: Int }
group g { let p = Point { x: 1, y: 2 }; }
fun main() {
    g.p.x = 7;
}
"#;
        let errors = check_src(immutable_group).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("field of an immutable place")),
            "{errors:?}"
        );

        let temporary = r#"
struct Point { x: Int, y: Int }
fun make() -> Point { Point { x: 1, y: 2 } }
fun main() {
    make().x = 1;
}
"#;
        let errors = check_src(temporary).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("field of an immutable place")),
            "{errors:?}"
        );
    }

}
