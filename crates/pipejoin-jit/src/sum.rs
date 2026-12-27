//! Cranelift-compiled running-sum kernel over an `f64` slice.

use std::path::Path;

use cranelift::codegen::Context;
use cranelift::codegen::control::ControlPlane;
use cranelift::codegen::ir::{BlockArg, UserFuncName};
use cranelift::prelude::*;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{FuncId, Linkage, Module, ModuleReloc, default_libcall_names};

use crate::cache::{CacheOutcome, cache_dir_from_env, compile_cached_sum};
use crate::error::JitError;

const KERNEL_NAME: &str = "pipejoin_sum_f64";

pub(crate) fn build_module() -> Result<JITModule, JitError> {
    let mut flags = settings::builder();
    flags
        .set("use_colocated_libcalls", "false")
        .map_err(|error| JitError::Init(error.to_string()))?;
    flags
        .set("is_pic", "false")
        .map_err(|error| JitError::Init(error.to_string()))?;
    let isa_builder = cranelift_native::builder()
        .map_err(|message| JitError::UnsupportedTarget(message.to_owned()))?;
    let isa = isa_builder
        .finish(settings::Flags::new(flags))
        .map_err(|error| JitError::UnsupportedTarget(error.to_string()))?;
    Ok(JITModule::new(JITBuilder::with_isa(
        isa,
        default_libcall_names(),
    )))
}

fn build_kernel(module: &JITModule, func_id: FuncId) -> Context {
    let mut context = module.make_context();
    let mut builder_context = FunctionBuilderContext::new();
    let ptr_ty = module.target_config().pointer_type();
    let mut signature = module.make_signature();
    signature.params.push(AbiParam::new(types::F64));
    signature.params.push(AbiParam::new(ptr_ty));
    signature.params.push(AbiParam::new(ptr_ty));
    signature.returns.push(AbiParam::new(types::F64));
    context.func.signature = signature;
    context.func.name = UserFuncName::user(0, func_id.as_u32());
    {
        let mut builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
        let entry = builder.create_block();
        let loop_block = builder.create_block();
        let done_block = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.append_block_param(loop_block, types::F64);
        builder.append_block_param(loop_block, ptr_ty);
        builder.append_block_param(done_block, types::F64);
        let entry_params = builder.block_params(entry).to_vec();
        let acc_param = entry_params[0];
        let values_ptr = entry_params[1];
        let len_param = entry_params[2];
        let loop_acc = builder.block_params(loop_block)[0];
        let loop_index = builder.block_params(loop_block)[1];
        let done_acc = builder.block_params(done_block)[0];
        builder.switch_to_block(entry);
        let zero = builder.ins().iconst(ptr_ty, 0);
        builder.ins().brif(
            len_param,
            loop_block,
            &[BlockArg::Value(acc_param), BlockArg::Value(zero)],
            done_block,
            &[BlockArg::Value(acc_param)],
        );
        builder.switch_to_block(loop_block);
        let offset = builder.ins().imul_imm(loop_index, 8);
        let address = builder.ins().iadd(values_ptr, offset);
        let value = builder.ins().load(types::F64, MemFlags::new(), address, 0);
        let acc = builder.ins().fadd(loop_acc, value);
        let next_index = builder.ins().iadd_imm(loop_index, 1);
        let more = builder
            .ins()
            .icmp(IntCC::UnsignedLessThan, next_index, len_param);
        builder.ins().brif(
            more,
            loop_block,
            &[BlockArg::Value(acc), BlockArg::Value(next_index)],
            done_block,
            &[BlockArg::Value(acc)],
        );
        builder.switch_to_block(done_block);
        builder.ins().return_(&[done_acc]);
        builder.seal_all_blocks();
        builder.finalize();
    }
    context
}

pub(crate) fn declare_kernel(module: &mut JITModule) -> Result<FuncId, JitError> {
    let ptr_ty = module.target_config().pointer_type();
    let mut signature = module.make_signature();
    signature.params.push(AbiParam::new(types::F64));
    signature.params.push(AbiParam::new(ptr_ty));
    signature.params.push(AbiParam::new(ptr_ty));
    signature.returns.push(AbiParam::new(types::F64));
    module
        .declare_function(KERNEL_NAME, Linkage::Local, &signature)
        .map_err(|error| JitError::Compile(error.to_string()))
}

pub(crate) fn new_module_and_func() -> Result<(JITModule, FuncId), JitError> {
    let mut module = build_module()?;
    let func_id = declare_kernel(&mut module)?;
    Ok((module, func_id))
}

pub(crate) fn compile_bytes(
    module: &JITModule,
    func_id: FuncId,
) -> Result<(Vec<u8>, Vec<ModuleReloc>, u64), JitError> {
    let mut context = build_kernel(module, func_id);
    let mut control_plane = ControlPlane::default();
    context
        .compile(module.isa(), &mut control_plane)
        .map_err(|error| JitError::Compile(error.inner.to_string()))?;
    let compiled = context
        .take_compiled_code()
        .ok_or_else(|| JitError::Compile("compiler produced no code".to_owned()))?;
    let bytes = compiled.code_buffer().to_vec();
    let relocs = compiled
        .buffer
        .relocs()
        .iter()
        .map(|reloc| ModuleReloc::from_mach_reloc(reloc, &context.func, func_id))
        .collect();
    let alignment = u64::from(module.isa().function_alignment().minimum);
    Ok((bytes, relocs, alignment))
}

pub(crate) fn load_compiled(
    module: &mut JITModule,
    func_id: FuncId,
    alignment: u64,
    bytes: &[u8],
    relocs: &[ModuleReloc],
) -> Result<(), JitError> {
    module
        .define_function_bytes(func_id, alignment, bytes, relocs)
        .map_err(|error| JitError::Compile(error.to_string()))?;
    module
        .finalize_definitions()
        .map_err(|error| JitError::Finalize(error.to_string()))
}

/// Compiled running-sum kernel `(acc, values, len) -> acc + sum(values)`.
pub struct SumKernel {
    module: JITModule,
    func_id: FuncId,
}

impl SumKernel {
    pub(crate) fn from_module(module: JITModule, func_id: FuncId) -> Self {
        Self { module, func_id }
    }

    /// Compile the running-sum kernel in memory for the host target.
    pub fn compile() -> Result<Self, JitError> {
        let (mut module, func_id) = new_module_and_func()?;
        let (bytes, relocs, alignment) = compile_bytes(&module, func_id)?;
        load_compiled(&mut module, func_id, alignment, &bytes, &relocs)?;
        Ok(Self { module, func_id })
    }

    /// Compile or load the kernel using the default content-addressed cache.
    pub fn compile_cached() -> Result<(Self, CacheOutcome), JitError> {
        compile_cached_sum(cache_dir_from_env().as_deref())
    }

    /// Compile or load the kernel using an explicit cache directory.
    pub fn compile_cached_in(cache_dir: &Path) -> Result<(Self, CacheOutcome), JitError> {
        compile_cached_sum(Some(cache_dir))
    }

    fn kernel_pointer(&self) -> *const u8 {
        self.module.get_finalized_function(self.func_id)
    }

    /// Add `values` to `acc` sequentially from left to right.
    pub fn sum(&self, acc: f64, values: &[f64]) -> Result<f64, JitError> {
        // SAFETY: `values` is a valid slice of `f64` values for its full length.
        unsafe { self.sum_raw(acc, values.as_ptr(), values.len()) }
    }

    /// Add `len` contiguous `f64` values at `values` to `acc` sequentially.
    ///
    /// # Safety
    /// When `len > 0`, `values` must be non-null, aligned to `f64`, and valid for
    /// reading `len` initialized `f64` values. Execution preconditions are still
    /// checked and reported as [`JitError::Execute`].
    pub unsafe fn sum_raw(
        &self,
        acc: f64,
        values: *const f64,
        len: usize,
    ) -> Result<f64, JitError> {
        if len > 0 {
            if values.is_null() {
                return Err(JitError::Execute(
                    "null values pointer with non-zero length".to_owned(),
                ));
            }
            if !(values as usize).is_multiple_of(std::mem::align_of::<f64>()) {
                return Err(JitError::Execute(
                    "values pointer is not aligned to f64".to_owned(),
                ));
            }
            let max_bytes = usize::try_from(isize::MAX).unwrap_or(usize::MAX);
            let Some(bytes) = len.checked_mul(std::mem::size_of::<f64>()) else {
                return Err(JitError::Execute(
                    "values byte length overflows usize".to_owned(),
                ));
            };
            if bytes > max_bytes {
                return Err(JitError::Execute(
                    "values byte length exceeds address space".to_owned(),
                ));
            }
        }
        let code = self.kernel_pointer();
        if code.is_null() {
            return Err(JitError::Finalize(
                "finalized kernel pointer is null".to_owned(),
            ));
        }
        // SAFETY: `code` was produced by Cranelift for the signature
        // `extern "C" fn(f64, *const f64, usize) -> f64`. Caller guarantees `values`
        // is valid for `len` reads (or `len == 0`, where the kernel never dereferences).
        let kernel: extern "C" fn(f64, *const f64, usize) -> f64 =
            unsafe { std::mem::transmute(code) };
        let result = if len == 0 {
            kernel(acc, std::ptr::null(), 0)
        } else {
            kernel(acc, values, len)
        };
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_bits(actual: f64, expected: f64) {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }

    fn strict_sum(acc: f64, values: &[f64]) -> f64 {
        let mut total = acc;
        for value in values {
            total += *value;
        }
        total
    }

    fn misaligned_f64_pointer(bytes: &[u8; 16]) -> *const f64 {
        let address = bytes.as_ptr().addr().wrapping_add(1);
        std::ptr::without_provenance::<f64>(address)
    }

    #[test]
    fn empty_and_single_and_mixed_values() {
        let kernel = SumKernel::compile().expect("compile");
        assert_bits(kernel.sum(7.5, &[]).expect("empty"), 7.5);
        assert_bits(kernel.sum(-2.0, &[]).expect("empty neg"), -2.0);
        assert_bits(kernel.sum(0.0, &[3.25]).expect("single"), 3.25);
        let values = [1.5, -2.25, 4.0, -0.125, 10.0];
        assert_bits(
            kernel.sum(0.5, &values).expect("mixed"),
            strict_sum(0.5, &values),
        );
    }

    #[test]
    fn large_slice_matches_strict_left_to_right_sum() {
        let kernel = SumKernel::compile().expect("compile");
        let values: Vec<f64> = (0..100_000)
            .map(|index| (f64::from(index % 97) - 48.0) * 0.25)
            .collect();
        let expected = strict_sum(0.0, &values);
        let actual = kernel.sum(0.0, &values).expect("large");
        assert_bits(actual, expected);
    }

    #[test]
    fn multi_batch_carry_preserves_addition_order() {
        let kernel = SumKernel::compile().expect("compile");
        let values = [1.0, 1e16, 1.0, -1e16];
        let expected = strict_sum(0.0, &values);
        let first = kernel.sum(0.0, &values[..1]).expect("first batch");
        let second = kernel.sum(first, &values[1..]).expect("second batch");
        assert_bits(first, 1.0);
        assert_bits(second, expected);
        assert_bits(second, 0.0);
        assert_ne!(second.to_bits(), 1.0_f64.to_bits());
        let repeated = kernel.sum(0.0, &values).expect("repeated");
        assert_bits(repeated, expected);
        let again = kernel.sum(first, &values[1..]).expect("reused module");
        assert_bits(again, expected);
    }

    #[test]
    fn execute_preconditions_return_typed_errors() {
        let kernel = SumKernel::compile().expect("compile");
        let null_error = unsafe { kernel.sum_raw(0.0, std::ptr::null(), 1) };
        assert!(matches!(null_error, Err(JitError::Execute(_))));
        assert_bits(kernel.sum(1.5, &[]).expect("empty null safe"), 1.5);
        let bytes = [0_u8; 16];
        let misaligned = misaligned_f64_pointer(&bytes);
        let alignment_error = unsafe { kernel.sum_raw(0.0, misaligned, 1) };
        assert!(matches!(alignment_error, Err(JitError::Execute(_))));
        let aligned = [1.0_f64];
        let zero_len = unsafe { kernel.sum_raw(2.0, aligned.as_ptr(), 0) };
        assert_eq!(zero_len, Ok(2.0));
    }
}
