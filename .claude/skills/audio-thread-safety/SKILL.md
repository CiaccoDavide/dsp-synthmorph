---
name: audio-thread-safety
description: Checklist and test procedure for real-time-safe audio code in Synthmorph (no allocation, locks or syscalls on the audio thread). Use before and after changing anything under synth-core, plugin/src/engine.rs or the plugin's process().
---

# Audio-thread safety

## What runs on the audio thread
- `Synthmorph::process` (`crates/plugin/src/lib.rs`)
- `Engine::process` (`crates/plugin/src/engine.rs`), including the analyzer
- `Synth::process` / `handle`, and everything in `Part`, `Allocator`, `Envelope` and `Smoother`
- `Instrument::start` / `release` / `render` in every engine
- In the live app: the cpal output callback (`crates/live/src/audio.rs`) and the demo thread

## Forbidden there
- **Allocation:** `Vec::new` with a push, `push` beyond `capacity`, `vec!`, `Box::new`, `Arc::new`, `String`, `format!`, `to_string`, `collect`, `clone` of heap types, and `HashMap`.
- **Locks:** `Mutex`, `RwLock`, and channels other than `rtrb`.
- **Syscalls and I/O:** `println!`, `eprintln!`, `dbg!`, file access, `Instant::now` in tight loops (one per callback is tolerated in the live app's load meter), and thread spawns.
- **Unbounded work:** loops whose length depends on input without a cap, such as event lists. Cap them at `MAX_EVENTS`, as `process` does.

## Allowed
- Preallocated buffers (`Vec::with_capacity` in `new` / `reset`, then `clear` and `push` within capacity).
- Atomics (`Meters`, the live app's `AtomicF32`).
- `rtrb` push and pop. Drop the item when full; never wait.
- Fixed-size arrays and `Settings` (a plain struct, no heap).

## Numerical hygiene
- Guard feedback paths against NaN and inf. Test every macro at 0 and 1.
- Denormals: flush tiny state values (`if x.abs() < 1e-20 { x = 0.0 }`) in filters and reverbs, or check CPU on a long silent tail.
- Smooth every continuous parameter read per sample.

## Tests
```sh
cargo test -p synth-core --test no_alloc        # debug build only (assert_no_alloc aborts on allocation)
cargo build -p synthmorph --features assert_process_allocs   # nih-plug's own checker, for the plugin path
```
- `tests/no_alloc.rs` runs a note storm on every part with engine switching and extreme values, at three sample rates. **Extend it** when you add state that changes on the audio thread (new message types, modulation, FX).
- **How to read a failure:** assert_no_alloc aborts with a backtrace (run with `RUST_BACKTRACE=1`). Find the first frame in this repo. Usually something was not presized in `reset`.
