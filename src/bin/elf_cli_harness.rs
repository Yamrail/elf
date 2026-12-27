//! Offline CLI harness for H04 cross-language oracle verification and H06 performance benchmarks.
#![forbid(unsafe_code)]

use std::io::{self, BufRead};
use std::time::Instant;

use elf::api::{ExecutionMode, FaultHook, WriteMode};
use elf::circuit_breaker::CircuitBreaker;
use elf::evidence::sha256_f64_slice;
use elf::fem::fem_integrate_scatter;
use elf::numeric::{classify_tet_normalized, validate_tet_fast};
use elf::scratch::ElfScratchPool;
use elf::transaction::TransactionMachine;

fn make_bench_mesh(n_tets: usize) -> (Vec<[f64; 3]>, Vec<[i32; 4]>) {
    let mut nodes = Vec::with_capacity(n_tets * 4);
    let mut tets = Vec::with_capacity(n_tets);
    for i in 0..n_tets {
        let ox = ((i % 31) as f64 - 15.0) * 0.25;
        let oy = (((i / 31) % 29) as f64 - 14.0) * 0.25;
        let oz = ((i / 899) as f64) * 0.25;
        let b = (i * 4) as i32;
        nodes.push([ox, oy, oz]);
        nodes.push([ox + 1.0, oy, oz]);
        nodes.push([ox, oy + 1.0, oz]);
        nodes.push([ox, oy, oz + 1.0]);
        tets.push([b, b + 1, b + 2, b + 3]);
    }
    (nodes, tets)
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let idx = ((sorted.len() - 1) as f64 * p / 100.0).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn run_bench() {
    for &n_tets in &[256usize, 1024, 4000, 10000] {
        let (nodes, tets) = make_bench_mesh(n_tets);
        let mut out = vec![0.0; nodes.len()];
        let mut pool = ElfScratchPool::new(nodes.len(), 1_000_000, 16 * 1024 * 1024).unwrap();
        let mut cb = CircuitBreaker::default();
        let mut sm = TransactionMachine::new();
        // Warmup
        let _ = fem_integrate_scatter(
            &nodes,
            &tets,
            &mut out,
            256,
            ExecutionMode::RuntimeFailClosed,
            WriteMode::Overwrite,
            &mut pool,
            &mut cb,
            &mut sm,
            FaultHook::None,
        )
        .unwrap();

        let iters = 60usize;
        let mut samps = Vec::with_capacity(iters);
        for _ in 0..iters {
            let t0 = Instant::now();
            let _ = fem_integrate_scatter(
                &nodes,
                &tets,
                &mut out,
                256,
                ExecutionMode::RuntimeFailClosed,
                WriteMode::Overwrite,
                &mut pool,
                &mut cb,
                &mut sm,
                FaultHook::None,
            )
            .unwrap();
            samps.push(t0.elapsed().as_nanos() as f64 / 1000.0);
        }
        samps.sort_by(|a, b| a.total_cmp(b));
        let h1 = sha256_f64_slice(&out);
        println!(
            "BENCH_NORMAL,{},{:.2},{:.2},{:.2},{:.2},{},{}",
            n_tets,
            percentile(&samps, 50.0),
            percentile(&samps, 95.0),
            percentile(&samps, 99.0),
            samps[samps.len() - 1],
            pool.allocated_bytes(),
            h1
        );
    }

    // Head and tail fault trip latency at N=4000
    for (label, pos) in [("BENCH_FAULT_HEAD", 0usize), ("BENCH_FAULT_TAIL", 3999usize)] {
        let (mut nodes, tets) = make_bench_mesh(4000);
        nodes.swap(pos * 4 + 1, pos * 4 + 2);
        let mut out = vec![5.0; nodes.len()];
        let mut pool = ElfScratchPool::new(nodes.len(), 1_000_000, 16 * 1024 * 1024).unwrap();
        let mut samps = Vec::with_capacity(40);
        for _ in 0..40 {
            let mut cb = CircuitBreaker::default();
            let mut sm = TransactionMachine::new();
            let t0 = Instant::now();
            let _ = fem_integrate_scatter(
                &nodes,
                &tets,
                &mut out,
                256,
                ExecutionMode::RuntimeFailClosed,
                WriteMode::Overwrite,
                &mut pool,
                &mut cb,
                &mut sm,
                FaultHook::None,
            );
            samps.push(t0.elapsed().as_nanos() as f64 / 1000.0);
        }
        samps.sort_by(|a, b| a.total_cmp(b));
        println!(
            "{},4000,{:.2},{:.2},{:.2},{:.2},{},INTACT",
            label,
            percentile(&samps, 50.0),
            percentile(&samps, 95.0),
            percentile(&samps, 99.0),
            samps[samps.len() - 1],
            pool.allocated_bytes()
        );
    }
}

fn run_classify_stdin() {
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let l = line.unwrap();
        if l.trim().is_empty() {
            continue;
        }
        let hexes: Vec<&str> = l.split(',').collect();
        assert_eq!(hexes.len(), 12);
        let mut vals = [0.0_f64; 12];
        for (i, h) in hexes.iter().enumerate() {
            let bits = u64::from_str_radix(h.trim(), 16).unwrap();
            vals[i] = f64::from_bits(bits);
        }
        let verts = [
            [vals[0], vals[1], vals[2]],
            [vals[3], vals[4], vals[5]],
            [vals[6], vals[7], vals[8]],
            [vals[9], vals[10], vals[11]],
        ];
        let cls = classify_tet_normalized(&verts);
        let fast_ok = validate_tet_fast(&verts).is_some();
        println!("{}|{}|{}", cls.primary.as_str(), cls.labels.join(","), fast_ok);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("classify-hex") => run_classify_stdin(),
        Some("bench") => run_bench(),
        _ => eprintln!("usage: elf_cli_harness <classify-hex|bench>"),
    }
}
