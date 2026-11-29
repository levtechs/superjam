//! Runs one compiled Faust program inside wasmtime.
//!
//! The program's memory layout is the one the Faust wasm backend uses: its
//! state sits at address 0 (`size` bytes, from the JSON), and the host places
//! the channel pointer tables and the channel buffers after it.

use crate::faust::FaustInfo;
use anyhow::{Context, Result, anyhow, bail};
use std::sync::{Arc, OnceLock};
use wasmtime::{Config, Engine, Instance, Linker, Memory, Module, OptLevel, Store, StoreLimits, StoreLimitsBuilder, TypedFunc};

/// Largest number of frames one `process` call may carry.
pub const MAX_FRAMES: usize = 1024;
/// A program asking for more memory than this is refused.
pub const MAX_MEMORY_BYTES: usize = 96 * 1024 * 1024;
/// The engine's clock for cutting off a program that does not return: one tick.
const TICK_MS: u64 = 5;
/// A call into a program may run this long while sound is live (0.1 s), then it
/// is stopped and the block is switched off. One short gap, not a dead app.
pub const LIVE_TICKS: u64 = 20;
/// Offline (checks, renders, exports) there is no sound card waiting: 10 s.
pub const OFFLINE_TICKS: u64 = 2000;

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut cfg = Config::new();
        cfg.cranelift_opt_level(OptLevel::Speed);
        // A program that loops forever must not hold the sound card's thread:
        // every call gets a deadline counted in ticks of the clock below.
        cfg.epoch_interruption(true);
        // Faust code does not recurse; keep well inside the audio thread's stack.
        cfg.max_wasm_stack(256 << 10);
        let e = Engine::new(&cfg).expect("wasmtime engine");
        let clock = e.clone();
        let _ = std::thread::Builder::new().name("sj-epoch".into()).spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_millis(TICK_MS));
                clock.increment_epoch();
            }
        });
        e
    })
}

/// A compiled program, shareable between instances.
pub struct DspModule {
    module: Module,
    pub info: FaustInfo,
}

impl DspModule {
    pub fn load(wasm: &[u8], json: &str) -> Result<Arc<Self>> {
        let info = FaustInfo::parse(json)?;
        // A control's place must lie inside the program's own state, or setting
        // it would write over the sound buffers.
        for p in &info.params {
            if p.index < 0 || p.index as usize + 4 > info.size.max(8) {
                bail!("control '{}' points outside the program's state", p.label);
            }
        }
        let module = w(Module::from_binary(engine(), wasm)).context("the wasm module does not load")?;
        Ok(Arc::new(Self { module, info }))
    }
}

/// One running instance: its own memory, its own state.
pub struct Dsp {
    store: Store<StoreLimits>,
    /// How many clock ticks one call into the program may take.
    ticks: u64,
    memory: Memory,
    compute: TypedFunc<(i32, i32, i32, i32), ()>,
    set_param: TypedFunc<(i32, i32, f32), ()>,
    clear: Option<TypedFunc<i32, ()>>,
    ins_ptr: usize,
    outs_ptr: usize,
    in_bufs: Vec<usize>,
    out_bufs: Vec<usize>,
    pub n_in: usize,
    pub n_out: usize,
}

/// wasmtime has its own error type; this turns it into ours with the full chain.
fn w<T>(r: wasmtime::Result<T>) -> Result<T> {
    r.map_err(|e| anyhow!("{e:#}"))
}

fn link_math(linker: &mut Linker<StoreLimits>) -> wasmtime::Result<()> {
    macro_rules! f1 {
        ($name:literal, $f:expr) => {
            linker.func_wrap("env", $name, |x: f32| -> f32 { $f(x) })?;
        };
    }
    macro_rules! f2 {
        ($name:literal, $f:expr) => {
            linker.func_wrap("env", $name, |x: f32, y: f32| -> f32 { $f(x, y) })?;
        };
    }
    f1!("_acosf", f32::acos);
    f1!("_asinf", f32::asin);
    f1!("_atanf", f32::atan);
    f1!("_cosf", f32::cos);
    f1!("_sinf", f32::sin);
    f1!("_tanf", f32::tan);
    f1!("_expf", f32::exp);
    f1!("_exp2f", f32::exp2);
    f1!("_exp10f", |x: f32| 10f32.powf(x));
    f1!("_logf", f32::ln);
    f1!("_log2f", f32::log2);
    f1!("_log10f", f32::log10);
    f1!("_acoshf", f32::acosh);
    f1!("_asinhf", f32::asinh);
    f1!("_atanhf", f32::atanh);
    f1!("_coshf", f32::cosh);
    f1!("_sinhf", f32::sinh);
    f1!("_tanhf", f32::tanh);
    f1!("_roundf", f32::round);
    f1!("_rintf", f32::round_ties_even);
    f1!("_truncf", f32::trunc);
    f1!("_floorf", f32::floor);
    f1!("_ceilf", f32::ceil);
    f1!("_sqrtf", f32::sqrt);
    f1!("_fabsf", f32::abs);
    f1!("_cbrtf", f32::cbrt);
    f2!("_powf", f32::powf);
    f2!("_atan2f", f32::atan2);
    f2!("_fmodf", |x: f32, y: f32| x % y);
    f2!("_remainderf", |x: f32, y: f32| x - (x / y).round_ties_even() * y);
    f2!("_copysignf", f32::copysign);
    f2!("_fminf", f32::min);
    f2!("_fmaxf", f32::max);
    f2!("_hypotf", f32::hypot);
    linker.func_wrap("env", "_isnanf", |x: f32| -> i32 { x.is_nan() as i32 })?;
    linker.func_wrap("env", "_isinff", |x: f32| -> i32 { x.is_infinite() as i32 })?;
    linker.func_wrap("env", "_abs", |x: i32| -> i32 { x.wrapping_abs() })?;
    Ok(())
}

impl Dsp {
    pub fn new(module: &DspModule, sample_rate: u32) -> Result<Self> {
        let info = &module.info;
        // The program may not grow its memory past the limit, at any time.
        let limits = StoreLimitsBuilder::new().memory_size(MAX_MEMORY_BYTES).build();
        let mut store: Store<StoreLimits> = Store::new(engine(), limits);
        store.limiter(|l| l);
        store.set_epoch_deadline(OFFLINE_TICKS);
        let mut linker: Linker<StoreLimits> = Linker::new(engine());
        w(link_math(&mut linker))?;
        // A function the host does not provide becomes a trap, not a load failure;
        // the trap is caught as a fault when the program first calls it.
        w(linker.define_unknown_imports_as_traps(&module.module))?;
        let instance: Instance = w(linker.instantiate(&mut store, &module.module)).context("the program does not start")?;
        let memory = instance.get_memory(&mut store, "memory").ok_or_else(|| anyhow!("the program exports no memory"))?;

        let n_in = info.inputs;
        let n_out = info.outputs;
        let chans = n_in + n_out;
        let align = |x: usize| (x + 7) & !7;
        let ins_ptr = align(info.size.max(8));
        let outs_ptr = ins_ptr + n_in * 4;
        let bufs = align(outs_ptr + n_out * 4);
        let needed = bufs + chans * MAX_FRAMES * 4 + 64;
        if needed > MAX_MEMORY_BYTES {
            bail!("the program needs {} MB of memory; the limit is {} MB", needed >> 20, MAX_MEMORY_BYTES >> 20);
        }
        let have = memory.data_size(&store);
        if have > MAX_MEMORY_BYTES {
            bail!("the program asks for {} MB of memory; the limit is {} MB", have >> 20, MAX_MEMORY_BYTES >> 20);
        }
        if have < needed {
            let pages = ((needed - have) as u64).div_ceil(65536);
            w(memory.grow(&mut store, pages)).context("cannot grow program memory")?;
        }
        let in_bufs: Vec<usize> = (0..n_in).map(|i| bufs + i * MAX_FRAMES * 4).collect();
        let out_bufs: Vec<usize> = (0..n_out).map(|i| bufs + (n_in + i) * MAX_FRAMES * 4).collect();

        let init: TypedFunc<(i32, i32), ()> = w(instance.get_typed_func(&mut store, "init"))?;
        let compute = w(instance.get_typed_func(&mut store, "compute"))?;
        let set_param = w(instance.get_typed_func(&mut store, "setParamValue"))?;
        let clear = instance.get_typed_func(&mut store, "instanceClear").ok();
        w(init.call(&mut store, (0, sample_rate as i32))).context("the program failed in init")?;

        // Pointer tables are written after init, which clears the state area only.
        {
            let mem = memory.data_mut(&mut store);
            for (i, off) in in_bufs.iter().enumerate() {
                mem[ins_ptr + i * 4..ins_ptr + i * 4 + 4].copy_from_slice(&(*off as i32).to_le_bytes());
            }
            for (i, off) in out_bufs.iter().enumerate() {
                mem[outs_ptr + i * 4..outs_ptr + i * 4 + 4].copy_from_slice(&(*off as i32).to_le_bytes());
            }
        }
        Ok(Self { store, ticks: OFFLINE_TICKS, memory, compute, set_param, clear, ins_ptr, outs_ptr, in_bufs, out_bufs, n_in, n_out })
    }

    /// Sets how long one call may take: `LIVE_TICKS` in front of a sound card,
    /// `OFFLINE_TICKS` otherwise.
    pub fn set_ticks(&mut self, ticks: u64) {
        self.ticks = ticks.max(1);
    }

    /// Returns false when the program crashed in the attempt.
    pub fn set_param(&mut self, index: i32, value: f32) -> bool {
        self.store.set_epoch_deadline(self.ticks);
        self.set_param.call(&mut self.store, (0, index, value)).is_ok()
    }

    /// Forgets delay lines and filter history.
    pub fn clear(&mut self) {
        if let Some(c) = &self.clear {
            self.store.set_epoch_deadline(self.ticks);
            let _ = c.call(&mut self.store, 0);
        }
    }

    /// Processes up to `MAX_FRAMES` frames. Returns false when the program trapped.
    pub fn process(&mut self, ins: &[&[f32]], outs: &mut [&mut [f32]]) -> bool {
        let n = outs.first().map(|o| o.len()).unwrap_or(0).min(MAX_FRAMES);
        if n == 0 {
            return true;
        }
        {
            let mem = self.memory.data_mut(&mut self.store);
            for (ch, src) in ins.iter().enumerate().take(self.n_in) {
                let off = self.in_bufs[ch];
                // SAFETY: f32 has no invalid bit patterns and the target is plain bytes.
                let m = n.min(src.len());
                let bytes = unsafe { std::slice::from_raw_parts(src.as_ptr() as *const u8, m * 4) };
                mem[off..off + m * 4].copy_from_slice(bytes);
            }
        }
        self.store.set_epoch_deadline(self.ticks);
        let ok = self.compute.call(&mut self.store, (0, n as i32, self.ins_ptr as i32, self.outs_ptr as i32)).is_ok();
        if !ok {
            return false;
        }
        let mem = self.memory.data(&self.store);
        for (ch, dst) in outs.iter_mut().enumerate().take(self.n_out) {
            let off = self.out_bufs[ch];
            // SAFETY: as above, in the other direction.
            let m = n.min(dst.len());
            let bytes = unsafe { std::slice::from_raw_parts_mut(dst.as_mut_ptr() as *mut u8, m * 4) };
            bytes.copy_from_slice(&mem[off..off + m * 4]);
        }
        true
    }
}
