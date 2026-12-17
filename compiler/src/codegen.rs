//! Native code generation with Cranelift, emitting a relocatable object file.
//!
//! The compiler currently targets the host platform (Linux x86_64 is the
//! supported platform for the prototype). Aggregate values (structs and enums)
//! are boxed in heap objects allocated through the runtime; the runtime does
//! not yet implement ARC.

use std::collections::{BTreeMap, BTreeSet};

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{
    self, types, AbiParam, Block, FuncRef, Function, GlobalValue, InstBuilder, MemFlagsData,
    Signature, StackSlot, StackSlotData, StackSlotKind, TrapCode, UserFuncName, Value,
};
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataDescription, FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};

use crate::ast::{BinOp, UnOp};
use crate::hir::*;

const RUNTIME_C: &str = include_str!("runtime.c");

pub fn runtime_source() -> &'static str {
    RUNTIME_C
}

fn make_sig(call_conv: CallConv, params: &[ir::Type], returns: &[ir::Type]) -> Signature {
    Signature {
        params: params.iter().map(|t| AbiParam::new(*t)).collect(),
        returns: returns.iter().map(|t| AbiParam::new(*t)).collect(),
        call_conv,
    }
}

/// Map a VEYR type to the Cranelift type used to represent it as a value or
/// function parameter/return. `None` means the type carries no runtime value.
fn value_ir_type(ty: &Type, ptr_ty: ir::Type) -> Option<ir::Type> {
    match ty {
        Type::Int => Some(types::I64),
        Type::Float => Some(types::F64),
        Type::Bool => Some(types::I8),
        Type::String | Type::List(_) | Type::Struct(_) | Type::Enum(_) => Some(ptr_ty),
        Type::Unit | Type::Never | Type::Error => None,
    }
}

/// Element type stored by a `List<T>` value, or `Unit` for non-lists.
fn list_elem_type(ty: &Type) -> Type {
    match ty {
        Type::List(elem) => (**elem).clone(),
        _ => Type::Unit,
    }
}

#[derive(Clone, Copy)]
struct RuntimeIds {
    alloc: FuncId,
    gc_add_root: FuncId,
    print_i64: FuncId,
    println_i64: FuncId,
    print_f64: FuncId,
    println_f64: FuncId,
    print_bool: FuncId,
    println_bool: FuncId,
    print_str: FuncId,
    println_str: FuncId,
    len_str: FuncId,
    concat_str: FuncId,
    streq: FuncId,
    to_string_i64: FuncId,
    to_string_f64: FuncId,
    to_string_bool: FuncId,
    panic: FuncId,
    assert: FuncId,
    read_file: FuncId,
    write_file: FuncId,
    arg_count: FuncId,
    arg: FuncId,
    byte_at: FuncId,
    slice: FuncId,
    byte_to_string: FuncId,
    list_new: FuncId,
    list_push: FuncId,
    list_get: FuncId,
    list_set: FuncId,
    list_pop: FuncId,
    list_len: FuncId,
    list_join: FuncId,
    f64_bits: FuncId,
    f64_from_bits: FuncId,
}

#[derive(Clone, Copy)]
struct RuntimeRefs {
    alloc: FuncRef,
    gc_add_root: FuncRef,
    print_i64: FuncRef,
    println_i64: FuncRef,
    print_f64: FuncRef,
    println_f64: FuncRef,
    print_bool: FuncRef,
    println_bool: FuncRef,
    print_str: FuncRef,
    println_str: FuncRef,
    len_str: FuncRef,
    concat_str: FuncRef,
    streq: FuncRef,
    to_string_i64: FuncRef,
    to_string_f64: FuncRef,
    to_string_bool: FuncRef,
    panic: FuncRef,
    assert: FuncRef,
    read_file: FuncRef,
    write_file: FuncRef,
    arg_count: FuncRef,
    arg: FuncRef,
    byte_at: FuncRef,
    slice: FuncRef,
    byte_to_string: FuncRef,
    list_new: FuncRef,
    list_push: FuncRef,
    list_get: FuncRef,
    list_set: FuncRef,
    list_pop: FuncRef,
    list_len: FuncRef,
    list_join: FuncRef,
    f64_bits: FuncRef,
    f64_from_bits: FuncRef,
}

fn declare_runtime(
    module: &mut ObjectModule,
    call_conv: CallConv,
    name: &str,
    params: &[ir::Type],
    returns: &[ir::Type],
) -> Result<FuncId, String> {
    let sig = make_sig(call_conv, params, returns);
    module
        .declare_function(name, Linkage::Import, &sig)
        .map_err(|e| format!("failed to declare runtime function `{name}`: {e}"))
}

fn declare_runtime_functions(
    module: &mut ObjectModule,
    call_conv: CallConv,
) -> Result<RuntimeIds, String> {
    use types::{F64, I64, I8};
    Ok(RuntimeIds {
        alloc: declare_runtime(module, call_conv, "veyr_alloc", &[I64], &[I64])?,
        gc_add_root: declare_runtime(
            module,
            call_conv,
            "veyr_gc_add_root",
            &[I64, I64],
            &[],
        )?,
        print_i64: declare_runtime(module, call_conv, "veyr_print_i64", &[I64], &[])?,
        println_i64: declare_runtime(module, call_conv, "veyr_println_i64", &[I64], &[])?,
        print_f64: declare_runtime(module, call_conv, "veyr_print_f64", &[F64], &[])?,
        println_f64: declare_runtime(module, call_conv, "veyr_println_f64", &[F64], &[])?,
        print_bool: declare_runtime(module, call_conv, "veyr_print_bool", &[I8], &[])?,
        println_bool: declare_runtime(module, call_conv, "veyr_println_bool", &[I8], &[])?,
        print_str: declare_runtime(module, call_conv, "veyr_print_str", &[I64], &[])?,
        println_str: declare_runtime(module, call_conv, "veyr_println_str", &[I64], &[])?,
        len_str: declare_runtime(module, call_conv, "veyr_len_str", &[I64], &[I64])?,
        concat_str: declare_runtime(module, call_conv, "veyr_concat_str", &[I64, I64], &[I64])?,
        streq: declare_runtime(module, call_conv, "veyr_streq", &[I64, I64], &[I8])?,
        to_string_i64: declare_runtime(module, call_conv, "veyr_to_string_i64", &[I64], &[I64])?,
        to_string_f64: declare_runtime(module, call_conv, "veyr_to_string_f64", &[F64], &[I64])?,
        to_string_bool: declare_runtime(
            module,
            call_conv,
            "veyr_to_string_bool",
            &[I8],
            &[I64],
        )?,
        panic: declare_runtime(module, call_conv, "veyr_panic", &[I64], &[])?,
        assert: declare_runtime(module, call_conv, "veyr_assert", &[I8], &[])?,
        read_file: declare_runtime(module, call_conv, "veyr_read_file", &[I64], &[I64])?,
        write_file: declare_runtime(module, call_conv, "veyr_write_file", &[I64, I64], &[])?,
        arg_count: declare_runtime(module, call_conv, "veyr_arg_count", &[], &[I64])?,
        arg: declare_runtime(module, call_conv, "veyr_arg", &[I64], &[I64])?,
        byte_at: declare_runtime(module, call_conv, "veyr_byte_at", &[I64, I64], &[I64])?,
        slice: declare_runtime(
            module,
            call_conv,
            "veyr_slice",
            &[I64, I64, I64],
            &[I64],
        )?,
        byte_to_string: declare_runtime(
            module,
            call_conv,
            "veyr_byte_to_string",
            &[I64],
            &[I64],
        )?,
        list_new: declare_runtime(module, call_conv, "veyr_list_new", &[], &[I64])?,
        list_push: declare_runtime(module, call_conv, "veyr_list_push", &[I64, I64], &[])?,
        list_get: declare_runtime(module, call_conv, "veyr_list_get", &[I64, I64], &[I64])?,
        list_set: declare_runtime(
            module,
            call_conv,
            "veyr_list_set",
            &[I64, I64, I64],
            &[],
        )?,
        list_pop: declare_runtime(module, call_conv, "veyr_list_pop", &[I64], &[I64])?,
        list_len: declare_runtime(module, call_conv, "veyr_list_len", &[I64], &[I64])?,
        list_join: declare_runtime(module, call_conv, "veyr_list_join", &[I64], &[I64])?,
        f64_bits: declare_runtime(module, call_conv, "veyr_f64_bits", &[F64], &[I64])?,
        f64_from_bits: declare_runtime(module, call_conv, "veyr_f64_from_bits", &[I64], &[F64])?,
    })
}

fn collect_strings_expr(expr: &TypedExpr, out: &mut BTreeSet<String>) {
    match &expr.kind {
        ExprKind::String(s) => {
            out.insert(s.clone());
        }
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Unit
        | ExprKind::Local(_) | ExprKind::Break | ExprKind::Continue | ExprKind::Error => {}
        ExprKind::Unary { expr, .. } => collect_strings_expr(expr, out),
        ExprKind::Binary { lhs, rhs, .. } => {
            collect_strings_expr(lhs, out);
            collect_strings_expr(rhs, out);
        }
        ExprKind::Call { args, .. } => {
            for arg in args {
                collect_strings_expr(arg, out);
            }
        }
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            collect_strings_expr(cond, out);
            collect_strings_expr(then_branch, out);
            if let Some(e) = else_branch {
                collect_strings_expr(e, out);
            }
        }
        ExprKind::While { cond, body } => {
            collect_strings_expr(cond, out);
            collect_strings_expr(body, out);
        }
        ExprKind::Return(operand) => {
            if let Some(e) = operand {
                collect_strings_expr(e, out);
            }
        }
        ExprKind::Block { stmts, tail } => {
            for stmt in stmts {
                match stmt {
                    TypedStmt::Let { init, .. } => collect_strings_expr(init, out),
                    TypedStmt::Assign { value, .. } => collect_strings_expr(value, out),
                    TypedStmt::GroupInit { inits, .. } => {
                        for e in inits {
                            collect_strings_expr(e, out);
                        }
                    }
                    TypedStmt::GroupAssign { value, .. } => collect_strings_expr(value, out),
                    TypedStmt::FieldAssign { base, value, .. } => {
                        collect_strings_expr(base, out);
                        collect_strings_expr(value, out);
                    }
                    TypedStmt::Expr(e) => collect_strings_expr(e, out),
                }
            }
            if let Some(t) = tail {
                collect_strings_expr(t, out);
            }
        }
        ExprKind::StructInit { fields, .. } => {
            for (_, e) in fields {
                collect_strings_expr(e, out);
            }
        }
        ExprKind::EnumInit { args, .. } => {
            for e in args {
                collect_strings_expr(e, out);
            }
        }
        ExprKind::Field { base, .. } => collect_strings_expr(base, out),
        ExprKind::GroupField { .. } => {}
        ExprKind::Match { scrutinee, arms } => {
            collect_strings_expr(scrutinee, out);
            for arm in arms {
                collect_strings_pattern(&arm.pattern, out);
                if let Some(g) = &arm.guard {
                    collect_strings_expr(g, out);
                }
                collect_strings_expr(&arm.body, out);
            }
        }
    }
}

fn collect_strings_pattern(pattern: &TypedPattern, out: &mut BTreeSet<String>) {
    match &pattern.kind {
        PatternKind::String(s) => {
            out.insert(s.clone());
        }
        PatternKind::Enum { fields, .. } | PatternKind::Struct { fields, .. } => {
            for field in fields {
                collect_strings_pattern(field, out);
            }
        }
        _ => {}
    }
}

pub fn compile(program: &TypedProgram, optimize: bool) -> Result<Vec<u8>, String> {
    let mut flag_builder = settings::builder();
    flag_builder
        .set("opt_level", if optimize { "speed" } else { "none" })
        .map_err(|e| format!("failed to configure optimizer: {e}"))?;
    flag_builder
        .enable("is_pic")
        .map_err(|e| format!("failed to enable position independent code: {e}"))?;
    let flags = settings::Flags::new(flag_builder);

    let isa_builder = cranelift_native::builder()
        .map_err(|e| format!("host architecture is not supported by the backend: {e}"))?;
    let isa = isa_builder
        .finish(flags)
        .map_err(|e| format!("failed to create target ISA: {e}"))?;
    let call_conv = isa.default_call_conv();
    let ptr_ty = isa.pointer_type();
    if ptr_ty != types::I64 {
        return Err("VEYR currently supports 64-bit targets only".to_string());
    }

    let mut module = ObjectModule::new(
        ObjectBuilder::new(isa, "veyr_module", cranelift_module::default_libcall_names())
            .map_err(|e| format!("failed to create object module: {e}"))?,
    );

    let runtime_ids = declare_runtime_functions(&mut module, call_conv)?;

    // Emit string literals as NUL-terminated data objects.
    let mut strings_set: BTreeSet<String> = BTreeSet::new();
    for func in &program.functions {
        collect_strings_expr(&func.body, &mut strings_set);
    }
    collect_strings_expr(&program.init.body, &mut strings_set);
    let mut strings: BTreeMap<String, usize> = BTreeMap::new();
    let mut data_ids = Vec::new();
    for (idx, s) in strings_set.iter().enumerate() {
        let name = format!("veyr_str_{idx}");
        let data_id = module
            .declare_data(&name, Linkage::Local, false, false)
            .map_err(|e| format!("failed to declare string data `{name}`: {e}"))?;
        let mut bytes = s.as_bytes().to_vec();
        bytes.push(0);
        let mut desc = DataDescription::new();
        desc.define(bytes.into_boxed_slice());
        desc.set_align(1);
        module
            .define_data(data_id, &desc)
            .map_err(|e| format!("failed to define string data `{name}`: {e}"))?;
        strings.insert(s.clone(), idx);
        data_ids.push(data_id);
    }

    // Global groups live in zero-initialized data and are filled in by
    // `veyr_init` before `main` runs.
    let mut group_data_ids = Vec::new();
    for (gid, group) in program.groups.iter().enumerate() {
        let name = format!("veyr_group_{gid}");
        let data_id = module
            .declare_data(&name, Linkage::Local, true, false)
            .map_err(|e| format!("failed to declare group data `{name}`: {e}"))?;
        let bytes = vec![0u8; group.fields.len().max(1) * 8];
        let mut desc = DataDescription::new();
        desc.define(bytes.into_boxed_slice());
        desc.set_align(8);
        module
            .define_data(data_id, &desc)
            .map_err(|e| format!("failed to define group data `{name}`: {e}"))?;
        group_data_ids.push(data_id);
    }

    // Declare every language function before compiling any body so calls
    // (including recursion and forward references) resolve consistently.
    // The synthetic global-initializer function is appended at the end.
    let mut all_funcs: Vec<&TypedFunction> = program.functions.iter().collect();
    all_funcs.push(&program.init);
    let mut lang_func_ids: Vec<FuncId> = Vec::new();
    for func in &all_funcs {
        let params: Vec<ir::Type> = func
            .params
            .iter()
            .map(|id| value_ir_type(&func.locals[*id].ty, ptr_ty).unwrap_or(ptr_ty))
            .collect();
        let returns: Vec<ir::Type> = match value_ir_type(&func.ret, ptr_ty) {
            Some(t) => vec![t],
            None => Vec::new(),
        };
        let sig = make_sig(call_conv, &params, &returns);
        if std::ptr::eq(*func, &program.init) {
            let id = module
                .declare_function("veyr_init", Linkage::Export, &sig)
                .map_err(|e| format!("failed to declare `veyr_init`: {e}"))?;
            lang_func_ids.push(id);
            continue;
        }
        let is_main = func.name == "main";
        let symbol = if is_main {
            "veyr_main".to_string()
        } else {
            format!("veyr_fn_{}", func.name)
        };
        let linkage = if is_main {
            Linkage::Export
        } else {
            Linkage::Local
        };
        let id = module
            .declare_function(&symbol, linkage, &sig)
            .map_err(|e| format!("failed to declare function `{}`: {e}", func.name))?;
        lang_func_ids.push(id);
    }

    let frontend_config = module.target_config();

    for (fid, func) in all_funcs.iter().enumerate() {
        let func_id = lang_func_ids[fid];
        let mut ctx = module.make_context();
        let params: Vec<ir::Type> = func
            .params
            .iter()
            .map(|id| value_ir_type(&func.locals[*id].ty, ptr_ty).unwrap_or(ptr_ty))
            .collect();
        let returns: Vec<ir::Type> = match value_ir_type(&func.ret, ptr_ty) {
            Some(t) => vec![t],
            None => Vec::new(),
        };
        let sig = make_sig(call_conv, &params, &returns);
        ctx.func = Function::with_name_signature(UserFuncName::user(0, func_id.as_u32()), sig);

        let mut func_refs: Vec<FuncRef> = Vec::new();
        for id in &lang_func_ids {
            func_refs.push(module.declare_func_in_func(*id, &mut ctx.func));
        }
        let runtime = RuntimeRefs {
            alloc: module.declare_func_in_func(runtime_ids.alloc, &mut ctx.func),
            gc_add_root: module.declare_func_in_func(runtime_ids.gc_add_root, &mut ctx.func),
            print_i64: module.declare_func_in_func(runtime_ids.print_i64, &mut ctx.func),
            println_i64: module.declare_func_in_func(runtime_ids.println_i64, &mut ctx.func),
            print_f64: module.declare_func_in_func(runtime_ids.print_f64, &mut ctx.func),
            println_f64: module.declare_func_in_func(runtime_ids.println_f64, &mut ctx.func),
            print_bool: module.declare_func_in_func(runtime_ids.print_bool, &mut ctx.func),
            println_bool: module.declare_func_in_func(runtime_ids.println_bool, &mut ctx.func),
            print_str: module.declare_func_in_func(runtime_ids.print_str, &mut ctx.func),
            println_str: module.declare_func_in_func(runtime_ids.println_str, &mut ctx.func),
            len_str: module.declare_func_in_func(runtime_ids.len_str, &mut ctx.func),
            concat_str: module.declare_func_in_func(runtime_ids.concat_str, &mut ctx.func),
            streq: module.declare_func_in_func(runtime_ids.streq, &mut ctx.func),
            to_string_i64: module.declare_func_in_func(runtime_ids.to_string_i64, &mut ctx.func),
            to_string_f64: module.declare_func_in_func(runtime_ids.to_string_f64, &mut ctx.func),
            to_string_bool: module.declare_func_in_func(runtime_ids.to_string_bool, &mut ctx.func),
            panic: module.declare_func_in_func(runtime_ids.panic, &mut ctx.func),
            assert: module.declare_func_in_func(runtime_ids.assert, &mut ctx.func),
            read_file: module.declare_func_in_func(runtime_ids.read_file, &mut ctx.func),
            write_file: module.declare_func_in_func(runtime_ids.write_file, &mut ctx.func),
            arg_count: module.declare_func_in_func(runtime_ids.arg_count, &mut ctx.func),
            arg: module.declare_func_in_func(runtime_ids.arg, &mut ctx.func),
            byte_at: module.declare_func_in_func(runtime_ids.byte_at, &mut ctx.func),
            slice: module.declare_func_in_func(runtime_ids.slice, &mut ctx.func),
            byte_to_string: module.declare_func_in_func(runtime_ids.byte_to_string, &mut ctx.func),
            list_new: module.declare_func_in_func(runtime_ids.list_new, &mut ctx.func),
            list_push: module.declare_func_in_func(runtime_ids.list_push, &mut ctx.func),
            list_get: module.declare_func_in_func(runtime_ids.list_get, &mut ctx.func),
            list_set: module.declare_func_in_func(runtime_ids.list_set, &mut ctx.func),
            list_pop: module.declare_func_in_func(runtime_ids.list_pop, &mut ctx.func),
            list_len: module.declare_func_in_func(runtime_ids.list_len, &mut ctx.func),
            list_join: module.declare_func_in_func(runtime_ids.list_join, &mut ctx.func),
            f64_bits: module.declare_func_in_func(runtime_ids.f64_bits, &mut ctx.func),
            f64_from_bits: module.declare_func_in_func(runtime_ids.f64_from_bits, &mut ctx.func),
        };
        let mut data_refs: Vec<GlobalValue> = Vec::new();
        for id in &data_ids {
            data_refs.push(module.declare_data_in_func(*id, &mut ctx.func));
        }
        let mut group_data_refs: Vec<GlobalValue> = Vec::new();
        for id in &group_data_ids {
            group_data_refs.push(module.declare_data_in_func(*id, &mut ctx.func));
        }

        let mut fb_ctx = FunctionBuilderContext::new();
        {
            let mut builder = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
            {
                let mut gen = FnGen::new(
                    &mut builder,
                    func,
                    &program.structs,
                    &program.enums,
                    &program.groups,
                    ptr_ty,
                    &func_refs,
                    &runtime,
                    &data_refs,
                    &group_data_refs,
                    &strings,
                );
                gen.gen_function();
            }
            builder.seal_all_blocks();
            builder.finalize(frontend_config);
        }

        module
            .define_function(func_id, &mut ctx)
            .map_err(|e| format!("code generation failed for `{}`: {e}", func.name))?;
    }

    let product = module.finish();
    product
        .emit()
        .map_err(|e| format!("failed to emit object file: {e}"))
}

struct LoopCtx {
    break_block: Block,
    continue_block: Block,
}

struct FnGen<'a, 'b> {
    b: &'a mut FunctionBuilder<'b>,
    func: &'a TypedFunction,
    structs: &'a [StructInfo],
    enums: &'a [EnumInfo],
    global_groups: &'a [GroupInfo],
    ptr_ty: ir::Type,
    func_refs: &'a [FuncRef],
    runtime: RuntimeRefs,
    data_refs: &'a [GlobalValue],
    group_data_refs: &'a [GlobalValue],
    strings: &'a BTreeMap<String, usize>,
    local_slots: Vec<StackSlot>,
    group_slots: Vec<StackSlot>,
    loop_stack: Vec<LoopCtx>,
    cur: Option<Block>,
}

impl<'a, 'b> FnGen<'a, 'b> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        b: &'a mut FunctionBuilder<'b>,
        func: &'a TypedFunction,
        structs: &'a [StructInfo],
        enums: &'a [EnumInfo],
        global_groups: &'a [GroupInfo],
        ptr_ty: ir::Type,
        func_refs: &'a [FuncRef],
        runtime: &RuntimeRefs,
        data_refs: &'a [GlobalValue],
        group_data_refs: &'a [GlobalValue],
        strings: &'a BTreeMap<String, usize>,
    ) -> Self {
        let local_slots: Vec<StackSlot> = func
            .locals
            .iter()
            .map(|_| {
                b.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    8,
                    3,
                ))
            })
            .collect();
        let group_slots: Vec<StackSlot> = func
            .local_groups
            .iter()
            .map(|group| {
                b.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    (group.fields.len().max(1) * 8) as u32,
                    3,
                ))
            })
            .collect();
        Self {
            b,
            func,
            structs,
            enums,
            global_groups,
            ptr_ty,
            func_refs,
            runtime: *runtime,
            data_refs,
            group_data_refs,
            strings,
            local_slots,
            group_slots,
            loop_stack: Vec::new(),
            cur: None,
        }
    }

    fn ir_ty(&self, ty: &Type) -> Option<ir::Type> {
        value_ir_type(ty, self.ptr_ty)
    }

    fn storage_ir_ty(&self, ty: &Type) -> ir::Type {
        self.ir_ty(ty).unwrap_or(types::I64)
    }

    fn default_value(&mut self, ty: ir::Type) -> Value {
        if ty == types::F64 {
            self.b.ins().f64const(0.0)
        } else if ty == types::I8 {
            self.b.ins().iconst(types::I8, 0)
        } else {
            self.b.ins().iconst(ty, 0)
        }
    }

    /// Convert a typed value into the 64-bit slot representation used by
    /// `List` storage.
    fn value_to_slot(&mut self, value: Value, ty: &Type) -> Value {
        match ty {
            Type::Float => {
                let slot = self.temp_slot();
                self.store_slot(slot, types::F64, value);
                self.load_slot(slot, types::I64)
            }
            Type::Bool => self.b.ins().uextend(types::I64, value),
            _ => value,
        }
    }

    /// Convert a 64-bit list slot back into the element's typed value.
    fn value_from_slot(&mut self, value: Value, ty: &Type) -> Value {
        match ty {
            Type::Float => {
                let slot = self.temp_slot();
                self.store_slot(slot, types::I64, value);
                self.load_slot(slot, types::F64)
            }
            Type::Bool => self.b.ins().ireduce(types::I8, value),
            _ => value,
        }
    }

    fn new_block(&mut self) -> Block {
        self.b.create_block()
    }

    fn switch(&mut self, block: Block) {
        self.b.switch_to_block(block);
        self.cur = Some(block);
    }

    fn jump(&mut self, target: Block) {
        if self.cur.take().is_some() {
            self.b.ins().jump(target, &[]);
        }
    }

    fn branch(&mut self, cond: Value, then_block: Block, else_block: Block) {
        if self.cur.take().is_some() {
            self.b.ins().brif(cond, then_block, &[], else_block, &[]);
        }
    }

    fn trap(&mut self) {
        if self.cur.take().is_some() {
            self.b.ins().trap(TrapCode::unwrap_user(1));
        }
    }

    fn temp_slot(&mut self) -> StackSlot {
        self.b.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            8,
            3,
        ))
    }

    fn store_slot(&mut self, slot: StackSlot, _ty: ir::Type, value: Value) {
        let addr = self.b.ins().stack_addr(self.ptr_ty, slot, 0);
        self.b.ins().store(MemFlagsData::new(), value, addr, 0);
    }

    fn load_slot(&mut self, slot: StackSlot, ty: ir::Type) -> Value {
        let addr = self.b.ins().stack_addr(self.ptr_ty, slot, 0);
        self.b.ins().load(ty, MemFlagsData::new(), addr, 0)
    }

    fn call(&mut self, func: FuncRef, args: &[Value]) -> Option<Value> {
        let call = self.b.ins().call(func, args);
        let results: Vec<Value> = self.b.inst_results(call).to_vec();
        results.first().copied()
    }

    fn alloc(&mut self, size: usize) -> Value {
        let size = size.max(8) as i64;
        let size_val = self.b.ins().iconst(types::I64, size);
        self.call(self.runtime.alloc, &[size_val])
            .unwrap_or_else(|| self.b.ins().iconst(self.ptr_ty, 0))
    }

    fn int_const(&mut self, n: i64) -> Value {
        self.b.ins().iconst(types::I64, n)
    }

    fn string_ptr(&mut self, s: &str) -> Value {
        let idx = self.strings.get(s).copied().unwrap_or(0);
        let gv = self.data_refs[idx];
        self.b.ins().symbol_value(self.ptr_ty, gv)
    }

    fn group_field_info(&self, group: GroupAccess, field: usize) -> Option<&GroupFieldInfo> {
        let info = match group {
            GroupAccess::Global(id) => self.global_groups.get(id),
            GroupAccess::Local(id) => self.func.local_groups.get(id),
        }?;
        info.fields.get(field)
    }

    fn group_base(&mut self, group: GroupAccess) -> Value {
        match group {
            GroupAccess::Global(id) => {
                let gv = self.group_data_refs[id];
                self.b.ins().symbol_value(self.ptr_ty, gv)
            }
            GroupAccess::Local(id) => {
                let slot = self.group_slots[id];
                self.b.ins().stack_addr(self.ptr_ty, slot, 0)
            }
        }
    }

    fn gen_function(&mut self) {
        let entry = self.new_block();
        self.b.append_block_params_for_function_params(entry);
        self.switch(entry);
        let param_values: Vec<Value> = self.b.block_params(entry).to_vec();
        let func: &'a TypedFunction = self.func;
        for (local, value) in func.params.iter().zip(param_values.into_iter()) {
            let ty = self.storage_ir_ty(&func.locals[*local].ty);
            let slot = self.local_slots[*local];
            self.store_slot(slot, ty, value);
        }
        // Global groups live in static storage outside the C stack, so the
        // collector must be told about them before any initializer can
        // allocate.
        if func.name == "__veyr_init" {
            let roots: Vec<(GlobalValue, i64)> = self
                .group_data_refs
                .iter()
                .enumerate()
                .map(|(idx, gv)| {
                    (
                        *gv,
                        (self.global_groups[idx].fields.len().max(1) * 8) as i64,
                    )
                })
                .collect();
            for (gv, size) in roots {
                let addr = self.b.ins().symbol_value(self.ptr_ty, gv);
                let size = self.b.ins().iconst(types::I64, size);
                self.call(self.runtime.gc_add_root, &[addr, size]);
            }
        }
        let body = &func.body;
        let result = self.expr(body);
        if self.cur.is_some() {
            match self.ir_ty(&func.ret) {
                Some(ret_ty) => {
                    let value = result.unwrap_or_else(|| self.default_value(ret_ty));
                    self.b.ins().return_(&[value]);
                }
                None => {
                    self.b.ins().return_(&[]);
                }
            }
            self.cur = None;
        }
    }

    fn expr(&mut self, expr: &TypedExpr) -> Option<Value> {
        if self.cur.is_none() {
            return None;
        }
        match &expr.kind {
            ExprKind::Int(n) => Some(self.b.ins().iconst(types::I64, *n)),
            ExprKind::Float(f) => Some(self.b.ins().f64const(*f)),
            ExprKind::Bool(b) => Some(self.b.ins().iconst(types::I8, if *b { 1 } else { 0 })),
            ExprKind::String(s) => Some(self.string_ptr(s)),
            ExprKind::Unit => None,
            ExprKind::Local(local) => {
                let info: &LocalInfo = &self.func.locals[*local];
                let ir_ty = self.ir_ty(&info.ty)?;
                let slot = self.local_slots[*local];
                Some(self.load_slot(slot, ir_ty))
            }
            ExprKind::Unary { op, expr: operand } => {
                let value = self.expr(operand)?;
                match op {
                    UnOp::Neg => {
                        if operand.ty == Type::Float {
                            Some(self.b.ins().fneg(value))
                        } else {
                            Some(self.b.ins().ineg(value))
                        }
                    }
                    UnOp::Not => {
                        // Logical negation of a canonical 0/1 boolean.
                        Some(self.b.ins().icmp_imm_s(IntCC::Equal, value, 0))
                    }
                }
            }
            ExprKind::Binary { op, lhs, rhs } => self.gen_binary(*op, lhs, rhs, &expr.ty),
            ExprKind::Call { target, args } => self.gen_call(*target, args, expr),
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => self.gen_if(cond, then_branch, else_branch.as_deref(), &expr.ty),
            ExprKind::While { cond, body } => {
                let header = self.new_block();
                let body_block = self.new_block();
                let exit = self.new_block();
                self.jump(header);
                self.switch(header);
                let cond_val = match self.expr(cond) {
                    Some(value) if self.cur.is_some() => value,
                    _ => {
                        // The condition diverges, so the loop never proceeds.
                        return None;
                    }
                };
                self.branch(cond_val, body_block, exit);
                self.switch(body_block);
                self.loop_stack.push(LoopCtx {
                    break_block: exit,
                    continue_block: header,
                });
                let _ = self.expr(body);
                self.loop_stack.pop();
                self.jump(header);
                self.switch(exit);
                None
            }
            ExprKind::Return(operand) => {
                let func: &'a TypedFunction = self.func;
                let value = match operand {
                    Some(operand) => self.expr(operand),
                    None => None,
                };
                if self.cur.is_some() {
                    match self.ir_ty(&func.ret) {
                        Some(ret_ty) => {
                            let v = value.unwrap_or_else(|| self.default_value(ret_ty));
                            self.b.ins().return_(&[v]);
                        }
                        None => {
                            self.b.ins().return_(&[]);
                        }
                    }
                    self.cur = None;
                }
                None
            }
            ExprKind::Break => {
                if let Some(ctx) = self.loop_stack.last() {
                    let target = ctx.break_block;
                    self.jump(target);
                } else {
                    self.trap();
                }
                None
            }
            ExprKind::Continue => {
                if let Some(ctx) = self.loop_stack.last() {
                    let target = ctx.continue_block;
                    self.jump(target);
                } else {
                    self.trap();
                }
                None
            }
            ExprKind::Block { stmts, tail } => {
                for stmt in stmts {
                    if self.cur.is_none() {
                        return None;
                    }
                    match stmt {
                        TypedStmt::Let { local, init } => {
                            let value = self.expr(init);
                            if self.cur.is_none() {
                                return None;
                            }
                            let func: &'a TypedFunction = self.func;
                            let info = &func.locals[*local];
                            if let Some(ir_ty) = self.ir_ty(&info.ty) {
                                let slot = self.local_slots[*local];
                                let v = value.unwrap_or_else(|| self.default_value(ir_ty));
                                self.store_slot(slot, ir_ty, v);
                            }
                        }
                        TypedStmt::Assign { local, value } => {
                            let value = self.expr(value);
                            if self.cur.is_none() {
                                return None;
                            }
                            let func: &'a TypedFunction = self.func;
                            let info = &func.locals[*local];
                            if let Some(ir_ty) = self.ir_ty(&info.ty) {
                                let slot = self.local_slots[*local];
                                let v = value.unwrap_or_else(|| self.default_value(ir_ty));
                                self.store_slot(slot, ir_ty, v);
                            }
                        }
                        TypedStmt::GroupInit { group, inits } => {
                            let base = self.group_base(*group);
                            for (idx, init) in inits.iter().enumerate() {
                                let value = self.expr(init);
                                if self.cur.is_none() {
                                    return None;
                                }
                                let field_ty = self
                                    .group_field_info(*group, idx)
                                    .map(|f| f.ty.clone())
                                    .unwrap_or(Type::Error);
                                let storage_ty = self.storage_ir_ty(&field_ty);
                                let v = value
                                    .unwrap_or_else(|| self.default_value(storage_ty));
                                self.b.ins().store(
                                    MemFlagsData::new(),
                                    v,
                                    base,
                                    (idx * 8) as i32,
                                );
                            }
                        }
                        TypedStmt::GroupAssign { group, field, value } => {
                            let value = self.expr(value);
                            if self.cur.is_none() {
                                return None;
                            }
                            let base = self.group_base(*group);
                            let field_ty = self
                                .group_field_info(*group, *field)
                                .map(|f| f.ty.clone())
                                .unwrap_or(Type::Error);
                            let storage_ty = self.storage_ir_ty(&field_ty);
                            let v = value.unwrap_or_else(|| self.default_value(storage_ty));
                            self.b.ins().store(
                                MemFlagsData::new(),
                                v,
                                base,
                                (*field * 8) as i32,
                            );
                        }
                        TypedStmt::FieldAssign { base, field, value } => {
                            let base_ptr = match self.expr(base) {
                                Some(v) if self.cur.is_some() => v,
                                _ => return None,
                            };
                            let value_val = self.expr(value);
                            if self.cur.is_none() {
                                return None;
                            }
                            let field_ty = match &base.ty {
                                Type::Struct(sid) => {
                                    self.structs[*sid].fields[*field].ty.clone()
                                }
                                _ => Type::Error,
                            };
                            let storage_ty = self.storage_ir_ty(&field_ty);
                            let v = value_val
                                .unwrap_or_else(|| self.default_value(storage_ty));
                            self.b.ins().store(
                                MemFlagsData::new(),
                                v,
                                base_ptr,
                                (*field * 8) as i32,
                            );
                        }
                        TypedStmt::Expr(e) => {
                            let _ = self.expr(e);
                        }
                    }
                }
                match tail {
                    Some(tail_expr) => self.expr(tail_expr),
                    None => None,
                }
            }
            ExprKind::StructInit { struct_id, fields } => {
                let field_count = self.structs[*struct_id].fields.len().max(1);
                let ptr = self.alloc(field_count * 8);
                for (idx, value_expr) in fields {
                    let value = self.expr(value_expr);
                    if self.cur.is_none() {
                        return None;
                    }
                    let v = value.unwrap_or_else(|| self.default_value(types::I64));
                    self.b
                        .ins()
                        .store(MemFlagsData::new(), v, ptr, (*idx * 8) as i32);
                }
                Some(ptr)
            }
            ExprKind::EnumInit {
                enum_id: _,
                variant,
                args,
            } => {
                let ptr = self.alloc(8 + args.len() * 8);
                let tag = self.int_const(*variant as i64);
                self.b.ins().store(MemFlagsData::new(), tag, ptr, 0);
                for (idx, arg) in args.iter().enumerate() {
                    let value = self.expr(arg);
                    if self.cur.is_none() {
                        return None;
                    }
                    let v = value.unwrap_or_else(|| self.default_value(types::I64));
                    self.b
                        .ins()
                        .store(MemFlagsData::new(), v, ptr, (8 + idx * 8) as i32);
                }
                Some(ptr)
            }
            ExprKind::Field { base, field } => {
                let base_value = self.expr(base)?;
                let ir_ty = self.ir_ty(&expr.ty)?;
                Some(self.b.ins().load(
                    ir_ty,
                    MemFlagsData::new(),
                    base_value,
                    (*field * 8) as i32,
                ))
            }
            ExprKind::GroupField { group, field } => {
                let base = self.group_base(*group);
                let ir_ty = self.ir_ty(&expr.ty)?;
                Some(self.b.ins().load(
                    ir_ty,
                    MemFlagsData::new(),
                    base,
                    (*field * 8) as i32,
                ))
            }
            ExprKind::Match { scrutinee, arms } => self.gen_match(scrutinee, arms, &expr.ty),
            ExprKind::Error => None,
        }
    }

    fn gen_binary(&mut self, op: BinOp, lhs: &TypedExpr, rhs: &TypedExpr, ty: &Type) -> Option<Value> {
        if matches!(op, BinOp::Eq | BinOp::Ne) && lhs.ty == Type::Unit {
            // Unit carries no runtime value; evaluate both sides for side
            // effects and compare them as equal.
            let _ = self.expr(lhs);
            if self.cur.is_none() {
                return None;
            }
            let _ = self.expr(rhs);
            if self.cur.is_none() {
                return None;
            }
            let result = if op == BinOp::Eq { 1 } else { 0 };
            return Some(self.b.ins().iconst(types::I8, result));
        }
        if matches!(op, BinOp::And | BinOp::Or) {
            let lhs_val = self.expr(lhs)?;
            if self.cur.is_none() {
                return None;
            }
            let slot = self.temp_slot();
            let rhs_block = self.new_block();
            let short_block = self.new_block();
            let merge = self.new_block();
            if op == BinOp::And {
                self.branch(lhs_val, rhs_block, short_block);
            } else {
                self.branch(lhs_val, short_block, rhs_block);
            }
            self.switch(short_block);
            self.store_slot(slot, types::I8, lhs_val);
            self.jump(merge);
            self.switch(rhs_block);
            if let Some(rhs_val) = self.expr(rhs) {
                if self.cur.is_some() {
                    self.store_slot(slot, types::I8, rhs_val);
                    self.jump(merge);
                }
            } else {
                self.jump(merge);
            }
            self.switch(merge);
            return Some(self.load_slot(slot, types::I8));
        }

        let lhs_val = self.expr(lhs)?;
        if self.cur.is_none() {
            return None;
        }
        let rhs_val = self.expr(rhs)?;
        if self.cur.is_none() {
            return None;
        }
        let lhs_ty = &lhs.ty;
        let rhs_ty = &rhs.ty;
        if *lhs_ty == Type::Never || *rhs_ty == Type::Never {
            return None;
        }
        let value = match op {
            BinOp::Add => match lhs_ty {
                Type::Int => self.b.ins().iadd(lhs_val, rhs_val),
                Type::Float => self.b.ins().fadd(lhs_val, rhs_val),
                Type::String => {
                    self.call(self.runtime.concat_str, &[lhs_val, rhs_val])
                        .unwrap_or_else(|| self.b.ins().iconst(self.ptr_ty, 0))
                }
                _ => return None,
            },
            BinOp::Sub => match lhs_ty {
                Type::Int => self.b.ins().isub(lhs_val, rhs_val),
                Type::Float => self.b.ins().fsub(lhs_val, rhs_val),
                _ => return None,
            },
            BinOp::Mul => match lhs_ty {
                Type::Int => self.b.ins().imul(lhs_val, rhs_val),
                Type::Float => self.b.ins().fmul(lhs_val, rhs_val),
                _ => return None,
            },
            BinOp::Div => match lhs_ty {
                Type::Int => self.b.ins().sdiv(lhs_val, rhs_val),
                Type::Float => self.b.ins().fdiv(lhs_val, rhs_val),
                _ => return None,
            },
            BinOp::Rem => self.b.ins().srem(lhs_val, rhs_val),
            BinOp::Eq | BinOp::Ne => match lhs_ty {
                Type::Int => {
                    let cc = if op == BinOp::Eq {
                        IntCC::Equal
                    } else {
                        IntCC::NotEqual
                    };
                    self.b.ins().icmp(cc, lhs_val, rhs_val)
                }
                Type::Float => {
                    let cc = if op == BinOp::Eq {
                        FloatCC::Equal
                    } else {
                        FloatCC::NotEqual
                    };
                    self.b.ins().fcmp(cc, lhs_val, rhs_val)
                }
                Type::Bool => {
                    let cc = if op == BinOp::Eq {
                        IntCC::Equal
                    } else {
                        IntCC::NotEqual
                    };
                    self.b.ins().icmp(cc, lhs_val, rhs_val)
                }
                Type::String => {
                    let eq = self
                        .call(self.runtime.streq, &[lhs_val, rhs_val])
                        .unwrap_or_else(|| self.b.ins().iconst(types::I8, 0));
                    if op == BinOp::Ne {
                        self.b.ins().icmp_imm_s(IntCC::Equal, eq, 0)
                    } else {
                        eq
                    }
                }
                Type::Unit => self.b.ins().iconst(types::I8, if op == BinOp::Eq { 1 } else { 0 }),
                _ => return None,
            },
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => match lhs_ty {
                Type::Int => {
                    let cc = match op {
                        BinOp::Lt => IntCC::SignedLessThan,
                        BinOp::Le => IntCC::SignedLessThanOrEqual,
                        BinOp::Gt => IntCC::SignedGreaterThan,
                        _ => IntCC::SignedGreaterThanOrEqual,
                    };
                    self.b.ins().icmp(cc, lhs_val, rhs_val)
                }
                Type::Float => {
                    let cc = match op {
                        BinOp::Lt => FloatCC::LessThan,
                        BinOp::Le => FloatCC::LessThanOrEqual,
                        BinOp::Gt => FloatCC::GreaterThan,
                        _ => FloatCC::GreaterThanOrEqual,
                    };
                    self.b.ins().fcmp(cc, lhs_val, rhs_val)
                }
                _ => return None,
            },
            BinOp::And | BinOp::Or => unreachable!(),
        };
        let _ = ty;
        Some(value)
    }

    fn gen_call(&mut self, target: CallTarget, args: &[TypedExpr], expr: &TypedExpr) -> Option<Value> {
        match target {
            CallTarget::Function(fid) => {
                let mut arg_values = Vec::with_capacity(args.len());
                for arg in args {
                    let value = self.expr(arg)?;
                    if self.cur.is_none() {
                        return None;
                    }
                    arg_values.push(value);
                }
                let fref = self.func_refs[fid];
                self.call(fref, &arg_values)
            }
            CallTarget::Builtin(builtin) => match builtin {
                Builtin::Print { newline } => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() {
                        return None;
                    }
                    let target = match (&arg.ty, newline) {
                        (Type::Int, false) => self.runtime.print_i64,
                        (Type::Int, true) => self.runtime.println_i64,
                        (Type::Float, false) => self.runtime.print_f64,
                        (Type::Float, true) => self.runtime.println_f64,
                        (Type::Bool, false) => self.runtime.print_bool,
                        (Type::Bool, true) => self.runtime.println_bool,
                        (Type::String, false) => self.runtime.print_str,
                        (Type::String, true) => self.runtime.println_str,
                        (Type::Never, _) => return None,
                        _ => return None,
                    };
                    self.call(target, &[value]);
                    None
                }
                Builtin::Len => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() {
                        return None;
                    }
                    if arg.ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.len_str, &[value])
                }
                Builtin::ToString => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() {
                        return None;
                    }
                    match &arg.ty {
                        Type::Int => self.call(self.runtime.to_string_i64, &[value]),
                        Type::Float => self.call(self.runtime.to_string_f64, &[value]),
                        Type::Bool => self.call(self.runtime.to_string_bool, &[value]),
                        Type::String => Some(value),
                        _ => None,
                    }
                }
                Builtin::Panic => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() {
                        return None;
                    }
                    let panic_fn = self.runtime.panic;
                    self.call(panic_fn, &[value]);
                    self.trap();
                    None
                }
                Builtin::Assert => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() {
                        return None;
                    }
                    let assert_fn = self.runtime.assert;
                    self.call(assert_fn, &[value]);
                    None
                }
                Builtin::ReadFile => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() || arg.ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.read_file, &[value])
                }
                Builtin::WriteFile => {
                    let path = self.expr(&args[0])?;
                    if self.cur.is_none() || args[0].ty == Type::Never {
                        return None;
                    }
                    let contents = self.expr(&args[1])?;
                    if self.cur.is_none() || args[1].ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.write_file, &[path, contents]);
                    None
                }
                Builtin::ArgCount => self.call(self.runtime.arg_count, &[]),
                Builtin::Arg => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() || arg.ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.arg, &[value])
                }
                Builtin::ByteAt => {
                    let s_val = self.expr(&args[0])?;
                    if self.cur.is_none() || args[0].ty == Type::Never {
                        return None;
                    }
                    let idx_val = self.expr(&args[1])?;
                    if self.cur.is_none() || args[1].ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.byte_at, &[s_val, idx_val])
                }
                Builtin::Slice => {
                    let s_val = self.expr(&args[0])?;
                    if self.cur.is_none() || args[0].ty == Type::Never {
                        return None;
                    }
                    let start_val = self.expr(&args[1])?;
                    if self.cur.is_none() || args[1].ty == Type::Never {
                        return None;
                    }
                    let end_val = self.expr(&args[2])?;
                    if self.cur.is_none() || args[2].ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.slice, &[s_val, start_val, end_val])
                }
                Builtin::ByteToString => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() || arg.ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.byte_to_string, &[value])
                }
                Builtin::ListNew => self.call(self.runtime.list_new, &[]),
                Builtin::ListPush => {
                    let list = self.expr(&args[0])?;
                    if self.cur.is_none() || args[0].ty == Type::Never {
                        return None;
                    }
                    let elem_ty = list_elem_type(&args[0].ty);
                    let value = self.expr(&args[1])?;
                    if self.cur.is_none() || args[1].ty == Type::Never {
                        return None;
                    }
                    let value = self.value_to_slot(value, &elem_ty);
                    self.call(self.runtime.list_push, &[list, value]);
                    None
                }
                Builtin::ListGet => {
                    let list = self.expr(&args[0])?;
                    if self.cur.is_none() || args[0].ty == Type::Never {
                        return None;
                    }
                    let index = self.expr(&args[1])?;
                    if self.cur.is_none() || args[1].ty == Type::Never {
                        return None;
                    }
                    let elem_ty = list_elem_type(&args[0].ty);
                    let raw = self.call(self.runtime.list_get, &[list, index])?;
                    Some(self.value_from_slot(raw, &elem_ty))
                }
                Builtin::ListSet => {
                    let list = self.expr(&args[0])?;
                    if self.cur.is_none() || args[0].ty == Type::Never {
                        return None;
                    }
                    let index = self.expr(&args[1])?;
                    if self.cur.is_none() || args[1].ty == Type::Never {
                        return None;
                    }
                    let elem_ty = list_elem_type(&args[0].ty);
                    let value = self.expr(&args[2])?;
                    if self.cur.is_none() || args[2].ty == Type::Never {
                        return None;
                    }
                    let value = self.value_to_slot(value, &elem_ty);
                    self.call(self.runtime.list_set, &[list, index, value]);
                    None
                }
                Builtin::ListPop => {
                    let list = self.expr(&args[0])?;
                    if self.cur.is_none() || args[0].ty == Type::Never {
                        return None;
                    }
                    let elem_ty = list_elem_type(&args[0].ty);
                    let raw = self.call(self.runtime.list_pop, &[list])?;
                    Some(self.value_from_slot(raw, &elem_ty))
                }
                Builtin::ListLen => {
                    let list = self.expr(&args[0])?;
                    if self.cur.is_none() || args[0].ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.list_len, &[list])
                }
                Builtin::ListJoin => {
                    let list = self.expr(&args[0])?;
                    if self.cur.is_none() || args[0].ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.list_join, &[list])
                }
                Builtin::ToFloat => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() || arg.ty == Type::Never {
                        return None;
                    }
                    Some(self.b.ins().fcvt_from_sint(types::F64, value))
                }
                Builtin::F64Bits => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() || arg.ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.f64_bits, &[value])
                }
                Builtin::F64FromBits => {
                    let arg = &args[0];
                    let value = self.expr(arg)?;
                    if self.cur.is_none() || arg.ty == Type::Never {
                        return None;
                    }
                    self.call(self.runtime.f64_from_bits, &[value])
                }
            },
        }
        .map(|v| {
            let _ = expr;
            v
        })
    }

    fn gen_if(
        &mut self,
        cond: &TypedExpr,
        then_branch: &TypedExpr,
        else_branch: Option<&TypedExpr>,
        result_ty: &Type,
    ) -> Option<Value> {
        let cond_val = self.expr(cond)?;
        if self.cur.is_none() {
            return None;
        }
        let result_ir = self.ir_ty(result_ty);
        let result_slot = result_ir.map(|_| self.temp_slot());
        let merge = self.new_block();
        let then_block = self.new_block();

        if let Some(else_branch) = else_branch {
            let else_block = self.new_block();
            self.branch(cond_val, then_block, else_block);

            self.switch(then_block);
            let then_val = self.expr(then_branch);
            let mut then_falls = false;
            if self.cur.is_some() {
                if let (Some(slot), Some(ir_ty)) = (result_slot, result_ir) {
                    let v = then_val.unwrap_or_else(|| self.default_value(ir_ty));
                    self.store_slot(slot, ir_ty, v);
                }
                self.jump(merge);
                then_falls = true;
            }

            self.switch(else_block);
            let else_val = self.expr(else_branch);
            let mut else_falls = false;
            if self.cur.is_some() {
                if let (Some(slot), Some(ir_ty)) = (result_slot, result_ir) {
                    let v = else_val.unwrap_or_else(|| self.default_value(ir_ty));
                    self.store_slot(slot, ir_ty, v);
                }
                self.jump(merge);
                else_falls = true;
            }

            if then_falls || else_falls {
                self.switch(merge);
                match (result_slot, result_ir) {
                    (Some(slot), Some(ir_ty)) => Some(self.load_slot(slot, ir_ty)),
                    _ => None,
                }
            } else {
                None
            }
        } else {
            self.branch(cond_val, then_block, merge);
            self.switch(then_block);
            let _ = self.expr(then_branch);
            self.jump(merge);
            self.switch(merge);
            None
        }
    }

    fn gen_match(
        &mut self,
        scrutinee: &TypedExpr,
        arms: &[TypedArm],
        result_ty: &Type,
    ) -> Option<Value> {
        let scrut_val = self.expr(scrutinee);
        if self.cur.is_none() {
            return None;
        }
        let result_ir = self.ir_ty(result_ty);
        let result_slot = result_ir.map(|_| self.temp_slot());
        let merge = self.new_block();
        let mut merge_reachable = false;

        if arms.is_empty() {
            self.trap();
        } else {
            for arm in arms {
                if self.cur.is_none() {
                    // Re-enter the failure path for subsequent arms.
                    // (The previous iteration always switches to next_test.)
                }
                let next_test = self.new_block();
                let success = self.new_block();
                self.test_pattern(&arm.pattern, scrut_val, success, next_test);
                self.switch(success);
                self.bind_pattern(&arm.pattern, scrut_val);

                let evaluate_body = if let Some(guard) = &arm.guard {
                    if let Some(guard_val) = self.expr(guard) {
                        if self.cur.is_some() {
                            let body_block = self.new_block();
                            self.branch(guard_val, body_block, next_test);
                            self.switch(body_block);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    true
                };

                if evaluate_body && self.cur.is_some() {
                    let body_val = self.expr(&arm.body);
                    if self.cur.is_some() {
                        if let (Some(slot), Some(ir_ty)) = (result_slot, result_ir) {
                            let v = body_val.unwrap_or_else(|| self.default_value(ir_ty));
                            self.store_slot(slot, ir_ty, v);
                        }
                        self.jump(merge);
                        merge_reachable = true;
                    }
                }
                // Continue with the next arm's test block, which is also the
                // fallback when a guard fails.
                self.switch(next_test);
            }
            // No arm matched (or all guards failed).
            self.trap();
        }

        if merge_reachable {
            self.switch(merge);
            match (result_slot, result_ir) {
                (Some(slot), Some(ir_ty)) => Some(self.load_slot(slot, ir_ty)),
                _ => None,
            }
        } else {
            None
        }
    }

    fn test_pattern(
        &mut self,
        pattern: &TypedPattern,
        value: Option<Value>,
        success: Block,
        fail: Block,
    ) {
        if self.cur.is_none() {
            return;
        }
        match &pattern.kind {
            PatternKind::Wildcard | PatternKind::Binding(_) | PatternKind::Error => {
                self.jump(success);
            }
            PatternKind::Int(n) => {
                let Some(val) = value else {
                    self.jump(success);
                    return;
                };
                let expected = self.int_const(*n);
                let cond = self.b.ins().icmp(IntCC::Equal, val, expected);
                self.branch(cond, success, fail);
            }
            PatternKind::Float(f) => {
                let Some(val) = value else {
                    self.jump(success);
                    return;
                };
                let expected = self.b.ins().f64const(*f);
                let cond = self.b.ins().fcmp(FloatCC::Equal, val, expected);
                self.branch(cond, success, fail);
            }
            PatternKind::Bool(b) => {
                let Some(val) = value else {
                    self.jump(success);
                    return;
                };
                if *b {
                    self.branch(val, success, fail);
                } else {
                    self.branch(val, fail, success);
                }
            }
            PatternKind::String(s) => {
                let Some(val) = value else {
                    self.jump(success);
                    return;
                };
                let lit = self.string_ptr(s);
                let cond = self
                    .call(self.runtime.streq, &[val, lit])
                    .unwrap_or_else(|| self.b.ins().iconst(types::I8, 0));
                self.branch(cond, success, fail);
            }
            PatternKind::Unit => {
                self.jump(success);
            }
            PatternKind::Enum {
                enum_id,
                variant,
                fields,
            } => {
                let Some(ptr) = value else {
                    self.jump(success);
                    return;
                };
                let tag = self.b.ins().load(types::I64, MemFlagsData::new(), ptr, 0);
                let expected = self.int_const(*variant as i64);
                let matches = self.b.ins().icmp(IntCC::Equal, tag, expected);
                if fields.is_empty() {
                    self.branch(matches, success, fail);
                } else {
                    let payload_block = self.new_block();
                    self.branch(matches, payload_block, fail);
                    self.switch(payload_block);
                    let variant_fields = self
                        .enums
                        .get(*enum_id)
                        .and_then(|e| e.variants.get(*variant))
                        .map(|v| v.fields.clone())
                        .unwrap_or_default();
                    let values: Vec<Option<Value>> = fields
                        .iter()
                        .enumerate()
                        .map(|(i, field_pat)| {
                            let field_ty = variant_fields
                                .get(i)
                                .cloned()
                                .unwrap_or_else(|| field_pat.ty.clone());
                            self.ir_ty(&field_ty).map(|ir_ty| {
                                self.b.ins().load(
                                    ir_ty,
                                    MemFlagsData::new(),
                                    ptr,
                                    (8 + i * 8) as i32,
                                )
                            })
                        })
                        .collect();
                    self.test_pattern_list(fields, &values, success, fail);
                }
            }
            PatternKind::Struct { struct_id, fields } => {
                let Some(ptr) = value else {
                    self.jump(success);
                    return;
                };
                let field_types = self
                    .structs
                    .get(*struct_id)
                    .map(|s| s.fields.iter().map(|f| f.ty.clone()).collect::<Vec<_>>())
                    .unwrap_or_default();
                let values: Vec<Option<Value>> = fields
                    .iter()
                    .enumerate()
                    .map(|(i, field_pat)| {
                        let field_ty = field_types
                            .get(i)
                            .cloned()
                            .unwrap_or_else(|| field_pat.ty.clone());
                        self.ir_ty(&field_ty).map(|ir_ty| {
                            self.b
                                .ins()
                                .load(ir_ty, MemFlagsData::new(), ptr, (i * 8) as i32)
                        })
                    })
                    .collect();
                self.test_pattern_list(fields, &values, success, fail);
            }
        }
    }

    fn test_pattern_list(
        &mut self,
        patterns: &[TypedPattern],
        values: &[Option<Value>],
        success: Block,
        fail: Block,
    ) {
        if patterns.is_empty() {
            self.jump(success);
            return;
        }
        if patterns.len() == 1 {
            self.test_pattern(&patterns[0], values[0], success, fail);
            return;
        }
        let rest = self.new_block();
        self.test_pattern(&patterns[0], values[0], rest, fail);
        self.switch(rest);
        self.test_pattern_list(&patterns[1..], &values[1..], success, fail);
    }

    fn bind_pattern(&mut self, pattern: &TypedPattern, value: Option<Value>) {
        match &pattern.kind {
            PatternKind::Binding(local) => {
                if let Some(val) = value {
                    if let Some(ir_ty) = self.ir_ty(&pattern.ty) {
                        let slot = self.local_slots[*local];
                        self.store_slot(slot, ir_ty, val);
                    }
                }
            }
            PatternKind::Enum {
                enum_id,
                variant,
                fields,
            } => {
                let Some(ptr) = value else { return };
                let variant_fields = self
                    .enums
                    .get(*enum_id)
                    .and_then(|e| e.variants.get(*variant))
                    .map(|v| v.fields.clone())
                    .unwrap_or_default();
                for (i, field) in fields.iter().enumerate() {
                    let field_ty = variant_fields
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| field.ty.clone());
                    let val = self.ir_ty(&field_ty).map(|ir_ty| {
                        self.b
                            .ins()
                            .load(ir_ty, MemFlagsData::new(), ptr, (8 + i * 8) as i32)
                    });
                    self.bind_pattern(field, val);
                }
            }
            PatternKind::Struct { struct_id, fields } => {
                let Some(ptr) = value else { return };
                let field_types = self
                    .structs
                    .get(*struct_id)
                    .map(|s| s.fields.iter().map(|f| f.ty.clone()).collect::<Vec<_>>())
                    .unwrap_or_default();
                for (i, field) in fields.iter().enumerate() {
                    let field_ty = field_types
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| field.ty.clone());
                    let val = self.ir_ty(&field_ty).map(|ir_ty| {
                        self.b
                            .ins()
                            .load(ir_ty, MemFlagsData::new(), ptr, (i * 8) as i32)
                    });
                    self.bind_pattern(field, val);
                }
            }
            _ => {}
        }
    }
}
